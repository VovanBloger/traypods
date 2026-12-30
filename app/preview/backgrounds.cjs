// Run with Node.js and sharp 0.35.5 when the wallpaper or card geometry changes.
const sharp = require("sharp");
const { resolve } = require("node:path");
const file = name => resolve(__dirname, "../..", name);

// Match a 300 x 312 card with a 42 px corner radius and the original three shadows.
// Leave a 120 px margin on each side. The CSS background scales by 540 / 300.
const layers = [
  { y: 2,  spread: 0,  blur: 2,  color: "#1e1034", opacity: .10 },
  { y: 20, spread: 10, blur: 30, color: "#230b76", opacity: .35 },
  { y: 55, spread: 35, blur: 55, color: "#321093", opacity: .32 }
];
const shadow = `<svg width="540" height="560" xmlns="http://www.w3.org/2000/svg">
  ${layers.map(({ y, spread: s, blur, color, opacity }, i) => `
    <filter id="b${i}" x="-90%" y="-90%" width="280%" height="280%">
      <feGaussianBlur stdDeviation="${blur}"/>
    </filter>
    <rect x="${120+s}" y="${124+y+s}" width="${300-2*s}" height="${312-2*s}"
          rx="${42-s}" fill="${color}" opacity="${opacity}" filter="url(#b${i})"/>
  `).join("")}
</svg>`;

async function build() {
  await sharp(file("flow.svg")).removeAlpha().resize(960)
    .avif({ quality: 66, effort: 6, chromaSubsampling: "4:4:4" })
    .toFile(file("flow.avif"));
  await sharp(Buffer.from(shadow)).resize(162)
    .webp({ quality: 72, alphaQuality: 100, effort: 6 })
    .toFile(file("shadow.webp"));
}

build().catch(error => { console.error(error); process.exitCode = 1; });
