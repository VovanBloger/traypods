"use strict";
(() => {
  const $ = selector => document.querySelector(selector);
  const all = selector => [...document.querySelectorAll(selector)];
  const stage = $(".showroom");
  const studio = $(".studio");
  const glass = $(".glass");
  const card = $(".device-card");
  const restore = $("#restore");
  const themes = all("button[data-theme]");
  const devices = all("[data-device]");
  const picks = all("[data-pick]");
  const routes = all("[data-audio]");
  const steps = all("button[data-scene]");
  const volume = $("#volume");
  const placements = all("button[data-place]");
  const tour = $("#tour");
  const zoom = $(".zoom");
  const reduced = matchMedia("(prefers-reduced-motion: reduce)");
  const connection = navigator.connection;
  // Older browsers don't group details by name.
  if (!("name" in document.createElement("details"))) {
    const questions = all(".faq details");
    for (const question of questions) question.addEventListener("toggle", () => {
      if (question.open) for (const other of questions) if (other !== question) other.open = false;
    });
  }
  const root = "./media/desktop/";
  const visible = new Set();
  const session = new Map();
  const choose = (buttons, value, prop) => buttons.forEach(button =>
    button.setAttribute("aria-pressed", String(button.dataset[prop] === value)));
  const hint = {
    max: "примерный заряд 80%",
    pro: "примерный заряд 90%, футляр около 60%",
    vault: "подключены, пример для своих наушников", mini: "подключена", tower: "подключена"
  };
  let device = "max";
  let theme = "light";
  let scene = "card";
  let timer, keyReset, levelFrame;
  let autoLevel = false;
  let renderTick = 0;
  const title = () => devices.find(b => b.dataset.device === device).dataset.label;
  const canShow = element => visible.has(element) && !document.hidden;
  const pop = (target, offset = "translateY(8px) scale(.93)") => {
    if (reduced.matches || !target.animate) return;
    target.getAnimations().forEach(animation => animation.cancel());
    target.animate([
      { opacity: .28, transform: offset },
      { opacity: 1, transform: "none" }
    ], { duration: 380, easing: "cubic-bezier(.18,.91,.28,1)" });
  };
  function syncClip(box, active) {
    const video = box.querySelector("video");
    video.hidden = reduced.matches || !!connection?.saveData;
    if (!active || video.hidden) {
      video.pause();
      return;
    }
    if (!video.hasAttribute("src")) video.src = video.dataset.source;
    video.muted = true;
    video.play().catch(() => {
      if (video.paused) video.classList.remove("ready");
    });
  }
  // Keep a still image visible until the browser actually presents a frame.
  function clips() {
    const src = "./media/" + device + "-" + theme;
    const revision = device === "vault" ? "?v=013" : "";
    const movie = src + ".mp4?v=022";
    for (const box of [card, $("#demo-card")]) {
      const image = box.querySelector(".poster");
      const poster = src + ".webp" + revision;
      if (image.getAttribute("src") !== poster) image.src = poster;
      image.alt = title() + ", " + hint[device];
      const old = box.querySelector("video");
      if (old.dataset.source === movie) continue;
      old.pause();
      const video = old.dataset.source ? old.cloneNode(false) : old;
      if (video !== old) {
        video.classList.remove("ready");
        video.removeAttribute("src");
        old.replaceWith(video);
        old.removeAttribute("src");
        old.load();
      }
      video.dataset.source = movie;
      video.muted = true;
      video.addEventListener("playing", () => {
        const ready = () => video.classList.add("ready");
        if (video.requestVideoFrameCallback) video.requestVideoFrameCallback(ready);
        else requestAnimationFrame(ready);
      }, {once:true});
      video.addEventListener("error", () => video.classList.remove("ready"));
    }
  }
  function syncVideo() {
    syncClip(card, canShow(stage) && !card.hidden);
    syncClip($("#demo-card"), canShow(studio) && scene === "card");
  }
  function changeDevice(key, origin) {
    device = key;
    choose(devices, key, "device");
    choose(routes, key, "audio");
    choose(picks, key, "pick");
    $(".vault-link").hidden = $("#vault-intro").hidden = key !== "vault";
    $("#card-intro").hidden = key === "vault";
    choose(themes, theme, "theme");
    studio.dataset.theme = stage.dataset.theme = theme;
    $("#menu").src = root + "menu-" + device + "-" + theme + ".webp";
    $("#menu").alt = "Меню TrayPods. Выбран выход " + title();
    if (origin === "hero") {
      restore.hidden = true;
      card.hidden = false;
      $("#card-state").textContent = title() + ", " + hint[device] +
        (theme === "light" ? ", светлая тема" : ", тёмная тема");
      pop(card);
    } else if (origin === "desk") {
      $("#route-state").textContent = "Выбран выход " + title();
      if (scene === "card") pop($("#demo-card"));
    }
    clips();
    if (scene === "sound") paintLevel();
    syncVideo();
  }
  devices.forEach(btn => btn.addEventListener("click", () => changeDevice(btn.dataset.device, "hero")));
  themes.forEach(btn => btn.addEventListener("click", () => {
    theme = btn.dataset.theme;
    changeDevice(device, "hero");
  }));
  $(".device-card .close").addEventListener("click", () => {
    card.hidden = true;
    restore.hidden = false;
    syncVideo();
    restore.focus({preventScroll:true});
  });
  restore.addEventListener("click", () => {
    changeDevice(device, "hero");
    $(".device-card .close").focus({preventScroll:true});
  });

  // Compose the two native raster layers instead of storing a video of every volume.
  function asset(file) {
    if (!session.has(file)) {
      const image = new Image();
      image.src = root + file + ".webp" + (file.endsWith("-vault") ? "?v=013" : "");
      session.set(file, image);
    }
    return session.get(file);
  }
  function paintLevel() {
    const value = Number(volume.value);
    volume.setAttribute("aria-valuetext", value + "%");
    const tick = ++renderTick;
    const skin = glass.dataset.place === "island" ? "island" : "bottom-" + theme;
    const face = asset(skin + "-" + device);
    const levels = asset(skin + "-levels");
    if (!face.complete || !levels.complete) {
      Promise.all([face.decode(), levels.decode()]).then(() => {
        if (tick === renderTick) paintLevel();
      }).catch(() => {});
      return;
    }
    const w = face.naturalWidth, h = face.naturalHeight;
    if (!w || !h || !levels.naturalWidth) return;
    const canvas = $(".hud canvas");
    if (canvas.width !== w || canvas.height !== h) {
      canvas.width = w;
      canvas.height = h;
    }
    const context = canvas.getContext("2d");
    context.clearRect(0, 0, w, h);
    context.drawImage(face, 0, 0);
    context.drawImage(levels, value % 10 * w, Math.floor(value / 10) * h, w, h, 0, 0, w, h);
  }
  function volumeSweep() {
    if (reduced.matches || !tour.checked || !canShow(studio)) return;
    autoLevel = true;
    const start = performance.now(), from = Number(volume.value);
    const step = t => {
      const progress = Math.min(1, Math.max(0, (t - start - 200) / 2000));
      const next = Math.round(from + (84 - from) * Math.sin(progress * Math.PI) ** 2);
      if (next !== Number(volume.value)) { volume.value = next; paintLevel(); }
      if (progress < 1) levelFrame = requestAnimationFrame(step);
      else autoLevel = false;
    };
    levelFrame = requestAnimationFrame(step);
  }
  function stopSweep() {
    cancelAnimationFrame(levelFrame);
    if (autoLevel) {
      volume.value = volume.defaultValue;
      autoLevel = false;
      if (scene === "sound") paintLevel();
    }
  }
  function schedule() {
    clearTimeout(timer);
    if (canShow(studio) && tour.checked && !reduced.matches) {
      const index = steps.findIndex(b => b.dataset.scene === scene);
      timer = setTimeout(() => reveal(steps[(index + 1) % steps.length].dataset.scene), 5100);
    }
  }
  function manual() {
    tour.checked = false;
    clearTimeout(timer);
    stopSweep();
  }
  function reveal(key) {
    stopSweep();
    scene = studio.dataset.scene = key;
    choose(steps, key, "scene");
    for (const box of all(".scene-window")) box.hidden = box.id !== "demo-" + key;
    for (const copy of all(".explain [data-for]")) copy.hidden = copy.dataset.for !== key;
    if (key === "sound") { paintLevel(); volumeSweep(); }
    const shift = key === "sound" && glass.dataset.place === "island" ? "-18px" : "14px";
    pop($("#demo-" + key), "translateY(" + shift + ") scale(.91)");
    syncVideo();
    schedule();
  }
  function next() {
    manual();
    const idx = routes.findIndex(btn => btn.dataset.audio === device);
    changeDevice(routes[(idx + 1) % routes.length].dataset.audio, "desk");
    $(".shortcut").classList.add("pressed");
    clearTimeout(keyReset);
    keyReset = setTimeout(() => $(".shortcut").classList.remove("pressed"), 165);
  }
  for (const button of all(".step, [data-open]")) button.addEventListener("click", () => {
    manual();
    const destination = button.dataset.open || button.dataset.scene;
    reveal(destination);
    if (button.closest(".scene-window")) {
      steps.find(b => b.dataset.scene === destination).focus({preventScroll:true});
    }
  });
  for (const button of [...routes, ...picks]) button.addEventListener("click", () => {
    manual();
    changeDevice(button.dataset.audio || button.dataset.pick, "desk");
  });
  $(".shortcut").addEventListener("click", next);
  $(".cycle").addEventListener("click", next);
  placements.forEach(btn => btn.addEventListener("click", () => {
    manual();
    glass.dataset.place = btn.dataset.place;
    choose(placements, btn.dataset.place, "place");
    paintLevel();
    pop($(".hud"), "scale(.87)");
  }));
  volume.addEventListener("input", () => {
    autoLevel = false;
    manual();
    volume.defaultValue = volume.value;
    paintLevel();
  });
  // Do not let the scene change between a press and a click or steal focus.
  studio.addEventListener("pointerdown", e => {
    if (!e.target.closest(".auto")) manual();
  });
  studio.addEventListener("focusin", e => {
    if (e.target.closest(".explain,.scene-window")) manual();
  });
  function expand(on) {
    studio.classList.toggle("enlarged", on);
    zoom.setAttribute("aria-expanded", String(on));
    zoom.title = on ? "Уменьшить" : "Увеличить";
    zoom.setAttribute("aria-label", zoom.title + " демонстрацию");
  }
  zoom.addEventListener("click", () => {
    manual();
    expand(!studio.classList.contains("enlarged"));
  });
  document.addEventListener("keydown", e => {
    if (e.key === "Escape") expand(false);
  });
  function observe() {
    if (!canShow(studio) || !tour.checked || reduced.matches) stopSweep();
    syncVideo();
    schedule();
  }
  tour.checked = !reduced.matches;
  tour.addEventListener("change", () => {
    if (tour.checked && reduced.matches) {
      tour.checked = false;
      $("#route-state").textContent = "В системе включено уменьшение движения";
    }
    observe();
  });
  document.addEventListener("visibilitychange", observe);
  connection?.addEventListener?.("change", syncVideo);
  if (reduced.addEventListener) reduced.addEventListener("change", e => {
    if (e.matches) tour.checked = false;
    observe();
  });
  if ("IntersectionObserver" in window) {
    const observer = new IntersectionObserver(entries => {
      for (const e of entries) {
        const active = e.isIntersecting && (e.target === stage || e.intersectionRatio >= .24);
        if (active) visible.add(e.target);
        else visible.delete(e.target);
      }
      observe();
    }, {threshold: [0, .24]});
    observer.observe(stage);
    observer.observe(studio);
  } else {
    visible.add(stage);
    visible.add(studio);
  }
  const copy = $("#copy");
  let reset;
  copy.addEventListener("click", async () => {
    clearTimeout(reset);
    try {
      await navigator.clipboard.writeText($("#digest").textContent);
      copy.classList.add("done");
      $("#copy span").textContent = "Скопировано";
    } catch {
      const range = document.createRange();
      range.selectNodeContents($("#digest"));
      const selection = window.getSelection();
      selection.removeAllRanges();
      selection.addRange(range);
      $("#copy span").textContent = "Выделено";
    }
    reset = setTimeout(() => {
      copy.classList.remove("done");
      $("#copy span").textContent = "Скопировать";
    }, 2100);
  });
  document.documentElement.classList.add("js");
  changeDevice("max");
  observe();
})();
