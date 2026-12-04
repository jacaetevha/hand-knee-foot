use serde_json::Value;

fn config() -> Value {
    serde_json::from_str(include_str!("../tauri.conf.json")).unwrap()
}

#[test]
fn csp_allows_nothing_remote() {
    let config = config();
    let csp = config["app"]["security"]["csp"].as_str().unwrap();
    assert!(csp.contains("style-src 'self' 'unsafe-inline'"));
    assert!(csp.contains("font-src 'self' data:"));
    assert!(csp.contains("connect-src 'self' ipc: http://ipc.localhost"));
    assert!(!csp.contains("https:"));
    assert!(!csp.contains("unsafe-eval"));
    assert!(!csp.contains('*'));
    assert_eq!(csp.matches("http://").count(), 1, "only the IPC host");
}

#[test]
fn window_matches_the_dioxus_app() {
    let config = config();
    let window = &config["app"]["windows"][0];
    assert_eq!(window["label"], "main");
    assert_eq!(window["title"], "Hand, Knee & Foot");
    assert_eq!(window["width"], 1180);
    assert_eq!(window["height"], 820);
    assert_eq!(window["minWidth"], 768);
    assert_eq!(window["minHeight"], 560);
}

#[test]
fn the_window_grants_no_permissions() {
    let capability: Value =
        serde_json::from_str(include_str!("../capabilities/default.json")).unwrap();
    assert_eq!(capability["windows"], serde_json::json!(["main"]));
    assert_eq!(capability["permissions"], serde_json::json!([]));
}
