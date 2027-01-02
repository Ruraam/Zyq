//! T2b PTY tests: real session, inter-call keys, exact restore.
#![cfg(target_os = "linux")]

use std::ffi::CStr;
use std::io::{Read, Write};
use std::os::unix::io::FromRawFd;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

#[test]
fn pty_session_reads_keys_and_restores_termios() {
    // SAFETY: posix_openpt/grantpt/unlockpt/ptsname standard PTY setup.
    let (master, slave_name) = unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(m >= 0);
        assert_eq!(libc::grantpt(m), 0);
        assert_eq!(libc::unlockpt(m), 0);
        let name = CStr::from_ptr(libc::ptsname(m))
            .to_string_lossy()
            .into_owned();
        (m, name)
    };
    let slave = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&slave_name)
        .unwrap();
    let slave_fd = std::os::unix::io::AsRawFd::as_raw_fd(&slave);
    let mut before: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut before) }, 0);

    let script = std::env::temp_dir().join("zyq-pty-test.zyq");
    std::fs::write(&script, "terminal_session_begin()\n> terminal_read(3000)\n> terminal_read(3000)\n> terminal_read(200)\nterminal_session_end()\n> \"done\"\n").unwrap();

    let stdin = slave.try_clone().unwrap();
    let stdout = slave.try_clone().unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--allow", "terminal"])
        .arg(&script)
        .stdin(Stdio::from(stdin))
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    let mut master_file = unsafe { std::fs::File::from_raw_fd(master) };
    std::thread::sleep(Duration::from_millis(400));
    master_file.write_all(b"q").unwrap();
    std::thread::sleep(Duration::from_millis(200));
    master_file.write_all(b"\x1b[A").unwrap();

    let mut out = String::new();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut buf = [0u8; 1024];
    while Instant::now() < deadline && !out.contains("done") {
        match master_file.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => out.push_str(&String::from_utf8_lossy(&buf[..n])),
            Err(_) => break,
        }
    }
    let status = child.wait().unwrap();
    assert!(status.success(), "output: {out}");
    assert!(
        out.contains('q') && out.contains("up") && out.contains("none"),
        "output: {out}"
    );

    let mut after: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut after) }, 0);
    assert_eq!(before.c_iflag, after.c_iflag);
    assert_eq!(before.c_lflag, after.c_lflag);
    assert_eq!(before.c_oflag, after.c_oflag);
    assert_eq!(before.c_cflag, after.c_cflag);
    assert_eq!(before.c_cc, after.c_cc);
}

#[test]
fn non_tty_session_begin_is_unsupported() {
    let script = std::env::temp_dir().join("zyq-nonpty-test.zyq");
    std::fs::write(&script, "> terminal_session_begin()\n").unwrap();
    let output = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--allow", "terminal"])
        .arg(&script)
        .stdin(Stdio::null())
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    assert!(text.contains("E_UNSUPPORTED"), "output: {text}");
}

#[test]
fn sigint_during_read_restores_termios_and_kills_by_signal() {
    use std::os::unix::process::ExitStatusExt;
    let (master, slave_name) = unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(m >= 0);
        assert_eq!(libc::grantpt(m), 0);
        assert_eq!(libc::unlockpt(m), 0);
        (
            m,
            CStr::from_ptr(libc::ptsname(m))
                .to_string_lossy()
                .into_owned(),
        )
    };
    let mut master_file = unsafe { std::fs::File::from_raw_fd(master) };
    let slave = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&slave_name)
        .unwrap();
    let slave_fd = std::os::unix::io::AsRawFd::as_raw_fd(&slave);
    let mut before: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut before) }, 0);
    let script = std::env::temp_dir().join("zyq-pty-sigint.zyq");
    std::fs::write(
        &script,
        "terminal_session_begin()\nterminal_write(\"ZYQ_SESSION_READY\")\n> terminal_read(10000)\n",
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--allow", "terminal"])
        .arg(&script)
        .stdin(Stdio::from(slave.try_clone().unwrap()))
        .stdout(Stdio::from(slave.try_clone().unwrap()))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    wait_for_marker(&mut child, &mut master_file, b"ZYQ_SESSION_READY");
    unsafe {
        libc::kill(child.id() as i32, libc::SIGINT);
    }
    let status = child.wait().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGINT));
    let mut after: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut after) }, 0);
    assert_termios_equal(&before, &after);
}

