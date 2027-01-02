'use strict';

const $ = (id) => document.getElementById(id);
const mobile = matchMedia('(max-width:820px)');
const reduced = matchMedia('(prefers-reduced-motion:reduce)');
const categories = {
  headphones: 'Наушники',
  gaming: 'Игровые гарнитуры',
  earbuds: 'Вкладыши и внутриканальные',
  smart: 'Умные колонки',
  portable: 'Портативная акустика',
  desktop: 'Акустика для ПК',
  microphone: 'Микрофоны',
};
const filters = [
  ['Все', Object.keys(categories)],
  ['Наушники', ['headphones', 'gaming', 'earbuds']],
  ['Колонки', ['smart', 'portable', 'desktop']],
  ['Микрофоны', ['microphone']],
];
const site = 'https://vovanbloger.github.io/traypods/catalog/';
const label = (n, one, few, many) =>
  n +
  ' ' +
  ([11, 12, 13, 14].includes(n % 100) ? many : n % 10 === 1 ? one : [2, 3, 4].includes(n % 10) ? few : many);
const normalize = (s) =>
  s
    .toLowerCase()
    .replaceAll('ё', 'е')
    .replace(/(?:эйр|аир|эир|айр)\s*подс/g, 'airpods')
    .replace(/эпп?л/g, 'apple')
    .replace(/airpods\s*про/g, 'airpodspro')
    .replace(/airpods\s*макс/g, 'airpodsmax')
    .replace(/4\s+[сc]\s+anc/g, '4anc')
    .replace(/[‑–]/g, '-')
    .replace(/[\s\-_.()+]/g, '');
const clamp = (v, low, high) => Math.max(low, Math.min(v, high));
const angle = (v) => (((v % 6283) + 9424) % 6283) - 3141;
const themeQuery = matchMedia('(prefers-color-scheme:dark)');
let dark = themeQuery.matches;

function applyTheme() {
  document.documentElement.dataset.theme = dark ? 'dark' : 'light';
  document.querySelector('meta[name="theme-color"]').content = dark ? '#131419' : '#f6f6fa';
  $('theme').title = dark ? 'Включить светлую тему' : 'Включить тёмную тему';
  $('theme').setAttribute('aria-label', $('theme').title);
}
applyTheme();

