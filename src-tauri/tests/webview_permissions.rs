//! Guards the "no remote content, no webview permissions" rule in AGENTS.md.
//! Widening either one should be a deliberate edit to this file.
//! `connect-src` allows only Tauri's bridge to the commands in `main.rs`.
//! Windows serves that bridge from `http://ipc.localhost` inside the webview.

use std::{error::Error, path::Path};

#[test]
fn csp_allows_only_bundled_content() -> Result<(), Box<dyn Error>> {
    let config: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json"))?;
    let csp = config["app"]["security"]["csp"]
        .as_str()
        .ok_or("tauri.conf.json must set app.security.csp")?;

    assert!(csp.contains("default-src 'none'"));
    for directive in csp.split(';') {
        let allowed: &[&str] = if directive.trim_start().starts_with("connect-src ") {
            &["ipc:", "http://ipc.localhost"]
        } else {
            &["'none'", "'self'", "data:"]
        };
        for source in directive.split_whitespace().skip(1) {
            assert!(
                allowed.contains(&source),
                "unexpected CSP source {source} in {directive}"
            );
        }
    }
    Ok(())
}

#[test]
fn webview_has_no_capabilities() {
    let config: serde_json::Value =
        serde_json::from_str(include_str!("../tauri.conf.json")).expect("valid Tauri config");
    assert!(config["app"]["security"]["capabilities"].is_null());
    let capabilities = Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities");
    assert!(
        !capabilities.exists(),
        "this build needs no webview permissions"
    );
}
