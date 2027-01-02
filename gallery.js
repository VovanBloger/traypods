// Compile once. The gallery worker and the editable model use separate
// instances so their memory, input and animation state stay independent.
let compiled;
export function loadRenderer() {
  if (!compiled) {
    compiled = fetch("./model.wasm?v=028").then(response => {
      if (!response.ok) throw Error("Failed to load the TrayPods renderer");
      return response.arrayBuffer();
    }).then(bytes => WebAssembly.compile(bytes)).catch(error => {
      compiled = null;
      throw error;
    });
  }
  return compiled;
}

// Match device_frame in studio.rs and the cropped Windows face in product.rs.
const devices = {
  max:   {id:0, top:143, battery:80},
  pro:   {id:1, top:127, battery:90, earbuds:true},
  vault: {id:2, top:143, status:"Подключены"},
  mini:  {id:3, top:139, status:"Подключена"},
  tower: {id:4, top:141, status:"Подключена"}
};

function faceFor(box) {
  const canvas = box.querySelector(".device-model");
  const image = box.querySelector(".poster");
  const face = document.querySelector("#model-face").content.firstElementChild.cloneNode(true);
  const charge = face.querySelector(".charge");
  const extra = charge.cloneNode(true);
  face.append(extra);
  canvas.before(face);
  function badge(group, amount, label, text, x) {
    group.setAttribute("transform", "translate(" + x + " " + (label ? 490 : 506) + ")");
    group.querySelector(".meter").setAttribute("stroke-dasharray", (amount || 100) + " 100");
    group.querySelector(".connected").style.display = amount ? "none" : "";
    group.querySelector(".reading").textContent = amount ? "≈" + amount + "%" : text;
    group.querySelector(".part").textContent = label;
  }
  function display(key, title, skin) {
    const model = devices[key];
    face.dataset.skin = skin;
    canvas.style.setProperty("--model-y", model.top);
    face.querySelector(".model-name").textContent = title;
    badge(charge, model.battery, model.earbuds ? "Наушники" : "", model.status, model.earbuds ? 200 : 298);
    extra.style.display = model.earbuds ? "" : "none";
    if (model.earbuds) badge(extra, 60, "Футляр", "", 396);
    canvas.dataset.model = key;
    canvas.classList.add("ready");
    box.classList.add("rendered");
  }
  function still(url) {
    if (image.getAttribute("src") !== url) image.src = url;
    box.classList.remove("rendered");
    canvas.classList.remove("ready");
    delete canvas.dataset.model;
  }
  return {face, canvas, image, display, still, active:false, width:0};
}

