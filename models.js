import { loadRenderer } from "./gallery.js?v=028";
// Inputs stay in this tab. Only the explicit GitHub button opens an outside URL.
(() => {
  const $ = selector => document.querySelector(selector);
  const all = selector => [...document.querySelectorAll(selector)];
  const section = $("#models");
  const studio = $(".sample-view");
  const preview = $("#sample-canvas");
  const code = $("#model-code"), status = $("#code-status");
  const product = $("#product"), shade = $("#shade"), local = $("#local-key");
  const stepSave = $(".stages [data-page=save]");
  const example = $("#examples");
  const vault = "vault-white";
  const vaultModes = all("#vault-mode button");
  let original = false;
  const turn = $("#turn");
  const colors = $("#paints");
  const consent = $("#permit");
  const motion = matchMedia("(prefers-reduced-motion: reduce)");
  const encoder = new TextEncoder();
  const message = (node, text, state = "") => {
    node.textContent = text;
    node.dataset.state = state;
  };
  const catalog = new Set([...example.options].map(o => o.value));
  const repo = "https://github.com/VovanBloger/traypods";
  const errors = [
    "",
    "Файл должен занимать не больше 4096 байт.",
    "Первая строка должна быть traypods 1. Скопируйте только блок модели.",
    "Неизвестная команда. Допускаются только имя, привязка, цвета и детали из инструкции.",
    "В файле должно быть одно название name.",
    "Нужно точное имя модели, от 3 до 80 знаков. Общее имя выхода можно добавить на шаге 3.",
    "В color нужны четыре цвета по 6 знаков HEX и подпись до 28 знаков.",
    "Повторяется имя устройства, название цвета или набор оттенков.",
    "Проверьте число полей, пробелы, номер материала 1–4 и целые числа.",
    "Проверьте размеры и координаты по инструкции. У стержня должны отличаться концы.",
    "Допускается до 24 деталей, 12 цветов и 6 дополнительных имён.",
    "Для пары наушников нужна только одна строка phones или buds.",
    "Добавьте name, хотя бы один color и хотя бы одну деталь.",
    "Проверьте кодировку UTF-8. Вместо табуляции используйте пробелы.",
    "В модели может быть только одна локальная привязка."
  ];
  const localHelp = $("#local-note").textContent;
  const fixLabel = $("#copy-fix").textContent;
  let engine, pending, context, promptRequest, prompt = "", form = "ask", valid = false;
  let active = null, selected = 0, publicText = "", downloadText = "", fileName = "";
  let visible = false, sceneToken = 0, frameId = 0, pointer = null, still = false;
  const sampleCache = new Map();
  function refreshPrompt() {
    if (!prompt) return;
    const name = product.value.trim();
    const pref = shade.value.trim();
    $("#prompt").value = prompt
      .replace("{{MODEL}}", () => name || "{{MODEL}}")
      .replace("{{COLOR}}", () => pref || "все подтверждённые расцветки");
  }
  function loadPrompt() {
    if (!promptRequest) {
      promptRequest = fetch("./PROMPT.md?v=019").then(r => {
        if (!r.ok) throw Error();
        return r.text();
      }).then(text => {
        prompt = text;
        refreshPrompt();
      }).catch(() => {
        promptRequest = null;
        $("#prompt").value = "Откройте запрос по ссылке ниже.";
      });
    }
    return promptRequest;
  }
  $(".prompt-view").addEventListener("toggle", e => {
    if (e.target.open) loadPrompt();
  });
  [product, shade].forEach(el => el.addEventListener("input", () => {
    el.setCustomValidity("");
    refreshPrompt();
    $("#pasted").hidden = true;
  }));
  function showForm(step) {
    if (step === "save" && !valid) return;
    form = step;
    for (const button of all("[data-page]")) button.setAttribute("aria-pressed", String(button.dataset.page === step));
    for (const panel of all("[data-form]")) panel.hidden = panel.dataset.form !== step;
    $("#maker-error").textContent = "";
    if (step === "save") prepareDownload();
    if (step === "check") initialize();
  }
  all("[data-page]").forEach(b => b.addEventListener("click", () => showForm(b.dataset.page)));
  async function copy(text, target) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      if (target) {
        const wrap = target.closest("details");
        if (wrap) wrap.open = true;
        target.focus();
        target.select();
      }
      return false;
    }
  }
  $("#make-prompt").addEventListener("submit", async e => {
    e.preventDefault();
    if (!product.value.trim()) {
      product.setCustomValidity("Укажите марку и модель.");
      product.reportValidity();
      return;
    }
    if (!prompt) await loadPrompt();
    if (!prompt) {
      $(".prompt-view").open = true;
      $("#maker-error").textContent = "Не удалось загрузить текст. Откройте шаблон на GitHub.";
      return;
    }
    refreshPrompt();
    if (await copy($("#prompt").value, $("#prompt"))) {
      showForm("check");
      $("#pasted").hidden = false;
    } else {
      $("#maker-error").textContent = "Браузер не дал доступ к буферу обмена. Текст выделен, скопируйте его вручную.";
    }
  });

  function tidy(raw) {
    const cleaned = raw.replace(/^\uFEFF/, "").replace(/\r\n?/g, "\n").trim();
    // Accept one fenced response, never run any code. The parser checks every line.
    const fence = cleaned.match(/^`{3}(?:text|plain(?:text)?|traypods)?[ \t]*\n([\s\S]*?)\n`{3}$/i);
    return (fence ? fence[1] : cleaned).trim();
  }
  function parse(text) {
    const data = encoder.encode(text);
    if (data.length > 4096) return errors[1];
    const address = engine.input();
    new Uint8Array(engine.memory.buffer, address, data.length).set(data);
    const issue = engine.parse(data.length);
    if (!issue) return "";
    const line = issue >>> 8;
    return (line ? "Строка " + line + ". " : "") + (errors[issue & 255] || "Проверьте формат.");
  }
  function describe(text, sample) {
    const lines = text.split("\n").map(s => s.trim()).filter(Boolean);
    const paints = lines.filter(s => s.startsWith("color ")).map(s => {
      const [, hex, , , , ...rest] = s.split(/ +/);
      return {hex: "#" + hex.replace(/^#/, ""), label: rest.join(" "), line:s};
    });
    return {
      name: lines.find(s => s.startsWith("name ")).slice(5).trim(),
      alias: (lines.find(s => s.startsWith("local ")) || "").slice(6).trim(),
      common: lines.filter(s => !s.startsWith("local ")).join("\n"),
      parts: lines.filter(s => !/^(color|local) /.test(s)),
      paints, sample, text
    };
  }
  function draw(ms) {
    if (!engine || !active) return;
    const paper = studio.dataset.paper === "dark" ? 0x202126 : 0xfbfbfd;
    const address = original ? engine.vault_frame(ms, paper) : engine.frame(selected, ms, paper);
    if (!address) return;
    const rgba = new Uint8ClampedArray(engine.memory.buffer, address, 216*216*4);
    context.putImageData(new ImageData(rgba, 216, 216), 0, 0);
    turn.value = String(ms);
    turn.setAttribute("aria-valuetext", Math.round(ms / 54) + "% поворота");
  }
  function animate(restart = false) {
    cancelAnimationFrame(frameId);
    if (!visible || document.hidden || !active) return;
    if (motion.matches || (still && !restart)) {
      draw(restart ? (original ? 5400 : 3200) : Number(turn.value));
      return;
    }
    const start = performance.now();
    let last = 0;
    const tick = now => {
      const time = Math.min(5400, Math.max(0, Math.round(now - start)));
      if (now - last >= 31 || time >= 5400) {
        draw(time);
        last = now;
      }
      if (time < 5400) frameId = requestAnimationFrame(tick);
      else still = true;
    };
    frameId = requestAnimationFrame(tick);
  }
  function color(index, restart) {
    selected = index;
    [...colors.children].forEach((b,i) => b.setAttribute("aria-pressed", String(i === index)));
    $("#paint-caption").textContent = active.paints[index].label;
    draw(restart ? 480 : Number(turn.value));
    if (form === "save") prepareDownload();
  }
  function setView(showOriginal) {
    original = showOriginal && active.sample === vault;
    const title = original ? "Vault White" : active.name;
    preview.setAttribute("aria-label", "Поворот модели " + title);
    $("#sample-title").textContent = $("#sample-title").title = title;
    $("#vault-caption").hidden = !original;
    $("#paint-caption").hidden = colors.hidden = original;
    for (const button of vaultModes) {
      button.setAttribute("aria-pressed", String(button.dataset.vault === (original ? "original" : "template")));
    }
  }
  for (const button of vaultModes) button.addEventListener("click", () => {
    setView(button.dataset.vault === "original");
    draw(Number(turn.value));
  });
  function present(model) {
    active = model;
    colors.replaceChildren();
    $("#vault-mode").hidden = model.sample !== vault;
    $("#sample-tag").hidden = model.sample === vault;
    $("#sample-tag").textContent = model.sample ? "Пример" : "Ваша модель";
    setView(model.sample === vault);
    $("#sample-picker").hidden = !model.sample;
    $("#sample-info").textContent = model.paints.length === 1 ? "Файл содержит одну расцветку." : "Выберите цвет, который будет показан первым.";
    $("#local-note").textContent=localHelp;
    $("#sample-info").hidden = model.sample;
    model.paints.forEach((paint,i) => {
      const b = document.createElement("button"), dot = document.createElement("span");
      b.type = "button";
      b.title = paint.label;
      b.setAttribute("aria-label", paint.label);
      dot.style.setProperty("--paint",paint.hex);
      b.append(dot);
      b.addEventListener("click", () => color(i,false));
      colors.append(b);
    });
    still = false;
    color(0,true);
    animate(true);
  }
  function turnTo(t) {
    still = true;
    cancelAnimationFrame(frameId);
    draw(Math.max(0, Math.min(5400, t)));
  }
  turn.addEventListener("input", () => turnTo(Number(turn.value)));
  preview.addEventListener("pointerdown", e => {
    if (!active) return;
    pointer = [e.clientX,Number(turn.value)];
    preview.setPointerCapture(e.pointerId);
    turnTo(pointer[1]);
  });
  preview.addEventListener("pointermove", e => {
    if (pointer && preview.hasPointerCapture(e.pointerId)) {
      turnTo(pointer[1] - (e.clientX-pointer[0]) * 3600 / preview.clientWidth);
    }
  });
  preview.addEventListener("lostpointercapture", () => {pointer=null});
  $("#turn-reset").addEventListener("click", () => {still=false;animate(true)});
  for (const btn of all("button[data-paper]")) btn.addEventListener("click", () => {
    studio.dataset.paper = btn.dataset.paper;
    all("button[data-paper]").forEach(b => b.setAttribute("aria-pressed",String(b===btn)));
    draw(Number(turn.value));
  });
  let indexLoaded = false;
  let liveTemplates = [];
  const templates = new Map();
  let fromCatalog = "";
  async function showCatalog() {
    if (indexLoaded) return;
    indexLoaded = true;
    try {
      const r = await fetch("./models/index.json");
      if (!r.ok) return;
      const index = await r.json();
      addTemplates(index);
      addTemplates(liveTemplates);
    } catch { /* The offline prompt and local files still work. */ }
  }
  function addTemplates(index) {
    const known = $("#known");
    for (const item of index) {
      if (!/^[a-z0-9]+(?:-[a-z0-9]+)*\.traypods$/.test(item.file)) continue;
      const existing = templates.get(item.file);
      if (existing) {
        if (item.text) {
          existing.item = item;
          existing.button.textContent = item.name;
        }
        continue;
      }
      const button = document.createElement("button");
      const state = { item, button };
      templates.set(item.file, state);
      button.textContent = item.name;
      button.type = "button";
      button.setAttribute("aria-pressed","false");
      button.addEventListener("click", async () => {
        if (code.value.trim() && code.value.trim() !== fromCatalog &&
            !window.confirm("Открыть модель из каталога вместо текущего кода? Если хотите сохранить правки, сначала скачайте файл.")) return;
        const revision = ++sceneToken;
        const existing = code.value;
        try {
          let raw = state.item.text;
          if (!raw) {
            const response = await fetch("./models/" + item.file + (item.version ? "?v=" + encodeURIComponent(item.version) : ""));
            if (!response.ok) throw Error();
            raw = await response.text();
          }
          if (revision !== sceneToken || existing !== code.value) return;
          clearTimeout(delayed);
          local.value = hadLocal = "";
          fromCatalog = tidy(raw);
          code.value = fromCatalog;
          $("#pasted").hidden = true;
          showForm("check");
          checkCode();
          if (!valid) return;
          showForm("save");
          for (const entry of known.children) entry.setAttribute("aria-pressed", String(entry === button));
          $("#sample-tag").textContent = "Из каталога";
          if (item.file === "defender-aurora-s30.traypods") {
            $("#local-note").textContent = "Для подключения через кабель укажите точное имя выхода из меню TrayPods. Этот рисунок будет обозначать всё, что подключено к разъёму.";
          }
        } catch {
          $("#maker-error").textContent = "Не удалось открыть модель. Попробуйте загрузить файл ещё раз.";
        }
      });
      known.append(button);
    }
    $("#catalog").hidden = !known.children.length;
  }
  async function syncCatalogue() {
    try {
      const module = await loadRenderer();
      const images = new Map(all('.lineup img').map((img) => [img.parentElement.hash.slice(1), img]));
      const worker = new Worker('./catalog/live.js?v=030');
      worker.onerror = () => worker.terminate();
      worker.onmessage = ({ data }) => {
        worker.terminate();
        if (!data) return;
        liveTemplates = data.templates;
        if (indexLoaded) addTemplates(liveTemplates);
        if (!data.rows.length) return;
        const count = (n, forms) => {
          const plural = new Intl.PluralRules('ru').select(n);
          return n + ' ' + forms[plural === 'one' ? 0 : plural === 'few' ? 1 : 2];
        };
        $('#catalog-count').textContent = count(data.models, ['модель','модели','моделей']) +
          ' и ' + count(data.colors, ['расцветка','расцветки','расцветок']);
        for (const row of data.rows) {
          if (!row.preview || !images.has(row.id)) continue;
          const canvas = document.createElement('canvas');
          canvas.width = canvas.height = 360;
          canvas.getContext('2d').putImageData(new ImageData(row.preview, 360, 360), 0, 0);
          images.get(row.id).src = canvas.toDataURL('image/webp', 0.94);
        }
      };
      worker.postMessage({ module, previews: [...images.keys()] });
    } catch { /* The snapshot needs no live connection. */ }
  }
  if ('IntersectionObserver' in window) {
    const nearby = new IntersectionObserver(([entry]) => {
      if (!entry.isIntersecting) return;
      nearby.disconnect();
      syncCatalogue();
    }, { rootMargin: '280px' });
    nearby.observe($('.collection'));
  } else syncCatalogue();
  function loadExample(key) {
    if (!sampleCache.has(key)) {
      sampleCache.set(key, fetch("./app/examples/" + key + ".traypods?v=021").then(r => {
        if (!r.ok) throw Error();
        return r.text();
      }).then(tidy).catch(error => {
        sampleCache.delete(key);
        throw error;
      }));
    }
    return sampleCache.get(key);
  }
  async function openExample(key) {
    if (!engine || !catalog.has(key)) return;
    const id = ++sceneToken;
    try {
      const text = await loadExample(key);
      if (id !== sceneToken || code.value.trim()) return;
      if (parse(text)) throw Error();
      present(describe(text,key));
    } catch {
      if (id===sceneToken) $("#maker-error").textContent = "Не удалось открыть пример. Попробуйте другую модель.";
    }
  }
  function fail(text) {
    $("#maker-error").textContent = text;
    $("#sample-tag").textContent = "Предпросмотр недоступен";
  }
  async function initialize() {
    loadPrompt();
    if (engine) return;
    if (!pending) {
      pending = loadRenderer().then(module => WebAssembly.instantiate(module, {})).then(instance => {
        context = preview.getContext("2d", {alpha:false});
        engine = instance.exports;
        showCatalog();
        if (code.value.trim()) checkCode();
        else openExample(example.value);
      }).catch(() => {
        pending = null;
        fail("Для проверки модели нужен браузер с поддержкой WebAssembly. Проверьте загрузку страницы или откройте инструкцию на GitHub.");
      });
    }
    return pending;
  }
  example.addEventListener("change", () => openExample(example.value));
  for (const link of all(".vault-link, #vault-intro a")) link.addEventListener("click", () => {
    showForm("ask");
    if (!code.value.trim() && example.value !== vault) {
      example.value = vault;
      openExample(vault);
    } else if (active?.sample === vault) {
      setView(true);
      draw(Number(turn.value));
    }
  });
  function editExample(text, paint) {
    clearTimeout(delayed);
    code.value = text;
    $("#pasted").hidden = true;
    showForm("check");
    checkCode();
    if (valid && paint) color(paint,false);
  }
  product.addEventListener("keydown", event => {
    if (event.key !== "Enter" || event.isComposing || active?.sample !== vault || shade.value.trim()) return;
    event.preventDefault();
    $("#use-vault").click();
  });
  $("#use-vault").addEventListener("click", async () => {
    const name = product.value.trim();
    if (!name || /vault white/i.test(name)) {
      product.setCustomValidity(name ? "У Vault White уже есть карточка. Введите название своих наушников." : "Введите название своих наушников.");
      product.reportValidity();
      return;
    }
    const existing = code.value;
    if (existing.trim() && !window.confirm("Заменить текущий код примером Vault White? Чтобы сохранить правки, сначала скачайте файл.")) return;
    await initialize();
    if (!engine || form !== "ask" || existing !== code.value) return;
    const id = ++sceneToken;
    try {
      const raw = await loadExample(vault);
      if (id !== sceneToken || form !== "ask" || existing !== code.value || name !== product.value.trim()) return;
      const text = raw.replace(/^name .+$/m, () => "name " + name);
      if (parse(text)) {
        if (active) parse(active.text);
        product.setCustomValidity("Укажите точную марку и модель, например HyperX Cloud II. Допустимо от 3 до 80 знаков.");
        product.reportValidity();
        return;
      }
      editExample(text, active?.sample === vault ? selected : 0);
      $("#to-save").focus({preventScroll:true});
    } catch {
      if (id === sceneToken) $("#maker-error").textContent = "Не удалось открыть пример Vault White. Попробуйте ещё раз.";
    }
  });
  $("#see-code").addEventListener("click", () => {
    if (!active?.sample || code.value.trim()) return;
    const template = active.sample === vault;
    editExample(active.text, selected);
    if (template) {
      const start = code.value.indexOf("name ") + 5;
      code.setSelectionRange(start, start + active.name.length);
      message(status,"Вместо «Мои наушники» впишите название своей модели. Форму и цвет можно изменить.","ok");
    }
    code.focus();
  });
  const instructions = "Вставьте блок от строки «traypods 1» до последней детали. Проверка проходит на этом устройстве.";
  function lock() {
    valid = false;
    publicText = downloadText = "";
    stepSave.disabled = $("#get-model").disabled = $("#to-save").disabled = true;
    $("#share").open = false;
    consent.checked = false;
    $("#submit-model").disabled = true;
    $("#public-code").value = "";
    $("#share-note").textContent = "";
    $("#copy-fix").hidden = true;
    $("#copy-fix").textContent = fixLabel;
    for(const b of $("#known").children) b.setAttribute("aria-pressed","false");
  }
  let hadLocal = "";
  function checkCode() {
    lock();
    ++sceneToken;
    $("#maker-error").textContent = "";
    if (!engine) {initialize();return;}
    const text = tidy(code.value);
    if (!text) {
      message(status,instructions);
      local.value = hadLocal = "";
      openExample(example.value);
      return;
    }
    const error = parse(text);
    if (error) {
      message(status,error,"invalid");
      $("#copy-fix").hidden = false;
      if (active) {
        parse(active.text);
        $("#sample-tag").textContent = active.sample ? "Пример" : "Предыдущая версия";
      }
      return;
    }
    const model = describe(text,false);
    if (model.alias !== hadLocal || active?.name !== model.name) local.value = model.alias;
    hadLocal = model.alias;
    present(model);
    valid = true;
    stepSave.disabled = $("#to-save").disabled = false;
    message(status,"Модель готова. Выберите цвет на карточке и перейдите к установке.","ok");
  }
  let delayed;
  code.addEventListener("input", () => {
    lock();
    $("#pasted").hidden = true;
    clearTimeout(delayed);
    delayed = setTimeout(checkCode,155);
  });
  $("#copy-fix").addEventListener("click",async()=>{
    const text = "Исправь только исходный файл модели TrayPods. Проверка вернула ошибку. " +
      status.textContent + " Верни один полный блок text по прежней спецификации traypods 1. Без дополнительных команд и файлов.";
    if (await copy(text)) $("#maker-error").textContent = "";
    else $("#maker-error").textContent = "Скопируйте текст ошибки и отправьте его нейросети.";
    if (!$("#maker-error").textContent) $("#copy-fix").textContent = "Просьба скопирована";
  });
  $("#from-file").addEventListener("click",()=>$("#import").click());
  $("#import").addEventListener("change",async e => {
    const file = e.target.files[0];
    if (!file) return;
    e.target.value = "";
    clearTimeout(delayed);
    lock();
    try {
      if (file.size>4096) throw Error(errors[1]);
      code.value = new TextDecoder("utf-8",{fatal:true}).decode(await file.arrayBuffer());
      $("#pasted").hidden = true;
      checkCode();
    } catch (err) {
      message(status,file.size>4096 ? errors[1] : errors[13],"invalid");
    }
  });
  $("#to-save").addEventListener("click", () => showForm("save"));
  function prepareDownload() {
    if (!valid || !active || active.sample) return;
    const lines = active.parts.slice();
    const after = lines.findIndex(s => !/^(traypods|name|match) /.test(s));
    const ordered=[active.paints[selected], ...active.paints.filter((_,i)=>i!==selected)];
    lines.splice(after<0 ? lines.length : after,0,...ordered.map(c=>c.line));
    // Only parsed common lines can be shared. No local binding, paths or form data.
    const publicLines = active.common.split("\n");
    const personal = local.value.trim();
    const publicDoc = publicLines.join("\n");
    const personalDoc = lines.join("\n") + (personal ? "\nlocal "+personal : "");
    const error = parse(personalDoc);
    parse(active.text); // restore the original palette order in the interactive preview
    $("#get-model").disabled = !!error;
    if (publicText !== publicDoc) {
      consent.checked = false;
      $("#submit-model").disabled = true;
    }
    publicText = publicDoc;
    $("#public-code").value = publicDoc;
    if (error) {
      downloadText = "";
      message($("#size-info"),error.includes("4096") ? errors[1] : "Проверьте имя выхода. Используйте 3–80 знаков без служебных символов или оставьте поле пустым.","invalid");
      return;
    }
    downloadText = personalDoc;
    const size = encoder.encode(downloadText).length;
    const slug=active.name.toLowerCase().replace(/[^\p{L}\p{N}]+/gu,"-").replace(/^-|-$/g,"").slice(0,70);
    fileName="traypods-"+(slug || "device")+".traypods";
    message($("#size-info"),fileName + " · " + size + " Б · " + active.paints[selected].label);
  }
  local.addEventListener("input", prepareDownload);
  $("#get-model").addEventListener("click", () => {
    prepareDownload();
    if (!downloadText || !valid) return;
    const url=URL.createObjectURL(new Blob([downloadText],{type:"application/octet-stream"}));
    const a=document.createElement("a");
    a.href=url;
    a.download=fileName;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(()=>URL.revokeObjectURL(url),30000);
  });
  consent.addEventListener("change", () => {
    $("#submit-model").disabled = !(valid && publicText && consent.checked);
  });
  $("#copy-public").addEventListener("click", async () => {
    if (!valid || !publicText) return;
    $("#share-note").textContent = await copy(publicText,$("#public-code"))
      ? "Код скопирован." : "Текст выделен. Скопируйте вручную.";
  });
  $("#submit-model").addEventListener("click", async () => {
    if (!consent.checked || !publicText || !valid || !active) return;
    const target = new URL(repo+"/issues/new");
    target.searchParams.set("title","Модель · "+active.name);
    const head = "Предлагаю добавить в каталог модель "+active.name+".\n\n"+
      "Разрешаю распространение этого описания по лицензии MIT.\n\n";
    const tail="\n\nПроверка в TrayPods и ссылки на расцветки (дополню перед отправкой)\n";
    target.searchParams.set("body",head+"```text\n"+publicText+"\n```"+tail);
    if (target.href.length > 6500) {
      target.searchParams.set("body",head+"[Вставьте сюда код модели из поля на сайте]"+tail);
      $("#share-note").textContent = "Модель длинная. Скопируйте код кнопкой ниже и вставьте в заявку вручную.";
    } else {
      $("#share-note").textContent = "Откроется черновик. На GitHub проверьте текст и нажмите Create. Если код не перенёсся, скопируйте его отсюда.";
    }
    window.open(target.href,"_blank","noopener,noreferrer");
  });
  $(".workbench").removeAttribute("inert");
  if ("IntersectionObserver" in window) {
    new IntersectionObserver(entries=>{
      for (const entry of entries) {
        if (entry.target===section && entry.isIntersecting) initialize();
      }
    },{rootMargin:"500px"}).observe(section);
    new IntersectionObserver(([entry])=>{
      visible=entry.isIntersecting;
      animate();
    }).observe(preview);
  } else {
    visible = true;
    initialize();
  }
  document.addEventListener("visibilitychange",()=>animate());
  if (motion.addEventListener) motion.addEventListener("change",()=>animate());
})();
