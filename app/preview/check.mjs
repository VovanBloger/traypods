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

// Reject out-of-bounds parameters before allocating or painting anything.
const bg=0x234789;
for(const [arg,bad] of [
  [0,[-1,5]], [1,[-1,6001]], [2,[-1,0x1000000]],
  [3,[-1,0,95,433,0x7fffffff]], [4,[-6285,6285,-0x80000000]]
]){
  for(const value of bad){
    const args=[0,1500,bg,216,0];
    args[arg]=value;
    assert.equal(e.device_frame(...args),0,"Invalid gallery arguments "+args);
  }
}
function device(id,ms,edge,yaw=0,paper=bg){
  return checkedFrame(e.device_frame(id,ms,paper,edge,yaw),edge,paper,id);
}
function checkedFrame(p,edge,paper,id,coverage=0.05){
  assert(p && !(p%4));
  const pixels=Buffer.from(new Uint8Array(e.memory.buffer,p,edge*edge*4));
  let ink=0;
  for(let k=0;k<pixels.length;k+=4){
    assert.equal(pixels[k+3],255);
    if(pixels.readUIntBE(k,3)===paper) continue;
    const x=k/4%edge, y=Math.floor(k/4/edge);
    assert(x>0 && x<edge-1 && y>0 && y<edge-1,"Clipped gallery device "+id);
    ink++;
  }
  assert(ink>edge*edge*coverage,"Empty or undersized device "+id);
  return pixels;
}
const devices=["max","pro","vault","mini","tower"];
const views=devices.map((name,id)=>{
  const frame=device(id,1500,216);
  assert.notDeepEqual(frame,device(id,3400,216),name+" motion");
  assert.notDeepEqual(frame,device(id,1500,216,1000),name+" drag");
  assert.notDeepEqual(frame,device(id,1500,216,-1000),name+" reverse drag");
  device(id,0,96,-6284,0);
  device(id,6000,432,6284,0xffffff);
  // The offset adds to the animated heading. A full turn is rounded to
  // milliradians, so a few pixels along the edges may shift slightly.
  const end=device(id,5400,157);
  for(const yaw of [-6283,6283]){
    const wrapped=device(id,5400,157,yaw);
    let delta=0;
    for(let k=0;k<end.length;k++) delta+=Math.abs(end[k]-wrapped[k]);
    assert(delta/end.length<1,name+" full turn");
  }
  return frame;
});
const capacity=e.memory.buffer.byteLength;
for(const [id,frame] of views.entries()){
  for(const other of views.slice(0,id)) assert.notDeepEqual(frame,other);
  assert.deepEqual(device(id,1500,216),frame);
}
assert.equal(e.memory.buffer.byteLength,capacity);
assert.deepEqual(original,vault(5400));
assert.deepEqual(template,rgba(0,5400));
console.log("Checked",devices.length,"gallery devices, rotations, bounds and buffer reuse.");

// The catalogue's 15 families share the gallery renderer. Switching between
// them must not invalidate the previously parsed .traypods model.
const colors=[8,1,1,1,1,1,1,1,1,1,4,4,1,2,1];
for(const [arg,bad] of [
  [0,[-1,colors.length]], [1,[-1,8]], [2,[-1,0x1000000]], [3,[95,501,-1]],
  [4,[-6285,6285]], [5,[-1101,1101]], [6,[-2,6001]]
]){
  for(const value of bad){
    const args=[0,0,bg,172,0,0,-1];
    args[arg]=value;
    assert.equal(e.base_frame(...args),0,"Invalid catalogue arguments "+args);
  }
}
function base(id,color=0,yaw=0,tilt=0,ms=-1,edge=172){
  // The thin Beats wire covers just over 4% of the opening frame.
  const coverage=id===5 ? 0.035 : 0.05;
  return checkedFrame(e.base_frame(id,color,bg,edge,yaw,tilt,ms),edge,bg,"base "+id,coverage);
}
const catalogue=[];
for(const [id,count] of colors.entries()){
  assert.equal(e.base_frame(id,count,bg,172,0,0,-1),0,"Invalid color "+id);
  const first=base(id);
  const end=id===0 ? 6000 : 5400;
  // Playback normally hands over to the static view between animation frames.
  // Allow a small pixel delta for the static view's extra antialiasing.
  const last=base(id,0,0,0,end-16);
  let delta=0;
  for(let i=0;i<first.length;i++) delta+=Math.abs(last[i]-first[i]);
  assert(delta/first.length<2.75,"Catalogue camera jump "+id);
  for(let i=0;i<count;i++){
    const view=i ? base(id,i) : first;
    assert.deepEqual(base(id,i,0,0,end),view,"Final pose "+id+" color "+i);
    for(const other of catalogue) assert.notDeepEqual(view,other,"Duplicate base "+id+" color "+i);
    catalogue.push(view);
  }
  assert.notDeepEqual(first,base(id,0,800),id+" yaw");
  assert.notDeepEqual(first,base(id,0,0,-450),id+" tilt");
  assert.notDeepEqual(base(id,0,0,0,0),base(id,0,0,0,2300),id+" animation");
  base(id,0,-6284,-1100,-1,96);
  base(id,0,6284,1100,-1,96);
}
base(1,0,0,0,-1,500);
base(0,0,0,0,6000);
for(const [legacy,id] of [0,1,12,10,11].entries()){
  assert.deepEqual(base(id,0,0,0,1500,216),views[legacy],"Animated base "+id);
}
assert.deepEqual(template,rgba(0,5400));
console.log("Checked",colors.length,"catalogue families and",catalogue.length,"finishes.");
if(frames){
  console.log("Compared 20 native / browser images. Different bytes:",different,"Max channel delta:",peak);
  assert(peak<3 && different<2000);
}
console.log("Checked",cases.length,"built-in examples. No external WASM imports.");