export function createGallery(boxes, reduced, connection) {
  const cards = boxes.map(faceFor);
  let key, title, theme, poster, worker, buffer, request, previous, lastFrame;
  let version = 0, phase = 0, degrees = 0, limit = 432, slow = 0, fast = 0;
  let loading = false, failed = false, busy = false, dirty = true;
  let pointer, paused = false, manual = false;
  const quiet = () => reduced.matches || connection?.saveData;
  const automatic = () => !quiet() && !pointer && !paused;
  const active = () => !document.hidden && cards.some(item => item.active);

  function fallback() {
    failed = true;
    worker?.terminate();
    worker = null;
    for (const item of cards) {
      if (poster) item.still(poster);
      item.canvas.hidden = true;
    }
  }

  async function start() {
    loading = true;
    try {
      worker = new Worker("./render-worker.js?v=025");
      worker.onerror = fallback;
      worker.onmessageerror = fallback;
      const module = await loadRenderer();
      if (failed) return;
      worker.onmessage = present;
      // Leave both canvases untouched until the renderer is available. Older
      // browsers receive pixels instead and paint them in present().
      const surfaces = window.OffscreenCanvas && cards.every(c => c.canvas.transferControlToOffscreen)
        ? cards.map(c => c.canvas.transferControlToOffscreen()) : [];
      worker.postMessage({module, surfaces}, surfaces);
      loading = false;
      schedule();
    } catch {
      fallback();
    }
  }

  function schedule() {
    if (failed || loading || !active() || (quiet() && !manual)) return;
    if (!worker) return start();
    if (!busy && !request && (dirty || automatic())) request = requestAnimationFrame(draw);
  }

  function draw(now) {
    request = 0;
    if (!active() || failed || (quiet() && !manual)) return;
    // Keep the six-second cycle independent of monitor refresh and CPU speed.
    if (automatic()) {
      if (previous != null) {
        const elapsed = now - previous;
        if (!dirty && elapsed < 15) return schedule();
        phase = (phase + elapsed) % 6000;
      }
      previous = now;
    }
    if (!dirty && !automatic()) return;
    const time = Math.round(key === "max" ? phase : Math.min(5400, phase));
    if (!dirty && time === lastFrame) return schedule();
    lastFrame = time;
    const edge = Math.min(limit, Math.max(326, ...cards.filter(c => c.active).map(c =>
      Math.round(c.width * 2 * devicePixelRatio))));
    busy = true;
    dirty = false;
    worker.postMessage({
      version, id:devices[key].id, time, edge, pixels:buffer,
      visible:cards.map(card => card.active),
      background:theme === "light" ? 0xfbfbfb : 0x1c1c1e,
      yaw:Math.round(degrees * Math.PI / 180 * 1000)
    }, buffer ? [buffer.buffer] : []);
    buffer = null;
  }

  function present({data}) {
    busy = false;
    buffer = data.pixels;
    if (data.version === version && active() && (!quiet() || manual)) {
      const edge = data.edge;
      const image = buffer && new ImageData(buffer, edge, edge);
      for (const [index,card] of cards.entries()) {
        if (!card.active || !data.visible[index]) continue;
        const canvas = card.canvas;
        if (image) {
          if (canvas.width !== edge) canvas.width = canvas.height = edge;
          canvas.getContext("2d", {alpha:false}).putImageData(image, 0, 0);
        }
        if (canvas.dataset.model !== key || card.face.dataset.skin !== theme) {
          card.display(key, title, theme);
        }
      }
      // Ignore brief stalls and restore detail once the device has headroom.
      slow = data.cost > 16 ? slow + 1 : Math.max(0, slow - 1);
      fast = data.cost < 9 ? fast + 1 : Math.max(0, fast - 2);
      if (slow >= 9 && edge > 256) {
        limit = Math.max(256, Math.floor(edge * .8));
        slow = 0;
      } else if (fast >= 90 && limit < 432) {
        limit = Math.min(432, Math.ceil(limit * 1.2));
        fast = 0;
      }
    }
    schedule();
  }

  function updateAngle(value) {
    degrees = ((Math.round(value) % 360) + 540) % 360 - 180;
    for (const {canvas} of cards) canvas.setAttribute("aria-valuenow", degrees);
    dirty = true;
    schedule();
  }

  function beginTurn() {
    if (quiet() && !manual) phase = 2600;
    manual = true;
    previous = null;
  }

  // Cache the CSS width so animation frames never have to force a layout.
  const sizes = window.ResizeObserver && new ResizeObserver(entries => {
    for (const entry of entries) {
      const card = cards.find(item => item.canvas === entry.target);
      card.width = entry.contentRect.width;
    }
  });
  for (const card of cards) {
    const {canvas} = card;
    if (!window.Worker || !window.WebAssembly) { fallback(); break; }
    canvas.hidden = false;
    sizes?.observe(canvas);
    canvas.tabIndex = 0;
    canvas.title = "Потяните в сторону или нажмите ← → для поворота. Пробел — пауза.";
    canvas.setAttribute("role","slider");
    canvas.setAttribute("aria-valuemin",-180);
    canvas.setAttribute("aria-valuemax",180);
    canvas.setAttribute("aria-valuenow",0);
    canvas.addEventListener("pointerdown", event => {
      if (!event.isPrimary || event.button !== 0 || pointer) return;
      canvas.setPointerCapture(event.pointerId);
      pointer = {id:event.pointerId, start:event.clientX, width:card.width || canvas.clientWidth || 1, angle:degrees};
      previous = null;
    });
    canvas.addEventListener("pointermove", event => {
      if (event.pointerId !== pointer?.id) return;
      const delta = event.clientX - pointer.start;
      if (Math.abs(delta) < 3 && !pointer.moved) return;
      pointer.moved = true;
      beginTurn();
      updateAngle(pointer.angle + delta * 180 / pointer.width);
    });
    canvas.addEventListener("lostpointercapture", event => {
      if (event.pointerId !== pointer?.id) return;
      pointer = null;
      previous = null;
      schedule();
    });
    canvas.addEventListener("keydown", event => {
      if (event.key === " " && !quiet()) {
        event.preventDefault();
        paused = !paused;
        previous = null;
        schedule();
        return;
      }
      if (!["ArrowLeft","ArrowRight","ArrowUp","ArrowDown","Home","End"].includes(event.key)) return;
      event.preventDefault();
      beginTurn();
      const step = ["ArrowLeft","ArrowDown"].includes(event.key) ? -15 : 15;
      updateAngle(event.key === "Home" ? 0 : event.key === "End" ? 180 : degrees + step);
    });
  }

  function select(device, skin, name, description) {
    if (device !== key) {
      degrees = phase = 0;
      manual = paused = false;
      limit = 432;
      slow = fast = 0;
      pointer = null;
    }
    key = device;
    theme = skin;
    title = name;
    version++;
    previous = null;
    dirty = true;
    poster = "./media/" + key + "-" + theme + ".webp" + (key === "vault" ? "?v=013" : "");
    for (const item of cards) {
      const {image,canvas} = item;
      image.alt = name + ", " + description;
      canvas.setAttribute("aria-label", "Поворот " + image.alt);
      canvas.setAttribute("aria-valuenow", degrees);
      // Do not fetch the other nine fallback images on a working gallery.
      if (failed || (quiet() && !manual) || loading) item.still(poster);
    }
  }

  function sync(visibility) {
    for (const [i,item] of cards.entries()) item.active = visibility[i];
    if (!active()) previous = null;
    if (quiet() && !manual) for (const item of cards) item.still(poster);
    dirty = true;
    schedule();
  }

  function preferences() {
    version++;
    manual = paused = false;
    previous = null;
    sync(cards.map(item => item.active));
  }
  reduced.addEventListener?.("change", preferences);
  connection?.addEventListener?.("change", preferences);
  return {select, sync};
}
