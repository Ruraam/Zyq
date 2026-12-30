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
    let master_file = unsafe { std::fs::File::from_raw_fd(master) };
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
        "terminal_session_begin()\n> terminal_read(10000)\n",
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
    std::thread::sleep(Duration::from_millis(500));
    unsafe {
        libc::kill(child.id() as i32, libc::SIGINT);
    }
    let status = child.wait().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGINT));
    let mut after: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut after) }, 0);
    assert_eq!(before.c_lflag, after.c_lflag);
    assert_eq!(before.c_iflag, after.c_iflag);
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

#[test]
fn exit_during_session_restores_termios() {
    let (mut child, _master, slave, before) =
        spawn_pty("terminal_session_begin()\nexit(3)\n", "zyq-pty-exit.zyq");
    let status = child.wait().unwrap();
    assert_eq!(status.code(), Some(3));
    let slave_fd = std::os::unix::io::AsRawFd::as_raw_fd(&slave);
    let mut after: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut after) }, 0);
    assert_eq!(before.c_lflag, after.c_lflag);
    assert_eq!(before.c_iflag, after.c_iflag);
}

#[test]
fn sigterm_cpu_bound_restores_termios() {
    use std::os::unix::process::ExitStatusExt;
    let (mut child, _master, slave, before) = spawn_pty(
        "terminal_session_begin()\nx = 0\nwhile true { x = x + 1 }\n",
        "zyq-pty-cpu.zyq",
    );
    std::thread::sleep(Duration::from_millis(600));
    unsafe {
        libc::kill(child.id() as i32, libc::SIGTERM);
    }
    let status = child.wait().unwrap();
    assert_eq!(status.signal(), Some(libc::SIGTERM));
    let slave_fd = std::os::unix::io::AsRawFd::as_raw_fd(&slave);
    let mut after: libc::termios = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { libc::tcgetattr(slave_fd, &mut after) }, 0);
    assert_eq!(before.c_lflag, after.c_lflag);
    assert_eq!(before.c_iflag, after.c_iflag);
}
