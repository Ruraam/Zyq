use zyq_core::{codes, Capability, Engine};
use zyq_std::{capability_for, install};

#[test]
fn all_terminal_natives_map_to_terminal_capability() {
    for name in ["terminal_info", "terminal_write", "terminal_session_begin", "terminal_session_end", "terminal_read"] {
        assert_eq!(capability_for(name), Some(Capability::Terminal), "{name}");
    }
}

#[test]
fn terminal_capability_is_checked_before_host_access_and_reported() {
    let mut denied = Engine::new();
    install(&mut denied);
    let error = denied.run("terminal_info()").unwrap_err();
    assert_eq!(error.code, codes::CAPABILITY);
    assert!(denied.used_capabilities().is_empty());

    let mut granted = Engine::new();
    install(&mut granted);
    granted.grant_capabilities([Capability::Terminal]);
    let error = granted.run("terminal_info()").unwrap_err();
    assert_eq!(error.code, codes::CAPABILITY); // no Host installed
    assert_eq!(granted.granted_capabilities(), vec![Capability::Terminal]);
    assert_eq!(granted.used_capabilities(), vec![Capability::Terminal]);
}
