use serde_json::{json, Value};
use tokenicode_lib::codex::{sse::{Decoder, frame}, translate_stream::{Projection, TextResponse}};

#[test]
fn matches_node_fixtures() {
 let cases:Vec<Value>=serde_json::from_str(include_str!("fixtures/codex/stream/cases.json")).unwrap();
 for c in cases {
  let mut p=Projection::new("m"); let mut events=vec![]; let mut text=TextResponse::default();
  for input in c["input"].as_array().unwrap(){ events.extend(p.push(input.clone())); }
  events.extend(p.finish());
  for e in &mut events {
   text.push(e);
   for (path,prefix) in [("/message/id","msg_"),("/content_block/id","call_")] {
    if let Some(id)=e.pointer_mut(path) { let s=id.as_str().unwrap(); if let Some(rest)=s.strip_prefix(prefix){ if uuid::Uuid::parse_str(rest).is_ok(){*id=json!(format!("{prefix}UUID"));} } }
   }
  }
  assert_eq!(json!(events),c["expected"],"{}",c["name"]);
  let expected=match c["name"].as_str().unwrap(){"text"=>"привет","mixed"=>"ab","clean_eof"=>"tail","message"=>"x",_=>""};
  assert_eq!(text.finish("m"),json!({"id":"msg_1","type":"message","model":"m","role":"assistant","content":[{"type":"text","text":expected}],"stop_reason":"end_turn","usage":{"input_tokens":0,"output_tokens":0}}));
 }
}
#[test]
fn decodes_at_every_byte_boundary(){
 let wire="event: wrong\ndata: {\"type\":\"response.output_text.delta\",\ndata: \"delta\":\"я🌍\"}\n\n:ping\n\nevent: next\ndata: {}\n\ndata: {".as_bytes();
 for cut in 0..=wire.len(){let mut d=Decoder::default(); let mut out=vec![]; for bytes in [&wire[..cut],&wire[cut..]]{ for e in d.push(bytes){out.push(e.unwrap());} } assert_eq!(out,vec![json!({"type":"response.output_text.delta","delta":"я🌍"}),json!({"type":"next"})]);}
}
#[test]
fn valid_prefix_survives_bad_frame_without_successful_end(){let mut d=Decoder::default(); let mut p=Projection::new("m");let mut frames=d.push(b"event: response.output_text.delta\ndata: {\"delta\":\"x\"}\n\ndata: !\n\n").into_iter(); let output=p.push(frames.next().unwrap().unwrap()); assert_eq!(output.last().unwrap()["delta"]["text"],"x"); assert!(frames.next().unwrap().is_err()); assert!(!output.iter().any(|e|e["type"]=="message_stop")); assert_eq!(frame(&json!({"type":"message_stop"})),"event: message_stop\ndata: {\"type\":\"message_stop\"}\n\n");}