function fatal(err) {
  console.error(err);
  $('amount').textContent = 'Не удалось открыть каталог';
  $('status').hidden = false;
  $('status').textContent = 'Обновите страницу или откройте её в современном браузере с WebAssembly.';
}
async function asset(id, path) {
  const inline = $(id);
  if (inline) return Uint8Array.from(atob(inline.textContent), (c) => c.charCodeAt(0));
  const response = await fetch(path, { credentials: 'omit' });
  if (!response.ok) throw Error(path + ' ' + response.status);
  return new Uint8Array(await response.arrayBuffer());
}
// Each entry is one native mesh, even when several Bluetooth product IDs
// use it. IDs and finish order match base_frame in app/desktop/src/studio.rs.
function baseModels() {
  const white = ['Белый', 'f1f2f5'];
  const black = ['Чёрный', '282830'];
  const navy = ['Тёмно-синий', '343f69'];
  const graphite = ['Графитовый', '42434a'];
  const burgundy = ['Бордовый', '773149'];
  const max = [
    ['Серый космос', '54545c'], ['Серебристый', 'd7d9da'], ['Голубой', '9ebacf'],
    ['Розовый', 'efa39b'], ['Зелёный', 'b6c9b6'], ['Тёмная ночь', '30394a'],
    ['Синий', '8499b3'], ['Фиолетовый', 'b4a8c6'],
  ];
  const station = 'Нажмите правой кнопкой на колонку в трее, чтобы выбрать цвет.';
  function family(base, id, category, names, colors, tip, section = 'start') {
    return { base, id, category, names, colors, tip, section, paint: 0, camera: [0, 0, 0] };
  }
  return [
    family(0, 'apple-airpods-max', 'headphones', ['Apple AirPods Max', 'AirPods Max USB-C', 'AirPods Max 2'],
      max, 'Одна модель для AirPods Max, Max USB-C и Max 2. Цвет зависит от версии и данных наушников.', 'airpods'),
    family(1, 'apple-airpods-pro', 'earbuds', ['Apple AirPods Pro', 'AirPods Pro 2', 'AirPods Pro 2 USB-C', 'AirPods Pro 3'],
      [white], 'Общая анимация для AirPods Pro, Pro 2, Pro 2 USB-C и Pro 3. Для смены режима нужен совместимый канал управления.', 'airpods'),
    family(2, 'apple-airpods', 'earbuds', ['Apple AirPods 1 и 2', 'AirPods', 'AirPods 2'],
      [white], 'Классические AirPods первого и второго поколений с длинной ножкой. TrayPods выбирает модель при подключении.'),
    family(3, 'apple-airpods-3', 'earbuds', ['Apple AirPods 3, 4 и 5', 'AirPods 4', 'AirPods 4 ANC', 'AirPods 5', 'AirPods 5 WCC'],
      [white], 'Общая анимация для AirPods 3, 4, 4 ANC, 5 и 5 WCC. Из этой группы переключение режимов есть только у AirPods 4 с ANC.', 'airpods'),
    family(4, 'beats-solo-3', 'headphones', ['Beats Solo и Studio', 'Beats Solo 3', 'Beats Studio 3', 'Beats Solo Pro'],
      [white], 'Общая модель для Beats Solo 3, Studio 3 и Solo Pro. TrayPods также использует эту форму для других накладных наушников.'),
    family(5, 'beats-flex', 'earbuds', ['Beats Flex и BeatsX', 'BeatsX'],
      [black], 'Beats Flex и BeatsX используют одну анимацию с шейным кабелем.'),
    family(6, 'powerbeats-pro', 'earbuds', ['Powerbeats Pro', 'Powerbeats Pro 2'],
      [black], 'Общая модель для Powerbeats Pro и Powerbeats Pro 2 с заушным креплением.'),
    family(7, 'powerbeats-3', 'earbuds', ['Powerbeats 3'],
      [black], 'TrayPods распознаёт Powerbeats 3 и показывает наушники с заушным креплением и кабелем.'),
    family(8, 'beats-studio-buds', 'earbuds', ['Beats Studio Buds', 'Beats Studio Buds +', 'Beats Studio Buds Plus'],
      [black], 'Общая анимация для Beats Studio Buds и Studio Buds +.'),
    family(9, 'beats-fit-pro', 'earbuds', ['Beats Fit Pro и Powerbeats Fit', 'Powerbeats Fit'],
      [black], 'Beats Fit Pro и Powerbeats Fit используют общую модель с гибкими фиксаторами.'),
    family(10, 'yandex-station-mini-2', 'smart', ['Яндекс Станция Мини 2', 'Станция Мини new', 'Yandex Station Mini 2'],
      [white, navy, graphite, burgundy], station),
    family(11, 'yandex-station-max', 'smart', ['Яндекс Станция Макс', 'Yandex Station Max'],
      [navy, white, graphite, burgundy], station),
    family(12, 'ardor-vault-white', 'gaming', ['ARDOR GAMING Vault White', 'Ardor Vault White'],
      [white], 'Гарнитура с выносным микрофоном. В мастерской можно сравнить оригинал с шаблоном и сделать свои наушники.', 'models'),
    family(13, 'fifine', 'microphone', ['FIFINE Microphone', 'FIFINE USB Microphone'],
      [black, white], 'Карточка для выхода на наушники у USB-микрофона. Выбрать цвет можно правым кликом по выходу в трее.'),
    family(14, 'monitor', 'desktop', ['Студийный монитор', 'Акустическая колонка'],
      [black], 'Универсальная колонка для аудиовыходов без собственной модели в TrayPods.'),
  ];
}

// This editable text model is also available in the home page workshop.
async function workshopModel() {
  const id = 'defender-aurora-s30';
  const data = await asset('example', '../models/' + id + '.traypods');
  if (data.length > 65536 || !new TextDecoder().decode(data).startsWith('traypods 1')) throw Error(id);
  return {
    id, data, category: 'desktop', names: ['Defender Aurora S30'], bind: 'manual',
    colors: [['Чёрный', '292a2f']], paint: 0, camera: [-320, 105, 840],
    source: 'https://github.com/VovanBloger/traypods/blob/main/models/' + id + '.traypods',
  };
}

