// Optional asset maintenance only. The checked-in ICO is enough to build TrayPods.
// Run rustc --edition=2021 checks/logo.rs -o target/logo.exe and then
// node checks/logo.mjs target/logo.exe from app/ to repack the four native sizes.
import {execFileSync} from "node:child_process";
import {writeFileSync} from "node:fs";
import {deflateSync,crc32} from "node:zlib";
import {resolve} from "node:path";

const le = (value,n=4) => { const b=Buffer.alloc(n); b.writeUIntLE(value,0,n); return b; };
const be = value => { const b=Buffer.alloc(4); b.writeUInt32BE(value); return b; };
function chunk(name, payload) {
  const data=Buffer.concat([Buffer.from(name),payload]);
  return Buffer.concat([be(payload.length),data,be(crc32(data))]);
}
function png(dib, n) {
  // Straight BGRA, bottom-up, to straight RGBA, top-down. No pixel resampling.
  const rows = [];
  for (let y=n-1;y>=0;--y) {
    const row=Buffer.alloc(4*n+1);
    row[0]=1;
    for (let i=0;i<n*4;i++) {
      const src=40+y*4*n+i+([2,0,-2,0][i%4]);
      row[i+1]=dib[src]-(i>=4 ? dib[src-4] : 0);
    }
    rows.push(row);
  }
  const ihdr=Buffer.concat([be(n),be(n),Buffer.from([8,6,0,0,0])]);
  return Buffer.concat([Buffer.from("89504e470d0a1a0a","hex"),chunk("IHDR",ihdr),
    chunk("IDAT",deflateSync(Buffer.concat(rows),{level:9})),chunk("IEND",Buffer.alloc(0))]);
}
const sizes=[16,24,32,48], raw=execFileSync(resolve(process.argv[2]));
const directory=[Buffer.from([0,0,1,0]),le(sizes.length,2)], frames=[];
let pos=0, dest=6+16*sizes.length;
for(const n of sizes) {
  const count=40+n*n*4+Math.ceil(n/32)*4*n;
  const dib=raw.subarray(pos,pos+count);
  if(dib.length!==count || dib.readUInt32LE(4)!==n)throw Error("Unexpected source image");
  const frame=n<=16 ? dib : png(dib,n);
  frames.push(frame);
  directory.push(Buffer.from([n,n,0,0,1,0,32,0]),le(frame.length),le(dest));
  dest+=frame.length;
  pos+=count;
}
if(pos!==raw.length)throw Error("Unexpected trailing bytes");
writeFileSync(new URL("../assets/icons/TrayPods.ico",import.meta.url),Buffer.concat([...directory,...frames]));
