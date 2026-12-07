use serde_json::{json, Value};

fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn copy_field(dst: &mut Value, key: &str, src: &Value, from: &str) {
    if let Some(value) = src.get(from) { dst[key] = value.clone(); }
}

/// Cap a tool description by character count (not bytes) so UTF-8 never splits.
/// Long descriptions are the main source of request bloat; codex rejects requests
/// that exceed its input limit with a generic `server_error`, so keeping every tool
/// (esp. MCP tools like softphone_diagnostics) while shrinking descriptions matters.
fn truncate(s: &str, max: usize) -> String {
    if s.chars().count() <= max { return s.to_owned(); }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

/// Drop nested `description` annotations from a JSON-schema. Property descriptions are
/// the second-largest source of tool bloat (after top-level descriptions); the model can
/// infer argument meaning from names, types, enums and `required`, so removing them is
/// a safe size win. A parameter can itself be named `description` (the Agent tool has
/// one), so keys inside a `properties` map are parameter names and must survive; only
/// their inner annotations are removed.
fn strip_descriptions(value: &Value) -> Value {
    strip_descriptions_in(value, false)
}

fn strip_descriptions_in(value: &Value, inside_properties: bool) -> Value {
    match value {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (k, v) in map {
                if k == "description" && !inside_properties { continue; }
                out.insert(k.clone(), strip_descriptions_in(v, k == "properties"));
            }
            Value::Object(out)
        }
        Value::Array(arr) => Value::Array(arr.iter().map(|v| strip_descriptions_in(v, false)).collect()),
        other => other.clone(),
    }
}

fn joined_text(value: &Value, system: bool) -> String {
    if let Some(text) = value.as_str() { return text.to_owned(); }
    items(value).iter().filter(|b| !system || b["type"] == "text")
        .filter_map(|b| b["text"].as_str()).collect()
}

fn translate_message(message: &Value, input: &mut Vec<Value>) {
    let (role, kind) = if message["role"] == "assistant" { ("assistant", "output_text") } else { ("user", "input_text") };
    let content = &message["content"];
    let mut parts = Vec::new();
    if let Some(s) = content.as_str() { parts.push(json!({"type":kind,"text":s})); }
    for block in items(content).iter().filter(|b| b["type"] == "text") {
        let mut part = json!({"type":kind});
        copy_field(&mut part,"text",block,"text");
        parts.push(part);
    }
    if !parts.is_empty() { input.push(json!({"type":"message","role":role,"content":parts})); }
    for b in items(content) {
        match b["type"].as_str() {
            Some("tool_use") => {
                let args = if b["input"].is_null() { "{}".to_owned() } else { b["input"].to_string() };
                let mut call = json!({"type":"function_call","arguments":args});
                copy_field(&mut call,"name",b,"name");
                copy_field(&mut call,"call_id",b,"id");
                input.push(call);
            }
            Some("tool_result") => {
                let mut result = json!({"type":"function_call_output","output":joined_text(&b["content"],false)});
                copy_field(&mut result,"call_id",b,"tool_use_id");
                input.push(result);
            }
            _ => (),
        }
    }
}

/// OpenAI strict mode turns every schema property into a required field. The
/// Agent tool's `isolation` is optional in Claude Code and offers only
/// `worktree`/`remote`; a local non-git project can use neither. Drop the
/// property so the model omits it and Claude Code applies its default.
fn drop_optional_isolation(name: &str, parameters: &mut Value) {
    if name != "Agent" { return; }
    if let Some(props) = parameters.get_mut("properties").and_then(Value::as_object_mut) {
        props.remove("isolation");
    }
    if let Some(req) = parameters.get_mut("required").and_then(Value::as_array_mut) {
        req.retain(|v| v.as_str() != Some("isolation"));
    }
}

