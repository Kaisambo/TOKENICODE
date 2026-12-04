// Exercise the pure translator without starting Tauri or contacting a provider.
use tokenicode_lib::codex::{models, translate_request};

use serde_json::Value;

#[test]
fn read_cycle_matches_reference() {
    let fixture: Value = serde_json::from_str(include_str!("fixtures/codex/request/read-cycle.json")).unwrap();
    let body = &fixture["incoming"];
    let model = models::resolve_model(body["model"].as_str().unwrap(), None).unwrap();
    let actual = translate_request::translate(body, model).unwrap();
    assert_eq!(actual, fixture["expected"]);
}

#[test]
fn model_override_precedes_alias_and_rejects_unknown_values() {
    use models::resolve_model;
    assert_eq!(resolve_model("CLAUDE-OPUS-4", None), Ok("gpt-6.2-astra"));
    assert_eq!(resolve_model("claude-haiku", Some("")), Ok("gpt-6-luna"));
    assert_eq!(resolve_model("gpt-6-luna", None), Ok("gpt-6.2-sol"));
    assert_eq!(resolve_model("opus", Some("gpt-6-luna")), Ok("gpt-6-luna"));
    assert_eq!(resolve_model("opus", Some("unknown")), Err("unsupported_model"));
}
