//! Linux terminal session implementation (T2b). Signal handling and
//! job control are T2c: restoration on signal termination is NOT
//! guaranteed by this tranche.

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

    pub struct Coordinator {
        saved: Option<libc::termios>,
        pending: VecDeque<u8>,
    }

    fn last_error(context: &str) -> Diagnostic {
        io_diag(format!("{context}: {}", std::io::Error::last_os_error()))
    }

    impl Coordinator {
        pub fn new() -> Self {
            Self {
                saved: None,
                pending: VecDeque::new(),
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
                if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &raw) != 0 {
                    let err = last_error("tcsetattr failed");
                    libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &saved);
                    return Err(err);
                }
                self.saved = Some(saved);
                self.pending.clear();
                Ok(())
            }
        }

        pub fn end(&mut self) -> Result<(), Diagnostic> {
            let Some(saved) = self.saved else {
                return Err(io_diag("no active terminal session".into()));
            };
            // SAFETY: restoring the exact saved termios on stdin.
            unsafe {
                if libc::tcsetattr(libc::STDIN_FILENO, libc::TCSANOW, &saved) != 0 {
                    return Err(last_error("terminal restore failed"));
                }
            }
            self.saved = None;
            self.pending.clear();
            Ok(())
        }

        pub fn cleanup(&mut self) {
            if self.saved.is_some() {
                let _ = self.end();
            }
        }

        fn fill(&mut self, deadline: Instant) -> Result<bool, Diagnostic> {
            if !self.pending.is_empty() {
                return Ok(true);
            }
            loop {
                let remaining = deadline.saturating_duration_since(Instant::now());
                let timeout = i32::try_from(remaining.as_millis()).unwrap_or(i32::MAX);
                let mut pfd = libc::pollfd {
                    fd: libc::STDIN_FILENO,
                    events: libc::POLLIN,
                    revents: 0,
                };
                // SAFETY: poll on stdin, one pollfd.
                let rc = unsafe { libc::poll(&mut pfd, 1, timeout) };
                if rc == 0 {
                    return Ok(false);
                }
                if rc < 0 {
                    let e = std::io::Error::last_os_error();
                    if e.kind() == std::io::ErrorKind::Interrupted {
                        if Instant::now() >= deadline {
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

        fn next_byte(&mut self, deadline: Instant) -> Result<Option<u8>, Diagnostic> {
            if self.fill(deadline)? {
                Ok(self.pending.pop_front())
            } else {
                Ok(None)
            }
        }

        pub fn read(&mut self, timeout_ms: u32) -> Result<Option<String>, Diagnostic> {
            if self.saved.is_none() {
                return Err(unsupported(
                    "terminal_read requires an active terminal session",
                ));
            }
            let deadline = Instant::now() + Duration::from_millis(u64::from(timeout_ms));
            let Some(byte) = self.next_byte(deadline)? else {
                return Ok(None);
            };
            let token = match byte {
                0x20..=0x7E => (byte as char).to_string(),
                b'\r' | b'\n' => "enter".into(),
                b'\t' => "tab".into(),
                0x7F | 0x08 => "backspace".into(),
                0x1B => self.read_escape(deadline)?,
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

        fn read_escape(&mut self, deadline: Instant) -> Result<String, Diagnostic> {
            let esc_deadline = std::cmp::min(deadline, Instant::now() + Duration::from_millis(50));
            let Some(second) = self.next_byte(esc_deadline)? else {
                return Ok("escape".into());
            };
            if second != b'[' && second != b'O' {
                return Ok("unknown".into());
            }
            let Some(third) = self.next_byte(esc_deadline)? else {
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
                        match self.next_byte(esc_deadline)? {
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
    }
}

pub use imp::Coordinator;