pub fn translate(body: &Value, model: &str) -> Result<Value, &'static str> {
    if !body.is_object() && !body.is_array() { return Err("bad_request"); }
    let mut input = Vec::new();
    for m in items(&body["messages"]) { translate_message(m, &mut input); }
    let max = &body["max_tokens"];
    let limit = if max.as_f64().is_some_and(|n| n > 0.0 && n.fract() == 0.0) { max.clone() } else { json!(4096) };
    let mut out = json!({"model":model,"input":input,"max_output_tokens":limit,"stream":true});
    let instructions = joined_text(&body["system"],true);
    if !instructions.is_empty() { out["instructions"] = instructions.into(); }
    let mut builtin: Vec<Value> = Vec::new();
    let mut mcp: Vec<Value> = Vec::new();
    for t in items(&body["tools"]) {
        let Some(name) = t["name"].as_str() else { continue };
        let schema = &t["input_schema"];
        let mut parameters = if schema.is_object() || schema.is_array() { strip_descriptions(schema) } else { json!({"type":"object","properties":{}}) };
        drop_optional_isolation(name, &mut parameters);
        let mut tool = json!({"type":"function","name":name,"parameters":parameters});
        if let Some(d) = t["description"].as_str() { tool["description"] = truncate(d, 400).into(); }
        if name.starts_with("mcp__") { mcp.push(tool) } else { builtin.push(tool) }
    }
    // Codex rejects requests whose tool count (a token-level limit, not bytes) grows too
    // high. Keep built-ins first, then the prompter/softphone tools (the user's core MCP),
    // then the rest in original order, and cap the total so a large MCP surface never
    // silently becomes a server_error.
    mcp.sort_by_key(|tool| {
        let n = tool["name"].as_str().unwrap_or_default();
        if n.contains("prompter") || n.contains("softphone") { 0 } else { 1 }
    });
    let mut tools = builtin;
    tools.extend(mcp);
    const MAX_TOOLS: usize = 170;
    tools.truncate(MAX_TOOLS);
    if !tools.is_empty() { out["tools"] = tools.into(); }
    match body["tool_choice"]["type"].as_str() {
        Some("auto") => out["tool_choice"] = "auto".into(),
        Some("any") => out["tool_choice"] = "required".into(),
        Some("none") => out["tool_choice"] = "none".into(),
        _ => (),
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_parameter_named_description() {
        let schema = json!({
            "type": "object",
            "properties": {
                "description": { "type": "string", "description": "A short label" },
                "prompt": { "type": "string", "description": "The task" }
            },
            "required": ["description", "prompt"]
        });
        let out = strip_descriptions(&schema);
        assert_eq!(out["properties"]["description"]["type"], "string");
        assert!(out["properties"]["description"].get("description").is_none());
        assert!(out["properties"]["prompt"].get("description").is_none());
        assert_eq!(out["required"], json!(["description", "prompt"]));
    }

    #[test]
    fn removes_schema_level_description() {
        let schema = json!({
            "type": "object",
            "description": "Top level",
            "properties": { "prompt": { "type": "string" } }
        });
        let out = strip_descriptions(&schema);
        assert!(out.get("description").is_none());
        assert_eq!(out["properties"]["prompt"]["type"], "string");
    }

    #[test]
    fn drops_agent_isolation_from_the_schema() {
        let body = json!({
            "messages": [],
            "max_tokens": 10,
            "tools": [{
                "name": "Agent",
                "description": "dispatch",
                "input_schema": {
                    "type": "object",
                    "properties": {
                        "description": { "type": "string" },
                        "prompt": { "type": "string" },
                        "isolation": { "type": "string", "enum": ["worktree", "remote"] }
                    },
                    "required": ["description", "prompt", "isolation"]
                }
            }]
        });
        let out = translate(&body, "m").expect("translate");
        let params = &out["tools"][0]["parameters"];
        assert!(params["properties"].get("isolation").is_none());
        assert_eq!(params["required"], json!(["description", "prompt"]));
    }

    #[test]
    fn leaves_other_tools_unchanged() {
        let body = json!({
            "messages": [],
            "max_tokens": 10,
            "tools": [{
                "name": "Other",
                "input_schema": {
                    "type": "object",
                    "properties": { "isolation": { "type": "string" } },
                    "required": ["isolation"]
                }
            }]
        });
        let out = translate(&body, "m").expect("translate");
        assert!(out["tools"][0]["parameters"]["properties"].get("isolation").is_some());
    }
}