fn spawn_pty(
    script_body: &str,
    name: &str,
) -> (
    std::process::Child,
    std::fs::File,
    std::fs::File,
    libc::termios,
) {
    let (master, slave_name) = unsafe {
        let m = libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY);
        assert!(m >= 0);
        assert_eq!(libc::grantpt(m), 0);
        assert_eq!(libc::unlockpt(m), 0);
        (
            m,
            CStr::from_ptr(libc::ptsname(m))
                .to_string_lossy()
                .into_owned(),
        )
    };
    let master_file = unsafe { std::fs::File::from_raw_fd(master) };
    let slave = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&slave_name)
        .unwrap();
    let slave_fd = std::os::unix::io::AsRawFd::as_raw_fd(&slave);
    let mut before: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut before) }, 0);
    let script = std::env::temp_dir().join(name);
    std::fs::write(&script, script_body).unwrap();
    let child = Command::new(env!("CARGO_BIN_EXE_zyq"))
        .args(["--allow", "terminal"])
        .arg(&script)
        .stdin(Stdio::from(slave.try_clone().unwrap()))
        .stdout(Stdio::from(slave.try_clone().unwrap()))
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    // Keep slave open via master_file pair: return slave as second file.
    (child, master_file, slave, before)
}

fn assert_termios_equal(before: &libc::termios, after: &libc::termios) {
    assert_eq!(before.c_iflag, after.c_iflag, "c_iflag");
    assert_eq!(before.c_oflag, after.c_oflag, "c_oflag");
    assert_eq!(before.c_cflag, after.c_cflag, "c_cflag");
    assert_eq!(before.c_lflag, after.c_lflag, "c_lflag");
    assert_eq!(before.c_line, after.c_line, "c_line");
    assert_eq!(before.c_cc, after.c_cc, "c_cc");
    assert_eq!(before.c_ispeed, after.c_ispeed, "c_ispeed");
    assert_eq!(before.c_ospeed, after.c_ospeed, "c_ospeed");
}

/// Wait until the child has entered its terminal session and emitted a marker.
/// This replaces timing-based sleeps that could signal before raw mode is set.
fn wait_for_marker(child: &mut std::process::Child, master: &mut std::fs::File, marker: &[u8]) {
    use std::os::unix::io::AsRawFd;

    let deadline = Instant::now() + Duration::from_secs(5);
    let mut output = Vec::new();
    while !output.windows(marker.len()).any(|window| window == marker) {
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!(
                "timed out waiting for PTY marker {:?}",
                String::from_utf8_lossy(marker)
            );
        }
        let mut pfd = libc::pollfd {
            fd: master.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let rc = unsafe { libc::poll(&mut pfd, 1, 100) };
        if rc < 0 {
            let error = std::io::Error::last_os_error();
            if error.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            let _ = child.kill();
            let _ = child.wait();
            panic!("poll on PTY master failed: {error}");
        }
        if rc > 0 && pfd.revents & libc::POLLIN != 0 {
            let mut chunk = [0u8; 128];
            match master.read(&mut chunk) {
                Ok(0) => {
                    let _ = child.wait();
                    panic!("PTY closed before marker");
                }
                Ok(n) => output.extend_from_slice(&chunk[..n]),
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    panic!("read from PTY master failed: {error}");
                }
            }
        }
        if let Some(status) = child.try_wait().unwrap() {
            panic!("child exited before PTY marker (status {status})");
        }
    }
}

#[test]
fn exit_during_session_restores_termios() {
    let (mut child, mut master, slave, before) = spawn_pty(
        "terminal_session_begin()\nterminal_write(\"ZYQ_SESSION_READY\")\nexit(3)\n",
        "zyq-pty-exit.zyq",
    );
    wait_for_marker(&mut child, &mut master, b"ZYQ_SESSION_READY");
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(3));
    let slave_fd = std::os::unix::io::AsRawFd::as_raw_fd(&slave);
    let mut after: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut after) }, 0);
    assert_termios_equal(&before, &after);
}

#[test]
fn sigterm_cpu_bound_restores_termios() {
    use std::os::unix::process::ExitStatusExt;
    let (mut child, mut master, slave, before) = spawn_pty(
        "terminal_session_begin()\nterminal_write(\"ZYQ_SESSION_READY\")\nx = 0\nwhile true { x = x + 1 }\n",
        "zyq-pty-cpu.zyq",
    );
    wait_for_marker(&mut child, &mut master, b"ZYQ_SESSION_READY");
    unsafe {
        libc::kill(child.id() as i32, libc::SIGTERM);
    }
    let status = child.wait().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGTERM));
    let slave_fd = std::os::unix::io::AsRawFd::as_raw_fd(&slave);
    let mut after: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut after) }, 0);
    assert_termios_equal(&before, &after);
}
