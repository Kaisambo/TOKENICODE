use serde_json::{json, Value};

/// Incremental decoder matching the Node transport's LF-delimited frames.
/// Dropping the decoder discards an unterminated tail.
#[derive(Default)]
pub struct Decoder { pending: Vec<u8> }
impl Decoder {
    pub fn push(&mut self, bytes: &[u8]) -> Vec<Result<Value, serde_json::Error>> {
        let mut events = Vec::new();
        for &b in bytes {
            self.pending.push(b);
            if !self.pending.ends_with(b"\n\n") { continue; }
            let raw = String::from_utf8_lossy(&self.pending);
            let mut kind = "";
            let mut lines = Vec::new();
            for line in raw.lines() {
                if let Some(s) = line.strip_prefix("event:") { kind = s.trim(); }
                else if let Some(s) = line.strip_prefix("data:") { lines.push(s.trim()); }
            }
            if !lines.is_empty() {
                let event = serde_json::from_str::<Value>(&lines.join("\n")).map(|v| {
                    let mut event = json!({"type":kind});
                    if let Value::Object(fields) = v { event.as_object_mut().unwrap().extend(fields); }
                    event
                });
                let failed = event.is_err();
                events.push(event);
                if failed { self.pending.clear(); break; }
            }
            self.pending.clear();
        }
        events
    }
}

pub fn frame(event: &Value) -> String {
    format!("event: {}\ndata: {}\n\n", event["type"].as_str().unwrap_or_default(), event)
}