async function dataSource() {
  const bin = await asset('package', './models.dat?v=017');
  if (bin.length > 5_000_000) throw Error('Invalid catalogue length');
  // A host may already have decompressed the response.
  let payload = bin;
  if (bin[0] === 31 && bin[1] === 139) {
    const stream = new Blob([bin]).stream().pipeThrough(new DecompressionStream('gzip'));
    const reader = stream.getReader();
    const chunks = [];
    let total = 0;
    while (true) {
      const { value, done } = await reader.read();
      if (done) break;
      if ((total += value.length) > 8_000_000) {
        await reader.cancel();
        throw Error('Catalogue limit');
      }
      chunks.push(value);
    }
    payload = new Uint8Array(await new Blob(chunks).arrayBuffer());
  }
  const boundary = payload.indexOf(10);
  if (boundary < 1 || boundary > 300000) throw Error('Catalogue header');
  const rows = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(payload.subarray(0, boundary)));
  if (!Array.isArray(rows) || !rows.length || rows.length > 256) throw Error('Catalogue count');
  let start = boundary + 1;
  for (const item of rows) {
    if (
      !/^[a-z0-9]+(-[a-z0-9]+)*$/.test(item.id) ||
      !Object.hasOwn(categories, item.category) ||
      !Number.isInteger(item.bytes) ||
      item.bytes < 18 ||
      item.bytes > 65536 ||
      !item.colors.length ||
      item.colors.length > 12 ||
      new URL(item.source).protocol !== 'https:'
    )
      throw Error('Catalogue entry');
    item.data = payload.subarray(start, start + item.bytes);
    const end = 6 + item.data[4] + item.data[5] * 256;
    if (end < 7 || end > 4102 || end >= item.bytes) throw Error('Invalid metadata');
    item.headerEnd = end;
    start += item.bytes;
  }
  if (start !== payload.length) throw Error('Incomplete catalogue');
  return rows;
}

