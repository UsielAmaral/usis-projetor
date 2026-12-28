//! Second monitor on an X11 session must fail with its own reason, before desktop or projector is asked.
//! Own file: it changes process-wide env vars.
#![cfg(target_os = "linux")]

use std::sync::atomic::AtomicBool;

use libremp_core::session::{run, CastOptions, FailKind};

#[test]
fn extend_on_x11_says_not_wayland() {
    std::env::set_var("XDG_SESSION_TYPE", "x11");
    std::env::remove_var("WAYLAND_DISPLAY");

    let opts = CastOptions { extend: true, give_up_after: Some(1), ..Default::default() };
    let mut events = Vec::new();
    let err = run(&opts, &AtomicBool::new(true), &mut |e| events.push(e)).unwrap_err();

    assert_eq!(err.kind, FailKind::NotWayland);
    assert_eq!(serde_json::to_value(err.kind).unwrap(), "not_wayland");
    assert!(events.is_empty());
}
