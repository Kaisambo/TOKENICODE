use serde_json::{json, Value};
use uuid::Uuid;

pub struct Projection {
    model: String,
    started: bool,
    open: bool,
    index: i64,
    tool: bool,
    terminal: bool,
}
impl Projection {
    pub fn new(model: &str) -> Self {
        Self { model: model.into(), started:false, open:false, index:-1, tool:false, terminal:false }
    }
    fn start(&mut self, out: &mut Vec<Value>) {
        if !self.started {
            self.started=true;
            out.push(json!({"type":"message_start","message":{"id":format!("msg_{}",Uuid::new_v4()),"type":"message","role":"assistant","content":[],"model":self.model,"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":0,"output_tokens":0}}}));
        }
    }
    fn close(&mut self,out:&mut Vec<Value>) {
        if self.open { out.push(json!({"type":"content_block_stop","index":self.index})); self.open=false; }
    }
    fn block(&mut self,out:&mut Vec<Value>,content:Value) {
        self.close(out); self.index+=1; self.open=true;
        out.push(json!({"type":"content_block_start","index":self.index,"content_block":content}));
    }
    fn end(&mut self,out:&mut Vec<Value>,limit:bool,usage:&Value) {
        self.close(out); self.terminal=true;
        let reason=if limit {"max_tokens"} else if self.tool {"tool_use"} else {"end_turn"};
        let tokens=usage.as_number().map_or_else(||json!(0),|n|json!(n));
        out.push(json!({"type":"message_delta","delta":{"stop_reason":reason,"stop_sequence":null},"usage":{"output_tokens":tokens}}));
        out.push(json!({"type":"message_stop"}));
    }
    pub fn push(&mut self,e:Value)->Vec<Value> {
        let mut out=Vec::new(); let kind=e["type"].as_str().unwrap_or_default();
        match kind {
            "response.created"=>self.start(&mut out),
            "response.output_item.added"=>{
                let item=&e["item"];
                match item["type"].as_str(){
                    Some("function_call")=>{
                        self.tool=true;
                        let id=["call_id","id"].into_iter().filter_map(|k|item[k].as_str()).find(|s|!s.is_empty()).map(str::to_owned).unwrap_or_else(||format!("call_{}",Uuid::new_v4()));
                        self.block(&mut out,json!({"type":"tool_use","id":id,"name":item["name"].as_str().unwrap_or_default(),"input":{}}));
                    }
                    Some("message")=>{self.start(&mut out);self.block(&mut out,json!({"type":"text","text":""}));}
                    _=>()
                }
            }
            "response.output_text.delta"|"response.function_call_arguments.delta"=>{
                self.start(&mut out); let text=kind=="response.output_text.delta";
                if text && !self.open {self.block(&mut out,json!({"type":"text","text":""}));}
                if let Some(s)=e["delta"].as_str().filter(|s|!s.is_empty()) {
                    let delta=if text {json!({"type":"text_delta","text":s})} else {json!({"type":"input_json_delta","partial_json":s})};
                    out.push(json!({"type":"content_block_delta","index":self.index,"delta":delta}));
                }
            }
            "response.output_item.done"=>self.close(&mut out),
            "response.completed"|"response.incomplete"=>{
                self.start(&mut out);let r=&e["response"];
                self.end(&mut out,kind=="response.incomplete" && r["incomplete_details"]["reason"]=="max_output_tokens",&r["usage"]["output_tokens"]);
            }
            _=>()
        }
        out
    }
    /// Call only on clean EOF. On upstream failure drop the projection instead.
    pub fn finish(&mut self)->Vec<Value>{let mut out=Vec::new(); if self.started && !self.terminal {self.end(&mut out,false,&Value::Null);} out}
}

#[derive(Default)]
pub struct TextResponse(String);
impl TextResponse {
    pub fn push(&mut self,e:&Value){if e["type"]=="content_block_delta" && e["delta"]["type"]=="text_delta" { if let Some(s)=e["delta"]["text"].as_str(){self.0.push_str(s);} }}
    pub fn finish(self,model:&str)->Value{non_stream_message(model,self.0)}
}
pub fn non_stream_message(model:&str,text:String)->Value{json!({"id":"msg_1","type":"message","role":"assistant","model":model,"content":[{"type":"text","text":text}],"stop_reason":"end_turn","usage":{"input_tokens":0,"output_tokens":0}})}
