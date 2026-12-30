// Run with node app/preview/check.mjs [model.wasm] [optional native frame directory].
import { readFileSync } from "node:fs";
import { resolve, dirname } from "node:path";
import { fileURLToPath } from "node:url";
import assert from "node:assert/strict";
const root=resolve(dirname(fileURLToPath(import.meta.url)), "../..");
const wasm=process.argv[2] || resolve(root, "model.wasm");
const frames=process.argv[3];
const mod=await WebAssembly.compile(readFileSync(wasm));
assert.deepEqual(WebAssembly.Module.imports(mod), []);
const e=(await WebAssembly.instantiate(mod)).exports;
const parse=raw=>{
  const address=e.input();
  const data=new TextEncoder().encode(raw);
  if(data.length<=4096) new Uint8Array(e.memory.buffer,address,data.length).set(data);
  return e.parse(data.length);
};
function rgba(index,ms) {
  const p=e.frame(index,ms,0xfafafd);
  assert(p);
  return Buffer.from(new Uint8Array(e.memory.buffer,p,216*216*4));
}
assert.notEqual(parse("x".repeat(4097)),0);
assert.notEqual(parse("traypods 1\nname Other\nscript start program"),0);
const models=["studio-4","arc-one","dot-air","twin-eight","pulse","vault-white"];
const cases=models.map(name=>readFileSync(resolve(dirname(fileURLToPath(import.meta.url)), "../examples/"+name+".traypods"),"utf8"));
let peak=0, different=0;
for(const [i,data] of cases.entries()){
  assert.equal(parse(data),0,models[i]);
  assert.notDeepEqual(rgba(0,300),rgba(0,4000));
  assert.notDeepEqual(rgba(0,1300),rgba(1,1300));
  for(const [j,t] of [540,1850,3412,5400].entries()){
    const image=rgba(j%2,t);
    if(frames && models[i]!=="vault-white"){
      const target=readFileSync(resolve(frames,"model-"+i+"-"+j+".rgba"));
      assert.equal(image.length,target.length);
      for(let n=0;n<image.length;n++){
        const delta=Math.abs(target[n]-image[n]);
        if(delta)different++;
        peak=Math.max(peak,delta);
      }
    }
  }
}
// Switching to the built-in reference must leave the user's text model intact.
const template=rgba(0,5400);
function vault(ms,paper=0xfafafd) {
  const p=e.vault_frame(ms,paper);
  assert(p);
  return Buffer.from(new Uint8Array(e.memory.buffer,p,216*216*4));
}
const original=vault(5400);
assert.notDeepEqual(original,template);
assert.notDeepEqual(original,vault(1500));
assert.notDeepEqual(original,vault(5400,0x202126));
assert.deepEqual(original,vault(6000));
assert.deepEqual(template,rgba(0,5400));
if(frames){
  console.log("Compared 20 native / browser images. Different bytes:",different,"Max channel delta:",peak);
  assert(peak<3 && different<2000);
}
console.log("Checked",cases.length,"built-in examples. No external WASM imports.");