async function start() {
  const [items, example, module] = await Promise.all([
    dataSource(),
    workshopModel().catch((err) => { console.warn(err); return null; }),
    asset('engine', '../model.wasm?v=028').then((raw) => WebAssembly.compile(raw)),
  ]);
  items.push(...baseModels());
  if (example) items.push(example);
  for (const item of items) {
    const names = item.names.map((name) =>
      item.id.startsWith('apple-') && !name.startsWith('Apple ') ? 'Apple ' + name : name
    );
    item.query = [...names, item.id, categories[item.category]].map(normalize).join(' ');
  }
  const inline = $('runner');
  const workerUrl = inline
    ? URL.createObjectURL(new Blob([atob(inline.textContent)], { type: 'text/javascript' }))
    : './worker.js?v=028';
  const worker = new Worker(workerUrl);
  worker.onerror = fatal;
  worker.postMessage({ module });
  // This second instance is created only for validating an optional local alias.
  let validator;
  const byID = new Map(items.map((r) => [r.id, r]));
  const tiles = new Map(),
    pending = new Set();
  let current = null,
    filter = 0,
    drag = null,
    pose = [0, 0];
  let revision = 0,
    frame = null,
    drawing = null,
    heroJob = null,
    requestNumber = 0;
  let motionEdge = 216,
    slow = 0,
    fast = 0;
  let workerKey = null,
    pixels = null,
    thumbTurn = false,
    url = null,
    restore = null,
    copyTimer;
  const previewing = () => !$('detail').hidden && (!mobile.matches || $('detail').classList.contains('open'));
  const swatch = (item, i) => {
    const [label, main, trim, , accent] = item.colors[i];
    const other =
      item.id === 'mackie-cr3-x' || (item.id === 'logitech-g435' && i !== 0) || item.id === 'nothing-headphone-a'
        ? trim
        : item.id === 'logitech-g435' || item.id.startsWith('hyperx-cloud') || /^Чёрн(о-|ый с)/.test(label)
          ? accent
          : null;
    return other && other !== main ? 'linear-gradient(138deg,#' + main + ' 55%,#' + other + ' 56%)' : '#' + main;
  };
  const paintTag = (r) => String(dark) + '-' + r.paint;
  const bg = () => (dark ? 0x202126 : 0xffffff);
  const heroEdge = () => clamp(Math.round($('hero').clientWidth * devicePixelRatio), 288, 500);

  // Coalesce drag events. At most one frame is in flight and one is waiting.
  // The visible tiles share the worker, and offscreen tiles do no work.
  function pump() {
    if (drawing || document.hidden) return;
    let job = null;
    if (!drag && (!heroJob || thumbTurn)) {
      for (const tile of pending) {
        pending.delete(tile);
        const row = byID.get(tile.dataset.id);
        if (tile.hidden || tile.dataset.paint === paintTag(row)) continue;
        job = { row, tile, tag: paintTag(row), edge: 172, yaw: row.camera[0], tilt: row.camera[1] };
        thumbTurn = false;
        break;
      }
    }
    if (!job && heroJob) {
      job = heroJob;
      heroJob = null;
      thumbTurn = true;
    }
    if (!job) return;
    drawing = job;
    const { row, edge, yaw, tilt, ms } = job;
    // Geometry stays in the worker while the camera or finish changes.
    // A subarray points at the whole catalogue. Transfer only the bytes
    // of the selected model, then reuse the pixel buffer on the way back.
    const data = workerKey === row.id ? undefined : row.data?.slice();
    const transfer = data ? [data.buffer] : [];
    if (pixels) transfer.push(pixels.buffer);
    worker.postMessage({ key: row.id, base: row.base, data, paint: row.paint, background: bg(), edge, yaw, tilt, ms, pixels }, transfer);
    pixels = null;
    workerKey = row.id;
  }
  worker.onmessage = ({ data }) => {
    const job = drawing;
    drawing = null;
    if (data.error) {
      fatal(new Error(data.error));
      return;
    }
    pixels = data.pixels;
    const { row, tile, tag, edge } = job;
    if (tile ? tag === paintTag(row) && !tile.hidden : job.revision === revision && previewing()) {
      const canvas = tile ? tile.querySelector('canvas') : $('hero');
      // Keep the native 216px intro and the final full-resolution image.
      // During a turn, back off only on sustained slow frames, as on the
      // home page. Worker time excludes a busy or backgrounded UI thread.
      if (!tile && job.moving && job.ms == null) {
        slow = data.cost > 15 ? slow + 1 : Math.max(0, slow - 1);
        fast = data.cost < 8 ? fast + 1 : 0;
        if (slow >= 4 && motionEdge > 152) {
          motionEdge = Math.max(152, motionEdge - 32);
          slow = 0;
        } else if (fast >= 48 && motionEdge < 216) {
          motionEdge += 32;
          fast = 0;
        }
      }
      if (canvas.width !== edge) canvas.width = canvas.height = edge;
      canvas.getContext('2d', { alpha: false }).putImageData(new ImageData(pixels, edge, edge), 0, 0);
      if (canvas.dataset.id !== row.id) canvas.dataset.id = row.id;
      if (canvas.style.opacity !== '1') canvas.style.opacity = '1';
      if (tile) tile.dataset.paint = tag;
      else {
        if (canvas.dataset.color !== String(row.paint)) canvas.dataset.color = String(row.paint);
        canvas.dataset.seq = String(++requestNumber);
      }
    }
    pump();
  };
  const observer = new IntersectionObserver(
    (entries) => {
      for (let e of entries) {
        if (e.isIntersecting) pending.add(e.target);
        else pending.delete(e.target);
      }
      pump();
    },
    { rootMargin: '145px 0px' }
  );
  function repaint(tile) {
    delete tile.dataset.paint;
    tile.querySelector('canvas').style.opacity = 0;
    observer.unobserve(tile);
    observer.observe(tile);
  }
  function preview(moving = false, ms = null) {
    if (!current || !previewing()) return;
    heroJob = {
      row: current,
      revision,
      moving,
      edge: moving ? (ms == null ? motionEdge : 216) : heroEdge(),
      ms,
      yaw: angle(pose[0]),
      tilt: clamp(pose[1], -1100, 1100),
    };
    pump();
  }
  function stop() {
    if (frame != null) cancelAnimationFrame(frame);
    revision++;
    frame = null;
    heroJob = null;
  }
  function play(orbit = false, explicit = false) {
    stop();
    if (!current || !previewing()) return;
    const [yaw, tilt, travel] = current.camera;
    const from = pose.slice();
    const duration = orbit ? 4500 : current.base === 0 ? 6000 : 5400;
    if ((reduced.matches && !explicit) || document.hidden) {
      pose = [yaw, tilt];
      preview();
      return;
    }
    let started;
    function step(now) {
      started ??= now;
      const time = Math.min(duration, Math.round(now - started));
      const t = time / duration;
      const ease = (x) => {
        const a = clamp(x, 0, 1);
        return a * a * (3 - 2 * a);
      };
      if (orbit) pose = [angle(Math.round(from[0] - 6283 * ease(t))), from[1]];
      else if (current.base != null) pose = [0, 0]; // The native camera drives this intro.
      else {
        const sweep = ease((time - 120) * 0.000365) - ease((time - 2860) * 0.000395);
        pose = [Math.round(yaw + travel * sweep), Math.round(tilt + 38 * Math.sin(t * Math.PI))];
      }
      if (time === duration) {
        frame = null;
        if (!orbit) pose = [yaw, tilt];
        preview();
      } else {
        preview(true, orbit ? null : time);
        frame = requestAnimationFrame(step);
      }
    }
    frame = requestAnimationFrame(step);
  }
  function rotate(x, y, final = false) {
    // Invalidate only at gesture boundaries. A pointer can move faster than
    // WASM draws. Keep displaying completed frames and replace only the queue.
    if (final) stop();
    pose = [angle(Math.round(x)), clamp(Math.round(y), -1050, 1050)];
    preview(!final);
  }
  $('replay').onclick = () => play(false, true);
  $('orbit').onclick = () => play(true, true);
  $('hero').onpointerdown = (e) => {
    if (e.button !== 0 || drag) return;
    stop();
    drag = {
      yaw: pose[0], tilt: pose[1], x: e.clientX, y: e.clientY,
      id: e.pointerId, scale: 4960 / Math.max(1, e.currentTarget.clientWidth),
    };
    $('hero').setPointerCapture(e.pointerId);
  };
  $('hero').onpointermove = (e) => {
    if (drag?.id !== e.pointerId) return;
    rotate(drag.yaw + (e.clientX - drag.x) * drag.scale, drag.tilt + (e.clientY - drag.y) * drag.scale * 0.58);
  };
  $('hero').onlostpointercapture = (e) => {
    if (drag?.id !== e.pointerId) return;
    drag = null;
    preview();
  };
  $('hero').onkeydown = (e) => {
    const offsets = { ArrowLeft: [-175, 0], ArrowRight: [175, 0], ArrowUp: [0, -90], ArrowDown: [0, 90] };
    if (e.key === 'Home') rotate(current.camera[0], current.camera[1], true);
    else if (Object.hasOwn(offsets, e.key)) {
      const [x, y] = offsets[e.key];
      rotate(pose[0] + x, pose[1] + y, true);
    } else return;
    e.preventDefault();
  };

  function prepareFile() {
    if (url) URL.revokeObjectURL(url);
    url = null;
    const down = $('download'),
      err = $('error');
    const name = $('binding').value.trim();
    const row = current;
    $('binding').setAttribute('aria-invalid', 'false');
    err.hidden = true;
    $('size').textContent = '';
    down.removeAttribute('href');
    down.setAttribute('aria-disabled', 'true');
    if (row.base != null) return;
    const manual = name.length !== 0;
    let file = row.data;
    if (manual) {
      // Text templates accept a new line at EOF. Binary models also need
      // their header length updated. Never rewrite the surface bytes.
      const binary = row.headerEnd != null;
      const end = row.headerEnd ?? row.data.length;
      const line = new TextEncoder().encode((binary ? '' : '\n') + 'local ' + name + '\n');
      const size = end - 6 + line.length;
      const buffer = new Uint8Array(row.data.length + line.length);
      buffer.set(row.data.subarray(0, end));
      buffer.set(line, end);
      if (binary) {
        buffer.set(row.data.subarray(end), end + line.length);
        buffer[4] = size & 255;
        buffer[5] = size >> 8;
      }
      validator ??= new WebAssembly.Instance(module).exports;
      if (buffer.length <= 65536) {
        const p = validator.input();
        new Uint8Array(validator.memory.buffer, p, buffer.length).set(buffer);
      }
      if (
        /[\u0000-\u001f\u007f]/.test(name) ||
        (binary && size > 4096) ||
        buffer.length > 65536 ||
        validator.parse(buffer.length)
      ) {
        $('binding').setAttribute('aria-invalid', 'true');
        err.textContent = 'Проверьте имя. Нужно от 3 до 80 символов без служебных знаков.';
        err.hidden = false;
        return;
      }
      file = buffer;
    }
    url = URL.createObjectURL(new Blob([file], { type: 'application/octet-stream' }));
    down.download = row.id + (manual ? '-local' : '') + '.traypods';
    down.href = url;
    down.removeAttribute('aria-disabled');
    $('download-label').textContent = manual ? 'Скачать для своего ПК' : 'Скачать .traypods';
    $('size').textContent = (file.length / 1024).toFixed(1).replace('.', ',') + ' Кб';
  }
  function shareURL() {
    return '#' + current.id + (current.paint === current.home ? '' : '~' + current.paint);
  }
  function updateHash() {
    if (location.protocol === 'file:') return;
    history.replaceState(null, '', shareURL());
  }
  function swatchButtons(row) {
    const nodes = row.colors.map(([label], i) => {
      const b = document.createElement('button');
      b.title = label;
      b.setAttribute('aria-label', label);
      b.style.setProperty('--paint', swatch(row, i));
      b.onclick = () => {
        if (row.paint === i) return;
        row.paint = i;
        updateSwatches(row);
        // Recolor the next frame without cancelling the active camera path.
        // When the intro has finished, play the new finish automatically.
        revision++;
        heroJob = null;
        if (frame == null) {
          if (drag || pose[0] !== row.camera[0] || pose[1] !== row.camera[1]) preview();
          else play();
        }
        repaint(tiles.get(row.id));
        updateHash();
      };
      return b;
    });
    $('swatches').replaceChildren(...nodes);
    updateSwatches(row);
  }
  function updateSwatches(row) {
    for (const [i, b] of Array.from($('swatches').children).entries())
      b.setAttribute('aria-pressed', String(i === row.paint));
    $('color').textContent = row.colors[row.paint][0];
    const dots = tiles.get(row.id).querySelectorAll('i');
    const last = dots.length - 1;
    if (row.colors.length > dots.length)
      dots[last].style.setProperty('--paint', swatch(row, Math.max(row.paint, last)));
  }
  function choose(row, open = false) {
    stop();
    drag = null;
    if (current) tiles.get(current.id).setAttribute('aria-pressed', 'false');
    current = row;
    motionEdge = 216;
    fast = slow = 0;
    pose = row.camera.slice(0, 2);
    const tile = tiles.get(row.id);
    tile.setAttribute('aria-pressed', 'true');
    $('title').textContent = row.names[0].replace(/(\d)-го /g, '$1‑го ');
    const base = row.base != null;
    $('kind').textContent = categories[row.category] + (base ? ' · Базовая модель' : '');
    $('base-info').hidden = !base;
    $('download').hidden = $('help').hidden = base;
    if (base) {
      $('base-info').textContent = {
        airpods: 'Режимы AirPods', models: 'Взять за основу', start: 'Как запустить TrayPods',
      }[row.section] + ' ↗';
      $('base-info').href = new URL('../#' + row.section, inline ? site : location.href);
    } else {
      $('src').href = row.source;
    }
    $('hero').setAttribute('aria-label', row.names[0]);
    $('hero').style.opacity = 0;
    $('copied').hidden = true;
    $('help').open = false;
    $('binding').value = '';
    const notes = {
      exact:
        'При совпадении имени TrayPods загрузит модель автоматически. Цвет выбирается правым кликом по устройству.',
      manual: 'При подключении кабелем Windows может показывать только звуковую карту. Укажите имя выхода внизу.',
      monitor: 'Модель подходит для выхода на наушники у микрофона. При совпадении имени она загрузится сама.',
      illustration:
        'Модель для просмотра. TrayPods показывает карточки только у аудиовыходов. Отдельного выхода у этого микрофона может не быть.',
    };
    $('tip').textContent = row.id.startsWith('apple-homepod-')
      ? 'Для звука нужен AirPlay. TrayPods может показать карточку, если аудиовыход уже есть в Windows.'
      : row.tip ?? notes[row.bind];
    $('install').hidden = row.bind === 'illustration';
    $('help-label').textContent =
      { manual: 'Привязать к аудиовыходу', illustration: 'Подробнее о модели' }[row.bind] ||
      'Как установить вручную';
    swatchButtons(row);
    prepareFile();
    if (open) {
      updateHash();
      if (mobile.matches) {
        restore = tile;
        document.body.classList.add('modal');
        $('detail').classList.add('open');
        $('detail').setAttribute('role', 'dialog');
        $('detail').setAttribute('aria-modal', 'true');
        $('browse').inert = document.querySelector('.bar').inert = true;
        $('close').focus({ preventScroll: true });
      }
    }
    document.querySelector('.lens').scrollTop = 0;
    play();
  }
  function closeDetail() {
    if (!$('detail').classList.contains('open')) return;
    stop();
    document.body.classList.remove('modal');
    $('detail').classList.remove('open');
    $('detail').removeAttribute('role');
    $('detail').removeAttribute('aria-modal');
    $('browse').inert = document.querySelector('.bar').inert = false;
    restore?.focus({ preventScroll: true });
    restore = null;
  }
  function makeTile(row) {
    const tile = document.createElement('button');
    tile.className = 'tile';
    tile.dataset.id = row.id;
    tile.setAttribute('aria-label', row.names[0]);
    tile.setAttribute('aria-pressed', 'false');
    const canvas = document.createElement('canvas');
    canvas.width = canvas.height = 172;
    canvas.style.opacity = 0;
    const name = document.createElement('span');
    name.className = 'name';
    name.textContent = row.names[0];
    const dots = document.createElement('span');
    dots.className = 'dots';
    dots.setAttribute('aria-hidden', 'true');
    for (let i = 0; i < Math.min(6, row.colors.length); i++) {
      const dot = document.createElement('i');
      dot.style.setProperty('--paint', swatch(row, i));
      dots.append(dot);
    }
    if (row.colors.length > 6) {
      const extra = document.createElement('small');
      extra.textContent = '+' + (row.colors.length - 6);
      dots.append(extra);
    }
    tile.append(canvas, name, dots);
    tile.onclick = () => choose(row, true);
    tiles.set(row.id, tile);
    observer.observe(tile);
    return tile;
  }
  function refresh() {
    const query = normalize($('find').value);
    const categories = filters[filter][1];
    const matches = items.filter((row) => categories.includes(row.category) && row.query.includes(query));
    for (const [i, b] of Array.from($('tabs').children).entries())
      b.setAttribute('aria-pressed', String(i === filter));
    for (const [id, tile] of tiles) tile.hidden = !matches.includes(byID.get(id));
    $('empty').hidden = matches.length !== 0;
    $('status').hidden = !query || !matches.length;
    $('status').textContent = label(matches.length, 'модель', 'модели', 'моделей') + ' по вашему запросу';
    $('detail').hidden = !matches.length;
    if (!matches.length) {
      stop();
      return;
    }
    if (!matches.includes(current)) choose(matches[0]);
    else if (!frame) preview();
  }
  function search() {
    refresh();
    if (scrollY > document.querySelector('.bar').offsetHeight) document.querySelector('.toolbar').scrollIntoView();
  }
  $('find').oninput = search;
  $('reset').onclick = () => {
    filter = 0;
    $('find').value = '';
    search();
    $('find').focus();
  };
  $('binding').oninput = prepareFile;
  $('link').onclick = async () => {
    const href = site + shareURL();
    try {
      await navigator.clipboard.writeText(href);
      $('copied').textContent = 'Ссылка на модель скопирована';
    } catch {
      $('copied').textContent = href;
    }
    $('copied').hidden = false;
    clearTimeout(copyTimer);
    copyTimer = setTimeout(() => {
      $('copied').hidden = true;
    }, 6500);
  };
  $('help').ontoggle = () => {
    if (!$('help').open) return;
    const lens = document.querySelector('.lens');
    lens.scrollTop = lens.scrollHeight - lens.clientHeight;
  };
  $('theme').onclick = () => {
    revision++;
    heroJob = null;
    dark = !dark;
    applyTheme();
    for (const el of tiles.values()) repaint(el);
    if (frame == null) preview();
  };
  $('close').onclick = closeDetail;
  $('detail').onclick = (e) => {
    if (e.target === $('detail')) closeDetail();
  };
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Escape') closeDetail();
    if (
      e.key === '/' &&
      !e.ctrlKey &&
      !e.metaKey &&
      document.activeElement?.tagName !== 'INPUT' &&
      !$('detail').classList.contains('open')
    ) {
      e.preventDefault();
      $('find').focus();
    }
  });
  document.addEventListener('visibilitychange', () => {
    if (document.hidden) stop();
    else {
      preview();
      pump();
    }
  });
  mobile.addEventListener('change', () => {
    closeDetail();
    if (!mobile.matches) preview();
  });
  reduced.addEventListener('change', () => {
    if (reduced.matches) {
      stop();
      preview();
    }
  });
  window.addEventListener('pagehide', (e) => {
    if (e.persisted) return;
    if (url) URL.revokeObjectURL(url);
    if (inline) URL.revokeObjectURL(workerUrl);
    worker.terminate();
  });

  const total = items.reduce((sum, r) => sum + r.colors.length, 0);
  $('amount').textContent =
    label(items.length, 'модель', 'модели', 'моделей') +
    '  ·  ' +
    label(total, 'расцветка', 'расцветки', 'расцветок');
  for (const [i, [name, groups]] of filters.entries()) {
    const b = document.createElement('button'),
      n = document.createElement('span');
    n.textContent = items.filter((r) => groups.includes(r.category)).length;
    b.append(name, n);
    b.onclick = () => {
      filter = i;
      search();
    };
    $('tabs').append(b);
  }
  const featured = [
    'sony-wh-1000xm5',
    'apple-airpods-max',
    'apple-airpods-pro',
    'yandex-station-bork',
    'nothing-ear-a',
    'hyperx-quadcast-s',
    'apple-airpods-3',
    'apple-homepod-mini',
    'ardor-vault-white',
    'beats-fit-pro',
    'apple-airpods',
    'yandex-station-mini-2',
    'amazon-echo-dot-max',
    'jbl-authentics-300',
    'yandex-station-max',
    'fifine',
    'powerbeats-pro',
    'google-nest-audio',
    'huawei-freebuds-6',
    'nothing-headphone-1',
    'jbl-charge-5',
    'xiaomi-buds-5',
    'marshall-major-v',
    'edifier-mr4',
    'beats-solo-3',
    'defender-aurora-s30',
    'samsung-galaxy-buds-live',
    'yandex-station-midi',
    'razer-blackshark-v2-pro',
    'sber-boom',
    'huawei-freeclip',
    'jbl-clip-5',
    'xiaomi-redmi-buds-6-pro',
    'shure-mv7-plus',
    'bose-qc-ultra',
    'nothing-ear-stick',
    'yandex-station-duo-max',
    'sony-wf-1000xm5',
    'marshall-emberton-ii',
    'logitech-g435',
    'sonos-era-300',
    'apple-homepod-2',
    'amazon-echo-pop',
    'jbl-authentics-200',
  ];
  const priority = (r) => (featured.includes(r.id) ? featured.indexOf(r.id) : 1000);
  items.sort((a, b) => priority(a) - priority(b) || a.names[0].localeCompare(b.names[0], 'ru'));
  for (const r of items) r.home = r.paint;
  $('tiles').append(...items.map(makeTile));
  const deepLink = () => {
    const [id, paint] = location.hash.slice(1).split('~');
    const match = byID.get(id);
    if (!match) return;
    const selected = paint && /^\d+$/.test(paint) && Number(paint) < match.colors.length ? Number(paint) : match.home;
    if (selected !== match.paint) {
      match.paint = selected;
      repaint(tiles.get(match.id));
    }
    if (tiles.get(id).hidden) {
      filter = 0;
      $('find').value = '';
      refresh();
    }
    choose(match, true);
  };
  const query = new URLSearchParams(location.search).get('q');
  if (query) $('find').value = query.slice(0, 80);
  refresh();
  deepLink();
  window.addEventListener('hashchange', deepLink);
}
start().catch(fatal);
