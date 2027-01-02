# HUAWEI FreeBuds SE 3

[Бежевая модель](https://vovanbloger.github.io/traypods/catalog/#huawei-freebuds-se-3) · [Чёрная модель](https://vovanbloger.github.io/traypods/catalog/#huawei-freebuds-se-3~1) · [Файл для обеих расцветок](../models/huawei-freebuds-se-3.traypods)

Форма и материалы воссозданы по [фотографиям HUAWEI](https://consumer.huawei.com/ru/headphones/freebuds-se-3/) и [размерам производителя](https://consumer.huawei.com/ru/headphones/freebuds-se-3/specs/). У закрытого футляра высота 50,4 мм, ширина 50,3 мм и глубина 23,4 мм. В сцене один вкладыш приподнят, чтобы показать сенсор на ножке. Цвета, форма и расположение мелких деталей приблизительные.

## Как повторить сборку

1. Откройте отдельную копию [исходников TrayPods на коммите 64bedff](https://github.com/VovanBloger/traypods/tree/64bedffc0f56233bc612b985a2fadc5a3a0f3fdb). Нужна папка `tools/detail` вместе с зависимостями из этого коммита.
2. Сохраните код ниже в корне копии как `se3.mjs` в UTF-8. Запустите `node se3.mjs` из той же папки. Скрипт запишет `huawei-freebuds-se-3.traypods` и выведет его размер и SHA-256. Сборка проверена в Node.js 24.19.0.
3. Сравните результат с записью `huawei-freebuds-se-3` в [индексе](../index.json). Если меняете модель, опубликуйте готовый файл и исправленный индекс вместе. [Правила публикации](../STANDARD.md#публикация).

В файл TPD2 попадают только параметры модели. Скрипт нужен для подготовки файла, сайт и приложение его не загружают.

```js
// HUAWEI FreeBuds SE 3. Run at the root of the TrayPods Pages checkout.
import { writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { studio, X, Y, Z, O, cos, sin, range } from './tools/detail/loft.mjs';
import { legend } from './tools/detail/lettering.mjs';
import { recess, sm } from './tools/detail/jewels.mjs';

const id = 'huawei-freebuds-se-3';
const header = Buffer.from([
  'traypods 1',
  'name HUAWEI FreeBuds SE 3',
  'match FreeBuds SE 3',
  'color EBE3D9 EAD9B7 F8F4EE 2A2825 Бежевый',
  'color 28282B 76777E 29282B 09090A Чёрный',
  'cylinder 1 0 -37 0 130 68 60', 'oval 1 0 -69 0 127 49 59',
  'cylinder 3 0 -3 0 124 5 56', 'oval 2 0 24 -40 129 63 32',
  'oval 1 0 24 -31 122 53 25', 'oval 4 0 -80 28 3 3 3',
  'oval 1 -30 -1 0 54 6 48', 'oval 1 30 -1 0 54 6 48',
  'oval 3 -30 6 0 49 43 45', 'oval 4 -9 6 3 8 15 12',
  'oval 2 -52 5 0 9 28 17', 'oval 3 32 79 8 45 43 46',
  'oval 4 22 80 -10 8 15 12', 'rod 3 38 78 22 20 17 22 8',
  'rod 2 40 78 28 22 17 28 7', 'oval 4 15 16 23 3 3 3', ''
].join('\n'));

const camera = [0.288, 0.198, 0.975, -0.70];
const s = studio(header, camera);
const choice = (a, b) => (_, i) => i === 0 ? a : b;
const skin = s.mat('leather', choice('F7F1EB', '2B2B2F')), cup = s.mat('gloss', 2), chrome = s.mat('mirror', 1);
const deck = s.mat('pearl', 2, 0.963), lip = s.mat('metal', 1);
const inset = s.mat('matte', choice('D8D0C5', '37363B'));
const dim = s.mat('matte', choice('B0A99F', '17171A'));
const etch = s.mat('print', choice('9E978F','93949B'));
const line = s.mat('metal', choice('CDC7BF', '454549'));
const dark = s.mat('matte', 3), grill = s.mat('mesh', '29292C');
const gold = s.mat('bright', 'D6AD67');
const touch = s.mat('metal', choice('DBCCAB', '47484C'));
const led = s.mat('print', '41F464');
const g = s.place([0,-3,1]);

// At 2.6 units/mm the closed case spans 50.3 x 50.4 x 23.4 mm.
// The flat base turns into a wider, gently convex shoulder above the LED.
const pan = g.at(O, Y);
pan.lathe(skin, [
  [-91.5,0.04,0.04,0.03],[-91.5,23,7,7],[-91.15,34,13,12],
  [-90.05,42.5,17.8,17.6],[-87.8,49.3,21.7,21.6],[-84.1,54.6,24.9,24.8],
  [-79.1,58.75,27.25,27.1],[-72.7,61.6,28.8,28.6],[-65,63.3,29.74,29.5],
  [-53,64.7,30.2,30],[-39,65.36,30.4,30.25],[-26,65.32,30.39,30.25],
  [-11,65,30.16,30],[-1.6,64.62,29.88,29.74],[-0.49,64.53,29.85,29.71],
  [-0.04,64.29,29.59,29.49],[0,63.9,29.2,29]
].map(row=>[...row,1,(row[0]+92)*1.17]), {m:72, tiles:343});
pan.lathe(deck, [
  [-0.15,64,29.29,29.1],[0.05,63.79,29.11,28.9],[0.08,62.1,27.6,27.4],
  [0.26,61.65,27.15,27],[1.2,61.28,26.85,26.6],[1.72,60.58,26.25,26.2],
  [1.87,59.7,25.84,25.78], ...range(6, t=>[1.88,59-58.98*t,25.4-25.38*t,25.39-25.38*t])
], {m:64});
pan.lathe(dim, [[0.05,62.26,27.8,27.61],[0.21,62.12,27.6,27.48],[0.24,61.48,27.01,26.89]],{m:64,ao:false});
const plate = pan.place([0,0,1.89]);
for (const sign of [-1,1]) {
  recess(plate,inset,sign*30,0,26.45,23.5,22.5,0.57,0);
  recess(plate,dim,sign*47,0,11.35,12.4,9.67,0.23,0.37);
}
g.disk(inset,[0,-1.45,29.85],29.4,1.46,0.25,0.18,1.45,{m:32,ao:false});
legend(g,etch,'HUAWEI',[0,-30,30.46],39.3,5.92,0.737, (x,y)=> -0.004*y);
const lamp = g.at([0,-77.5,27.83], [0,-0.233,1]);
lamp.disk(dim,O,1.34,1.34,0.28,0.17,null,sm);
lamp.disk(led,[0,0,0.25],1.15,1.15,0.21,0.17,null,sm);
const foot = g.at([0,-91.52,0],[0,-1,0]);
foot.disk(dim,[-13.9,0,0],11.1,4.22,0.29,0.24,4.18,{m:28});
foot.disk(dark,[-13.9,0,0.27],10.25,3.67,0.17,0.16,3.61,{m:28});
foot.disk(line,[-13.9,0,0.46],7.2,0.81,0.16,0.13,0.79,sm);
foot.disk(dim,[13.9,0,0],10.35,4.14,0.26,0.22,4.1,{m:28});
foot.disk(inset,[13.9,0,0.23],10.09,3.9,0.31,0.27,3.85,{m:28});

// The chrome lid has one continuous hollow liner and a narrow rolled rim.
const angle = 1.23;
const lid = g.place([0,1.65,-26.6],X,[0,sin(angle),-cos(angle)]).place([0,27.7,0]);
lid.lathe(chrome, [
  [-39.5,0.03,0.03,0.02],[-39.1,20.5,8.8,8.74],[-37.5,34.8,14.5,14.4],
  [-34.5,44.7,19.5,19.41],[-30.5,51.8,23.2,23],[-25.3,57.1,26.1,26],
  [-19.1,60.83,28.1,28],[-12.3,63.17,29.27,29.2],[-5.05,64.23,29.75,29.6],
  [-1.1,64.52,29.94,29.83],[-0.31,64.26,29.66,29.47],[0,63.6,29.12,29],
  [0,61.29,26.91,26.8],[-0.33,60.9,26.52,26.5]
],{m:72});
lid.lathe(s.mat('matte', choice('F0E8DF', '3D3D40')), [
  [-0.26,61,26.64,26.61,0.81],[-1.3,60.7,26.2,26.1,0.73],[-4.4,60,25.7,25.6,0.72],
  [-8.1,58,24,23.9,0.77],[-12.3,54.3,21,20.9,0.83],[-15.8,48.3,16.2,16,0.89],
  [-18.4,39.1,11.8,11.7,0.94],[-19.5,26.2,7.5,7.4,0.97],
  [-19.83,17,5.21,5.18,0.98],[-19.97,9.3,2.87,2.86,0.98],[-20.0,0.04,0.04,0.02,0.98]
],{m:64,ao:false});
lid.disk(lip,[0,28.92,-0.12],29.23,0.88,0.27,0.19,0.86,sm);
g.puck(inset,[0,0,-26.65],X,3.95,3.95,26.6,0.51,{m:28});
g.puck(lip,[0,0,-26.73],X,4.1,4.11,19,0.47,{m:28});

// Bud axis points from the acoustic outlet towards the metallic outer face.
// Turn the lifted bud to show the touch sensor. The seated one shows its vent.
for (const sign of [-1,1]) {
  const up = sign > 0, turn = up ? -0.293 : 0.04, a = up ? 1.21 : 0.042;
  const p = up ? [32,82,7] : [-31,9,0];
  const b = g.place(p,[cos(turn),sin(turn),0],[-sin(turn),cos(turn),0])
    .place(O,[sin(a),0,-sign*cos(a)],Y);
  const shell = b.place(O,[1,0,0],[0,0.996,0.088]);
  shell.lathe(cup, [
    [-25.8,0.03],[-25.6,8.85,9.2],[-25.35,11.55,11.78],[-24.7,12.33,12.63],
    [-22.5,13.22,13.8],[-18.4,15.28,16.01],[-13.9,17.97,18.67],
    [-9.2,20.69,21.06],[-4.25,22.19,22.26],[0,22.55,22.62],
    [4.05,22.06,22.19],[8.25,20.66,20.77],[11.48,18.79,18.85],
    [14.29,16.01,16.41],[16.17,13.79,14.4],[17.97,10.33,11.9],
    [19.33,6.38,7.98],[20.4,0.03]
  ],{m:52});
  shell.torus(line,[0,0,-1],Z,22.52,22.56,0.138,{steps:60,m:8,ao:false});
  const nozzle = shell.at([0,0,-25.69],[0,0,-1]);
  nozzle.disk(inset,O,8.94,9.91,0.36,0.29,8.75,{m:36});
  nozzle.disk(dark,[0,0,0.33],6.5,8.9,0.28,0.22,6.33,{m:32});
  nozzle.disk(grill,[0,0,0.6],5.88,8.27,0.19,0.17,5.76,{m:28,tiles:14,v:6});
  const vent = range(16, t=>{
    const r = 2*t-1;
    const vy = 8.45*r, vz = -13.2-3.74*r*r-0.96*r;
    const radius = 17.97+(vz+13.9)*0.59;
    return [-sign*Math.sqrt(radius*radius-vy*vy*0.92),vy,vz];
  });
  shell.line(dark,vent,1.29);
  for (const pt of [vent[0],vent.at(-1)]) shell.ball(dark,pt,1.24,1.24,1.24,{m:12,steps:6,ao:false});
  const mic = shell.at([0,22.59,0.48],Y);
  mic.disk(dark,O,3.21,0.95,0.34,0.21,0.91,{m:24,ao:false});

  // Pill-section stalk, polished front with a recessed capacitive patch.
  const rod = b.place([0,-27.8,15.64]);
  rod.lathe(cup, [
    [-6.88,0.03,0.04,0.02],[-6.81,3.9,33.17,3.8],[-6.27,5.88,35.1,5.85],
    [-5.23,7.36,36.68,7.3],[-3.34,8.29,37.62,8.26],[-1.03,8.69,38,8.65],
    [1.51,8.81,38.11,8.78],[2.01,8.57,37.89,8.54],[2.04,0.03,0.04,0.02]
  ],{m:44});
  rod.disk(line,[0,0,2.07],8.57,37.8,0.36,0.22,8.53,{m:40,ao:false});
  rod.lathe(chrome, [
    [2.35,8.49,37.76,8.43],[2.7,8.51,37.78,8.45],[3.88,8.26,37.54,8.2],
    [5.23,7.5,36.78,7.45],[6.25,6.16,35.44,6.11],[6.84,4.52,33.8,4.48],
    [7.15,2,31.29,1.98],[7.21,0.04,29.1,0.03],[7.21,0.03,0.04,0.02]
  ],{m:48});
  rod.disk(touch,[0,23.4,7.04],3.36,9.64,0.31,0.2,3.32,{m:28,ao:false});
  rod.disk(line,[0,-35.1,-5.63],4.81,1.61,0.28,0.22,1.57,sm);
  rod.disk(dark,[0,-35.1,-5.91],3.84,1.02,0.19,0.16,0.99,sm);
  for (const x of [-3.81,3.81])
    rod.puck(gold,[x,-31.75,-6.62],[x*0.065,-0.07,-1],1.66,1.66,0.32,0.24,sm);
}
const {file, vertices, parts, paints} = s.finish();
const sha256 = createHash('sha256').update(file).digest('hex');
writeFileSync(id + '.traypods', file);
console.log({id, camera, vertices, parts, paints, bytes:file.length, sha256});
```
