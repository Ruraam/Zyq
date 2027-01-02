//! Linux terminal session implementation (T2b + T2c signals).
//! Handlers only write the signal number to a self-pipe; all
//! restoration happens in normal context in the coordinator.
//! Engine safe points poll pending signals every 1024 steps, so
//! CPU-bound scripts also honour termination/job control.

use std::collections::VecDeque;
use std::io::Write;
use std::time::{Duration, Instant};

use zyq_core::diagnostic::{codes, Diagnostic};
use zyq_core::host::TerminalInfo;
use zyq_core::span::Span;

fn io_diag(message: String) -> Diagnostic {
    Diagnostic::runtime(codes::IO, message, Span::default()).recoverable()
}
fn unsupported(message: &str) -> Diagnostic {
    Diagnostic::runtime(codes::UNSUPPORTED, message.to_string(), Span::default()).recoverable()
}

#[cfg(target_os = "linux")]
mod imp {
    use super::*;

    use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};

    static PIPE_WRITE: AtomicI32 = AtomicI32::new(-1);
    /// Signal-safe pending mask: set by the handler before the pipe
    /// write, so a full pipe (EAGAIN) cannot lose an interruption.
    static PENDING: AtomicU32 = AtomicU32::new(0);
    /// Process-lifetime self-pipe, created once and never closed:
    /// a handler running on another thread can therefore never
    /// write to a closed or recycled descriptor during teardown.
    static PIPE: std::sync::OnceLock<(i32, i32)> = std::sync::OnceLock::new();
    const MANAGED: [i32; 7] = [
        libc::SIGINT,
        libc::SIGTERM,
        libc::SIGHUP,
        libc::SIGQUIT,
        libc::SIGTSTP,
        libc::SIGTTIN,
        libc::SIGTTOU,
    ];

    extern "C" fn on_signal(sig: i32) {
        // Async-signal-safe only: preserve errno, one write().
        PENDING.fetch_or(1u32 << (sig as u32), Ordering::SeqCst);
        let saved_errno = unsafe { *libc::__errno_location() };
        let fd = PIPE_WRITE.load(Ordering::SeqCst);
        if fd >= 0 {
            let byte = sig as u8;
            unsafe {
                libc::write(fd, std::ptr::addr_of!(byte).cast::<libc::c_void>(), 1);
                *libc::__errno_location() = saved_errno;
            }
        }
    }

    /// tcsetattr retrying on EINTR: a managed signal (e.g. SIGTSTP
    /// delivered to another thread) must not turn restoration into
    /// E_IO; the pending mask still drives signal handling after.
    fn tcsetattr_retry(termios: &libc::termios) -> bool {
        loop {
            // SAFETY: tcsetattr on stdin with a valid termios.
            if unsafe { libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, termios) } == 0 {
                return true;
            }
            if std::io::Error::last_os_error().raw_os_error() != Some(libc::EINTR) {
                return false;
            }
        }
    }

    pub struct Coordinator {
        saved: Option<libc::termios>,
        pending: VecDeque<u8>,
        pipe: Option<(i32, i32)>,
        dispositions: Vec<(i32, libc::sigaction)>,
        invalid: bool,
    }

    fn last_error(context: &str) -> Diagnostic {
        io_diag(format!("{context}: {}", std::io::Error::last_os_error()))
    }

    impl Coordinator {
        pub fn new() -> Self {
            Self {
                saved: None,
                pending: VecDeque::new(),
                pipe: None,
                dispositions: Vec::new(),
                invalid: false,
            }
        }

        pub fn info(&mut self) -> Result<TerminalInfo, Diagnostic> {
            // SAFETY: isatty/ioctl with valid fds and a winsize out-param.
            unsafe {
                let stdin_tty = libc::isatty(libc::STDIN_FILENO) == 1;
                let stdout_tty = libc::isatty(libc::STDOUT_FILENO) == 1;
                let mut ws: libc::winsize = std::mem::zeroed();
                let mut dims = None;
                for fd in [libc::STDOUT_FILENO, libc::STDIN_FILENO] {
                    if libc::ioctl(fd, libc::TIOCGWINSZ, &mut ws) == 0
                        && ws.ws_col > 0
                        && ws.ws_row > 0
                    {
                        dims = Some((u32::from(ws.ws_col), u32::from(ws.ws_row)));
                        break;
                    }
                }
                Ok(TerminalInfo {
                    stdin_tty,
                    stdout_tty,
                    columns: dims.map(|d| d.0),
                    rows: dims.map(|d| d.1),
                })
            }
        }

        pub fn write(&mut self, text: &str) -> Result<(), Diagnostic> {
            let stdout = std::io::stdout();
            let mut lock = stdout.lock();
            lock.write_all(text.as_bytes())
                .and_then(|()| lock.flush())
                .map_err(|e| io_diag(format!("terminal_write failed: {e}")))
        }

        pub fn begin(&mut self) -> Result<(), Diagnostic> {
            if self.saved.is_some() {
                return Err(io_diag("terminal session already active".into()));
            }
            // SAFETY: tcgetattr/tcsetattr on stdin with valid termios.
            unsafe {
                if libc::isatty(libc::STDIN_FILENO) != 1 {
                    return Err(unsupported(
                        "terminal_session_begin requires a TTY on stdin",
                    ));
                }
                let mut saved: libc::termios = std::mem::zeroed();
                if libc::tcgetattr(libc::STDIN_FILENO, &mut saved) != 0 {
                    return Err(last_error("tcgetattr failed"));
                }
                let mut raw = saved;
                raw.c_iflag &= !(libc::BRKINT
                    | libc::ICRNL
                    | libc::INLCR
                    | libc::IGNCR
                    | libc::IXON
                    | libc::IXOFF
                    | libc::ISTRIP);
                raw.c_lflag &= !(libc::ICANON
                    | libc::ECHO
                    | libc::ECHOE
                    | libc::ECHOK
                    | libc::ECHONL
                    | libc::IEXTEN);
                raw.c_cc[libc::VMIN] = 0;
                raw.c_cc[libc::VTIME] = 0;
                if !tcsetattr_retry(&raw) {
                    let err = last_error("tcsetattr failed");
                    tcsetattr_retry(&saved);
                    return Err(err);
                }
                self.saved = Some(saved);
                self.invalid = false;
                self.pending.clear();
                if let Err(e) = self.install_signals() {
                    self.cleanup();
                    return Err(e);
                }
                Ok(())
            }
        }

        pub fn end(&mut self) -> Result<(), Diagnostic> {
            let Some(saved) = self.saved else {
                return Err(io_diag("no active terminal session".into()));
            };
            if !tcsetattr_retry(&saved) {
                return Err(last_error("terminal restore failed"));
            }
            self.saved = None;
            self.pending.clear();
            self.uninstall_signals();
            Ok(())
        }

        fn block_managed() -> libc::sigset_t {
            // SAFETY: sigprocmask with managed set; returns prior mask.
            unsafe {
                let mut set: libc::sigset_t = std::mem::zeroed();
                let mut old: libc::sigset_t = std::mem::zeroed();
                libc::sigemptyset(&mut set);
                for sig in MANAGED {
                    libc::sigaddset(&mut set, sig);
                }
                libc::sigprocmask(libc::SIG_BLOCK, &set, &mut old);
                old
            }
        }
        fn restore_mask(old: &libc::sigset_t) {
            // SAFETY: restore prior signal mask.
            unsafe {
                libc::sigprocmask(libc::SIG_SETMASK, old, std::ptr::null_mut());
            }
        }

        fn install_signals(&mut self) -> Result<(), Diagnostic> {
            let old_mask = Self::block_managed();
            let result = self.install_signals_inner();
            Self::restore_mask(&old_mask);
            result
        }

        fn install_signals_inner(&mut self) -> Result<(), Diagnostic> {
            // SAFETY: pipe2 once + sigaction with valid handler.
            unsafe {
                let pipe = *PIPE.get_or_init(|| {
                    let mut fds = [0i32; 2];
                    if libc::pipe2(fds.as_mut_ptr(), libc::O_NONBLOCK | libc::O_CLOEXEC) != 0 {
                        return (-1, -1);
                    }
                    (fds[0], fds[1])
                });
                if pipe.0 < 0 {
                    return Err(last_error("pipe2 failed"));
                }
                self.pipe = Some(pipe);
                PIPE_WRITE.store(pipe.1, Ordering::SeqCst);
                for sig in MANAGED {
                    let mut action: libc::sigaction = std::mem::zeroed();
                    action.sa_sigaction = on_signal as *const () as usize;
                    libc::sigemptyset(&mut action.sa_mask);
                    action.sa_flags = 0; // no SA_RESTART
                    let mut old: libc::sigaction = std::mem::zeroed();
                    if libc::sigaction(sig, &action, &mut old) != 0 {
                        return Err(last_error("sigaction failed"));
                    }
                    self.dispositions.push((sig, old));
                }
            }
            Ok(())
        }

        fn uninstall_signals(&mut self) {
            let old_mask = Self::block_managed();
            // SAFETY: restore dispositions before closing the pipe so
            // no handler can write to a closed descriptor.
            unsafe {
                for (sig, old) in self.dispositions.drain(..) {
                    libc::sigaction(sig, &old, std::ptr::null_mut());
                }
                PIPE_WRITE.store(-1, Ordering::SeqCst);
                // Pipe intentionally never closed (process lifetime).
                self.pipe = None;
            }
            PENDING.store(0, Ordering::SeqCst);
            Self::restore_mask(&old_mask);
        }

        fn apply_profile(&self) -> Result<(), Diagnostic> {
            let Some(saved) = self.saved else {
                return Ok(());
            };
            let mut raw = saved;
            raw.c_iflag &= !(libc::BRKINT
                | libc::ICRNL
                | libc::INLCR
                | libc::IGNCR
                | libc::IXON
                | libc::IXOFF
                | libc::ISTRIP);
            raw.c_lflag &= !(libc::ICANON
                | libc::ECHO
                | libc::ECHOE
                | libc::ECHOK
                | libc::ECHONL
                | libc::IEXTEN);
            raw.c_cc[libc::VMIN] = 0;
            raw.c_cc[libc::VTIME] = 0;
            // SAFETY: tcsetattr on stdin.
            if !tcsetattr_retry(&raw) {
                return Err(last_error("tcsetattr reapply failed"));
            }
            Ok(())
        }

        fn restore_termios(&self) -> Result<(), Diagnostic> {
            if let Some(saved) = self.saved {
                // SAFETY: tcsetattr on stdin with saved state.
                if !tcsetattr_retry(&saved) {
                    return Err(last_error("terminal restore failed"));
                }
            }
            Ok(())
        }

        fn take_pending(&mut self, deadline: &mut Instant) -> Result<(), Diagnostic> {
            loop {
                let mask = PENDING.swap(0, Ordering::SeqCst);
                if mask == 0 {
                    return Ok(());
                }
                for sig in MANAGED {
                    if mask & (1u32 << (sig as u32)) != 0 {
                        self.handle_signal(sig, deadline)?;
                    }
                }
            }
        }

        pub fn poll_interrupt(&mut self) -> Option<Diagnostic> {
            self.saved?;
            let mut deadline = Instant::now();
            self.take_pending(&mut deadline).err()
        }

        /// Handle one pending signal in normal context. Termination
        /// re-raises with the previous disposition (never returns in
        /// the default case). Stop suspends then reapplies profile.
        fn handle_signal(&mut self, sig: i32, deadline: &mut Instant) -> Result<(), Diagnostic> {
            let is_stop = matches!(sig, libc::SIGTSTP | libc::SIGTTIN | libc::SIGTTOU);
            self.restore_termios()?;
            if is_stop {
                let stopped_at = Instant::now();
                // SAFETY: default disposition, unblock, re-raise to stop;
                // execution resumes here after SIGCONT.
                unsafe {
                    let mut dfl: libc::sigaction = std::mem::zeroed();
                    dfl.sa_sigaction = libc::SIG_DFL;
                    libc::sigemptyset(&mut dfl.sa_mask);
                    libc::sigaction(sig, &dfl, std::ptr::null_mut());
                    let mut set: libc::sigset_t = std::mem::zeroed();
                    libc::sigemptyset(&mut set);
                    libc::sigaddset(&mut set, sig);
                    libc::sigprocmask(libc::SIG_UNBLOCK, &set, std::ptr::null_mut());
                    libc::raise(sig);
                    // Resumed: reinstall our handler for this signal.
                    let mut action: libc::sigaction = std::mem::zeroed();
                    action.sa_sigaction = on_signal as *const () as usize;
                    libc::sigemptyset(&mut action.sa_mask);
                    libc::sigaction(sig, &action, std::ptr::null_mut());
                }
                *deadline += stopped_at.elapsed();
                if let Err(e) = self.apply_profile() {
                    // Session invalidated; saved state retained so
                    // end()/cleanup can still attempt final restore.
                    self.invalid = true;
                    self.uninstall_signals();
                    return Err(e);
                }
                Ok(())
            } else {
                let old = self
                    .dispositions
                    .iter()
                    .find(|(s, _)| *s == sig)
                    .map(|(_, a)| *a);
                self.uninstall_signals();
                self.saved = None;
                // SAFETY: restore previous disposition and re-deliver.
                unsafe {
                    if let Some(old) = old {
                        libc::sigaction(sig, &old, std::ptr::null_mut());
                    }
                    libc::raise(sig);
                }
                Ok(())
            }
        }

        pub fn cleanup(&mut self) {
            if self.saved.is_some() {
                let _ = self.end();
            }
        }

        fn fill(&mut self, deadline: &mut Instant) -> Result<bool, Diagnostic> {
            self.take_pending(deadline)?;
            if !self.pending.is_empty() {
                return Ok(true);
            }
            loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                let timeout = i32::try_from(remaining.as_millis()).unwrap_or(i32::MAX);
                let pipe_r = self.pipe.map(|(r, _)| r).unwrap_or(-1);
                let mut pfds = [
                    libc::pollfd {
                        fd: libc::STDIN_FILENO,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                    libc::pollfd {
                        fd: pipe_r,
                        events: libc::POLLIN,
                        revents: 0,
                    },
                ];
                // SAFETY: poll on stdin and the self-pipe.
                let rc = unsafe { libc::poll(pfds.as_mut_ptr(), 2, timeout) };
                if rc > 0 && pfds[1].revents & libc::POLLIN != 0 {
                    let mut sigbuf = [0u8; 32];
                    // SAFETY: drain the self-pipe.
                    let n = unsafe {
                        libc::read(
                            pipe_r,
                            sigbuf.as_mut_ptr().cast::<libc::c_void>(),
                            sigbuf.len(),
                        )
                    };
                    if n > 0 {
                        self.take_pending(deadline)?;
                        if pfds[0].revents & libc::POLLIN == 0 {
                            continue;
                        }
                    }
                }
                if rc == 0 {
                    return Ok(false);
                }
                if rc < 0 {
                    let e = std::io::Error::last_os_error();
                    if e.kind() == std::io::ErrorKind::Interrupted {
                        if Instant::now() >= *deadline {
                            return Ok(false);
                        }
                        continue;
                    }
                    return Err(io_diag(format!("poll failed: {e}")));
                }
                let mut buf = [0u8; 64];
                // SAFETY: read into a stack buffer.
                let n = unsafe {
                    libc::read(
                        libc::STDIN_FILENO,
                        buf.as_mut_ptr().cast::<libc::c_void>(),
                        buf.len(),
                    )
                };
                if n < 0 {
                    let e = std::io::Error::last_os_error();
                    if e.kind() == std::io::ErrorKind::Interrupted {
                        continue;
                    }
                    return Err(io_diag(format!("terminal read failed: {e}")));
                }
                if n == 0 {
                    return Ok(false);
                }
                self.pending.extend(&buf[..n as usize]);
                return Ok(true);
            }
        }

        fn next_byte(&mut self, deadline: &mut Instant) -> Result<Option<u8>, Diagnostic> {
            if self.fill(deadline)? {
                Ok(self.pending.pop_front())
            } else {
                Ok(None)
            }
        }

        pub fn read(&mut self, timeout_ms: u32) -> Result<Option<String>, Diagnostic> {
            if self.invalid {
                return Err(io_diag("terminal session is invalid".into()));
            }
            if self.invalid {
                return Err(io_diag("terminal session is invalid".into()));
            }
            if self.saved.is_none() {
                return Err(unsupported(
                    "terminal_read requires an active terminal session",
                ));
            }
            let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
            let mut deadline = deadline;
            let Some(byte) = self.next_byte(&mut deadline)? else {
                return Ok(None);
            };
            let token = match byte {
                0x20..=0x7E => (byte as char).to_string(),
                b'\r' | b'\n' => "enter".into(),
                b'\t' => "tab".into(),
                0x7F | 0x08 => "backspace".into(),
                0x1B => self.read_escape(&mut deadline)?,
                _ => {
                    // Consume already-pending UTF-8 continuation bytes.
                    let extra = match byte {
                        0xC0..=0xDF => 1,
                        0xE0..=0xEF => 2,
                        0xF0..=0xF7 => 3,
                        _ => 0,
                    };
                    for _ in 0..extra {
                        match self.pending.front() {
                            Some(b) if (0x80..=0xBF).contains(b) => {
                                self.pending.pop_front();
                            }
                            _ => break,
                        }
                    }
                    "unknown".into()
                }
            };
            Ok(Some(token))
        }

        fn read_escape(&mut self, deadline: &mut Instant) -> Result<String, Diagnostic> {
            let mut esc_deadline =
                std::cmp::min(*deadline, Instant::now() + Duration::from_millis(50));
            let Some(second) = self.next_byte(&mut esc_deadline)? else {
                return Ok("escape".into());
            };
            if second != b'[' && second != b'O' {
                return Ok("unknown".into());
            }
            let Some(third) = self.next_byte(&mut esc_deadline)? else {
                return Ok("unknown".into());
            };
            match third {
                b'A' => Ok("up".into()),
                b'B' => Ok("down".into()),
                b'C' => Ok("right".into()),
                b'D' => Ok("left".into()),
                _ => {
                    // Consume a bounded CSI tail up to its final byte.
                    let mut consumed = 3;
                    let mut cur = third;
                    while consumed < 16 && !(0x40..=0x7E).contains(&cur) {
                        match self.next_byte(&mut esc_deadline)? {
                            Some(b) => {
                                cur = b;
                                consumed += 1;
                            }
                            None => break,
                        }
                    }
                    Ok("unknown".into())
                }
            }
        }
    }

    impl Drop for Coordinator {
        fn drop(&mut self) {
            self.cleanup();
        }
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::*;
    pub struct Coordinator;
    impl Coordinator {
        pub fn new() -> Self {
            Self
        }
        pub fn info(&mut self) -> Result<TerminalInfo, Diagnostic> {
            Ok(TerminalInfo::default())
        }
        pub fn write(&mut self, text: &str) -> Result<(), Diagnostic> {
            let stdout = std::io::stdout();
            let mut lock = stdout.lock();
            lock.write_all(text.as_bytes())
                .and_then(|()| lock.flush())
                .map_err(|e| io_diag(format!("terminal_write failed: {e}")))
        }
        pub fn begin(&mut self) -> Result<(), Diagnostic> {
            Err(unsupported(
                "terminal sessions are not supported on this platform",
            ))
        }
        pub fn end(&mut self) -> Result<(), Diagnostic> {
            Err(io_diag("no active terminal session".into()))
        }
        pub fn read(&mut self, _t: u32) -> Result<Option<String>, Diagnostic> {
            Err(unsupported(
                "terminal_read requires an active terminal session",
            ))
        }
        pub fn cleanup(&mut self) {}
        pub fn poll_interrupt(&mut self) -> Option<Diagnostic> {
            None
        }
    }
}

pub use imp::Coordinator;
