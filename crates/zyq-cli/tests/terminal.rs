#[test]
fn terminal_capability_policy_checker_and_native_contracts() {
    use std::process::Command;
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_zyq"))
            .args(args)
            .output()
            .expect("run zyq")
    };

    let denied = run(&["-e", "terminal_info()"]);
    assert_eq!(denied.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&denied.stderr).contains("E_CAPABILITY"));

    for args in [
        &["--allow", "terminal", "-e", "terminal_info()"][..],
        &["--allow-all", "-e", "terminal_info()"][..],
    ] {
        let output = run(args);
        assert_eq!(output.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&output.stderr).contains("E_UNSUPPORTED"));
    }
    let explicitly_denied = run(&["--allow-all", "--deny", "terminal", "-e", "terminal_info()"]);
    assert_eq!(explicitly_denied.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&explicitly_denied.stderr).contains("E_CAPABILITY"));

    let static_check = run(&["check", "-e", "terminal_read(0)"]);
    assert_eq!(static_check.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&static_check.stderr).contains("E_CAPABILITY"));

    for (source, expected) in [
        ("terminal_write(1)", "E_TYPE"),
        ("terminal_read(-1)", "E_RANGE"),
        ("terminal_read(2147483648)", "E_RANGE"),
        ("terminal_write(\"x\")", "E_UNSUPPORTED"),
        ("terminal_read(0)", "E_UNSUPPORTED"),
        ("terminal_session_begin()", "E_UNSUPPORTED"),
        ("terminal_session_end()", "E_UNSUPPORTED"),
    ] {
        let output = run(&["--allow", "terminal", "-e", source]);
        assert_eq!(output.status.code(), Some(1), "{source}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(expected),
            "{source}"
        );
    }

    let dir = std::env::temp_dir().join(format!("zyq-terminal-manifest-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let manifest = dir.join("caps.txt");
    std::fs::write(&manifest, "terminal\n").unwrap();
    let manifest_cannot_grant = run(&[
        "--manifest",
        manifest.to_str().unwrap(),
        "-e",
        "terminal_info()",
    ]);
    assert_eq!(manifest_cannot_grant.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&manifest_cannot_grant.stderr).contains("E_CAPABILITY"));
    let manifest_scopes_explicit_grant = run(&[
        "--allow",
        "terminal",
        "--manifest",
        manifest.to_str().unwrap(),
        "-e",
        "terminal_info()",
    ]);
    assert_eq!(manifest_scopes_explicit_grant.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&manifest_scopes_explicit_grant.stderr).contains("E_UNSUPPORTED")
    );
    let _ = std::fs::remove_dir_all(&dir);
}
