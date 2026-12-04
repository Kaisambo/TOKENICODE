#[path = "../src/codex/models.rs"]
mod models;

#[test]
fn tier_aliases_and_explicit_overrides_match_node() {
    let cases = [
        ("Claude-OPUS-preview", None, Ok("gpt-6.2-astra")),
        ("claude-haiku", None, Ok("gpt-6-luna")),
        ("gpt-6-luna", None, Ok("gpt-6.2-sol")),
        ("claude-haiku", Some(""), Ok("gpt-6-luna")),
        ("claude-opus", Some("gpt-6-luna"), Ok("gpt-6-luna")),
        ("claude-opus", Some("unknown"), Err("unsupported_model")),
    ];
    for (incoming, explicit, expected) in cases {
        assert_eq!(models::resolve_model(incoming, explicit), expected, "{incoming} / {explicit:?}");
    }
}
