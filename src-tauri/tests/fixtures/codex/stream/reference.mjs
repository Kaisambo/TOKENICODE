// node --experimental-strip-types reference.mjs <path to translate-stream.ts> > cases.json
import { pathToFileURL } from 'node:url';
const { projectCodexStream } = await import(pathToFileURL(process.argv[2]));
const event = (type, fields = {}) => ({type:`response.${type}`, ...fields});
const text = delta => event('output_text.delta', {delta});
const tool = (call_id, id) => event('output_item.added', {item:{type:'function_call',name:'Read',id,call_id}});
const end = event('completed', {response:{usage:{output_tokens:9}}});
const start = event('created');
const done = event('output_item.done');
const args = event('function_call_arguments.delta', {delta:'{"path":"x"}'});
const cases = {
  empty: [], text: [start,text('привет'),end], read:[start,tool('call_a','item_a'),args,done,end],
  mixed:[start,text('a'),tool('one','i'),args,tool(undefined,'two'),args,done,text('b'),end],
  incomplete:[start,tool('a','i'),args,event('incomplete',{response:{usage:{output_tokens:7},incomplete_details:{reason:'max_output_tokens'}}})],
  clean_eof:[text('tail')], fallback:[tool(undefined,undefined),args],
  message:[start,event('output_item.added',{item:{type:'message'}}),text('x'),done,end]
};
const fixtures=[];
for(const [name,input] of Object.entries(cases)) {
  const expected=[];
  for await(const e of projectCodexStream(input,'m')) {
    if(e.message) e.message.id='msg_UUID';
    if(e.content_block?.id?.match(/^call_[0-9a-f-]{36}$/)) e.content_block.id='call_UUID';
    expected.push(e);
  }
  fixtures.push({name,input,expected});
}
console.log(JSON.stringify(fixtures,null,2));
