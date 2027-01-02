// Run this trusted copy from main. For --pr, read blobs by object id.
// No checkout, scripts, build steps or other code from a candidate branch.
import {execFileSync} from "node:child_process";
import {readFileSync, writeFileSync, readdirSync, lstatSync} from "node:fs";
import {resolve, dirname, basename} from "node:path";
import {fileURLToPath} from "node:url";
import assert from "node:assert/strict";

const root=resolve(dirname(fileURLToPath(import.meta.url)),"..");
const dir=resolve(process.env.TRAYPODS_SITE_DIR || root,"models");
const manifest=resolve(dir,"index.json");
const validName=/^[a-z0-9]+(?:-[a-z0-9]+)*\.traypods$/;
const [mode, ...args]=process.argv.slice(2);
const decoder=new TextDecoder("utf-8",{fatal:true});
const wasm=await WebAssembly.compile(readFileSync(resolve(root,"model.wasm")));
assert.deepEqual(WebAssembly.Module.imports(wasm),[]);
const core=(await WebAssembly.instantiate(wasm)).exports;
function git(...argv){
  return execFileSync("git",argv,{cwd:root,maxBuffer:8*1024*1024});
}

function localFile(path) {
  const s=lstatSync(path);
  assert(s.isFile() && !s.isSymbolicLink() && s.size<=4096,"Expected an ordinary file of up to 4096 bytes");
  return readFileSync(path);
}
function fromCommit(base,tip) {
  for (const sha of [base,tip]) assert(/^[a-f0-9]{40}$/.test(sha),"Use full 40-character SHA values");
  assert.equal(git("rev-parse","HEAD").toString().trim(),base,"Run on the trusted base commit");
  git("merge-base","--is-ancestor",base,tip);
  const paths=git("diff","--no-ext-diff","--no-textconv","--no-renames","--name-only","-z",base,tip,"--").toString().split("\0").filter(Boolean);
  assert.equal(paths.length,1,"Exactly one file may change");
  const [file]=paths;
  const name=basename(file);
  assert(validName.test(name) && file==="models/"+name,"Only models/<slug>.traypods may change");
  const record=git("ls-tree","-z",tip,"--",file).toString();
  const m=record.match(/^100644 blob ([0-9a-f]{40})\t/);
  assert(m,"Model must be a regular, non-executable git blob");
  assert(Number(git("cat-file","-s",m[1]))<=4096,"File too large");
  return [name,git("cat-file","blob",m[1])];
}

const names=new Map();
const index=[];
function inspect(file,bytes) {
  assert(validName.test(file) && file.length<=88,"Use lowercase Latin letters, numbers and hyphens for the name");
  assert(bytes.length<=4096,"File too large");
  const s=decoder.decode(bytes).replace(/\r\n/g,"\n");
  const lines=s.split("\n").map(line=>line.trim()).filter(Boolean);
  assert(!lines.some(line=>line.startsWith("local ")),"Remove personal local binding");
  assert(!/\b(?:[a-f\d]{2}-){5}[a-f\d]{2}\b|\b[a-f\d]{12}\b|\b\d{1,3}(?:\.\d{1,3}){3}\b|\b[a-f\d]{8}-(?:[a-f\d]{4}-){3}[a-f\d]{12}\b/i.test(s),"Remove possible personal device identifiers");
  const input=core.input();
  new Uint8Array(core.memory.buffer,input,bytes.length).set(bytes);
  const result=core.parse(bytes.length);
  assert.equal(result,0,file+" line "+(result>>>8)+", issue "+(result&255));
  const aliases=lines.filter(line=>/^(?:name|match) /.test(line));
  for (const key of aliases) {
    const id=key.slice(key.indexOf(" ")+1).trim().toLowerCase();
    assert(!names.has(id),"Conflicting device name in "+file+" and "+names.get(id));
    names.set(id,file);
  }
  const title=lines.find(line=>line.startsWith("name ")).slice(5).trim();
  const colors=lines.filter(line=>line.startsWith("color ")).length;
  for(let i=0;i<colors;i++){
    const poses=[];
    for(const t of [400,1600,3140,5400]){
      const bg=i%2?0x202126:0xfbfbfd;
      const address=core.frame(i,t,bg);
      assert(address,"Missing preview pixels");
      const frame=new Uint32Array(core.memory.buffer,address,216*216);
      let count=0;
      for(let p=0;p<frame.length;p++) if(frame[p]!==frame[0]){
        count++;
        assert(p>=216 && p<frame.length-216 && p%216>0 && p%216<215,"Model touches preview edge");
      }
      assert(count>216*216/100,"Model too small or not visible");
      poses.push(frame.slice());
    }
    assert(poses.some(frame=>frame.some((v,k)=>v!==poses[0][k])),"Model does not move");
  }
  console.log(file,bytes.length,"bytes,",colors,"finishes");
  index.push({file,name:title,colors});
}
const list=new Map();
for(const file of readdirSync(dir)){
  if(file==="README.md" || file==="index.json")continue;
  assert(validName.test(file),"Unexpected file in models/");
  list.set(file,localFile(resolve(dir,file)));
}
if(mode==="--pr" && args.length===2){
  const [file,bytes]=fromCommit(...args);
  list.set(file,bytes);
} else if(mode==="--file" && args.length===1){
  list.set(basename(args[0]),localFile(resolve(args[0])));
} else {
  assert((!mode||mode==="--index") && !args.length,"Usage: node tools/check-models.mjs [--index | --file PATH | --pr BASE_SHA TIP_SHA]");
}
for(const file of [...list.keys()].sort()) inspect(file,list.get(file));
const json=JSON.stringify(index,null,2)+"\n";
if(mode==="--index")writeFileSync(manifest,json);
if(!mode)assert.equal(readFileSync(manifest,"utf8").replace(/\r\n/g,"\n"),json,"Regenerate models/index.json");
console.log(index.length,"models checked. Review likeness, attribution and submitted names by hand.");
