use serde_json::{json, Value};

fn items(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}

fn copy_field(dst: &mut Value, key: &str, src: &Value, from: &str) {
    if let Some(value) = src.get(from) { dst[key] = value.clone(); }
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

pub fn translate(body: &Value, model: &str) -> Result<Value, &'static str> {
    if !body.is_object() && !body.is_array() { return Err("bad_request"); }
    let mut input = Vec::new();
    for m in items(&body["messages"]) { translate_message(m, &mut input); }
    let max = &body["max_tokens"];
    let limit = if max.as_f64().is_some_and(|n| n > 0.0 && n.fract() == 0.0) { max.clone() } else { json!(4096) };
    let mut out = json!({"model":model,"input":input,"max_output_tokens":limit,"stream":true});
    let instructions = joined_text(&body["system"],true);
    if !instructions.is_empty() { out["instructions"] = instructions.into(); }
    let tools: Vec<_> = items(&body["tools"]).iter().filter_map(|t| {
        let name = t["name"].as_str()?;
        let schema = &t["input_schema"];
        let parameters = if schema.is_object() || schema.is_array() { schema.clone() } else { json!({"type":"object","properties":{}}) };
        let mut tool = json!({"type":"function","name":name,"parameters":parameters});
        if let Some(d) = t["description"].as_str() { tool["description"] = d.into(); }
        Some(tool)
    }).collect();
    if !tools.is_empty() { out["tools"] = tools.into(); }
    match body["tool_choice"]["type"].as_str() {
        Some("auto") => out["tool_choice"] = "auto".into(),
        Some("any") => out["tool_choice"] = "required".into(),
        Some("none") => out["tool_choice"] = "none".into(),
        _ => (),
    }
    Ok(out)
}
