"use strict";
(() => {
  const $ = (selector) => document.querySelector(selector);
  const all = (selector) => Array.from(document.querySelectorAll(selector));
  const stage = $(".showroom");
  const card = $(".device-card");
  const poster = $(".poster");
  const motion = $("#motion");
  const restore = $("#restore");
  const devices = all("[data-device]");
  const themes = all("button[data-theme]");
  const routes = all("[data-audio]");
  const media = window.matchMedia("(prefers-reduced-motion: reduce)");
  const label = (name) => devices.find(b => b.dataset.device === name).dataset.label;
  const setPressed = (buttons, active) => buttons.forEach(button =>
    button.setAttribute("aria-pressed", String(button === active)));
  const selected = (buttons) => buttons.find(b => b.getAttribute("aria-pressed") === "true");
  const pop = (element) => {
    if (!media.matches && element.animate) {
      element.animate([{ opacity: .65, transform: "scale(.95) translateY(7px)" },
        { opacity: 1, transform: "scale(1) translateY(0)" }],
        { duration: 290, easing: "cubic-bezier(.22,.9,.33,1)" });
    }
  };
  let paused = media.matches;
  let visible = true;
  let clip = $(".clip");
  let source = "";
  let lastFrame = 0;
  const syncMotion = () => {
    const title = paused ? "Воспроизвести анимацию" : "Приостановить анимацию";
    motion.setAttribute("aria-label", title);
    motion.title = title;
    motion.classList.toggle("is-paused", paused);
    const video = clip;
    if (paused || !visible || card.hidden || document.hidden) {
      video.pause();
      return;
    }
    if (!video.hasAttribute("src")) video.src = source;
    video.play().catch(error => {
      if (video !== clip || error.name === "AbortError") return;
      paused = true;
      syncMotion();
    });
  };
  function showDevice(announce = true) {
    const dev = selected(devices).dataset.device;
    const theme = selected(themes).dataset.theme;
    const key = dev + "-" + theme;
    const copy = {
      max: "примерный заряд 80%",
      pro: "примерный заряд 90%, футляр около 60%",
      vault: "подключены",
      mini: "подключена",
      tower: "подключена"
    };
    const name = label(dev) + ", " + copy[dev];
    stage.dataset.theme = theme;
    poster.src = "./media/" + key + ".webp";
    poster.alt = name;
    clip.pause();
    const video = clip.cloneNode(false);
    video.removeAttribute("src");
    video.classList.remove("ready");
    video.muted = true;
    video.addEventListener("playing", () => {
      const reveal = () => { if (video === clip) video.classList.add("ready"); };
      if (video.requestVideoFrameCallback) video.requestVideoFrameCallback(reveal);
      else requestAnimationFrame(reveal);
    }, {once: true});
    video.addEventListener("error", () => {
      if (video === clip) video.classList.remove("ready");
    });
    clip.replaceWith(video);
    clip.removeAttribute("src");
    clip.load();
    clip = video;
    source = "./media/" + key + ".mp4";
    card.hidden = false;
    restore.hidden = true;
    motion.hidden = false;
    if (announce) {
      $("#card-state").textContent = name + (theme === "light" ? ", светлая тема" : ", тёмная тема");
      pop(card);
    }
    syncMotion();
  }
  devices.forEach(btn => btn.addEventListener("click", () => {
    setPressed(devices, btn);
    showDevice();
  }));
  themes.forEach(btn => btn.addEventListener("click", () => {
    setPressed(themes, btn);
    showDevice();
    renderMenu();
  }));
  $(".close").addEventListener("click", () => {
    card.hidden = motion.hidden = true;
    restore.hidden = false;
    syncMotion();
    restore.focus({preventScroll:true});
  });
  restore.addEventListener("click", () => {
    showDevice();
    $(".close").focus({preventScroll:true});
  });
  motion.addEventListener("click", () => { paused = !paused; syncMotion(); });
  document.addEventListener("visibilitychange", syncMotion);
  if (media.addEventListener) media.addEventListener("change", e => {
    if (e.matches) { paused = true; syncMotion(); }
  });
  if ("IntersectionObserver" in window) {
    const watcher = new IntersectionObserver(([entry]) => {
      visible = entry.isIntersecting;
      syncMotion();
    });
    watcher.observe(stage);
  }

  function renderMenu() {
    const output = selected(routes);
    const title = "Выбран выход " + output.getAttribute("aria-label");
    $("#menu").src = "./media/tray-" + output.dataset.audio + "-" + stage.dataset.theme + ".webp";
    $("#menu").alt = "Меню TrayPods. " + title;
    $("#route-state").textContent = title;
  }
  function choose(button) {
    setPressed(routes, button);
    renderMenu();
  }
  function next() {
    choose(routes[(routes.indexOf(selected(routes)) + 1) % routes.length]);
    $(".shortcut").classList.add("pressed");
    clearTimeout(lastFrame);
    lastFrame = setTimeout(() => $(".shortcut").classList.remove("pressed"), 140);
  }
  routes.forEach(button => button.addEventListener("click", () => choose(button)));
  $(".shortcut").addEventListener("click", next);
  $(".cycle").addEventListener("click", next);

  const volume = $("#volume");
  const placements = all("button[data-place]");
  function paintLevel() {
    const value = Number(volume.value);
    $(".hud").style.backgroundPosition =
      ((value % 10) / 9 * 100) + "% " + Math.floor(value / 10) * 10 + "%";
    volume.setAttribute("aria-valuetext", value + "%");
  }
  placements.forEach(btn => btn.addEventListener("click", () => {
    setPressed(placements, btn);
    $(".volume-screen").dataset.place = btn.dataset.place;
    paintLevel();
  }));
  volume.addEventListener("input", paintLevel);
  paintLevel();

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
  showDevice(false);
})();
