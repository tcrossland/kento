// The page: it opens a picture, keeps the settings the controls edit, and asks the worker (worker.js) to trace,
// draw and score. A newer run supersedes one still going by replacing the worker, which is started again from the
// module compiled once. Every number that reaches a binding is checked here first: wasm-bindgen wraps a number
// into a u32 modulo 2^32, so a check in kento would come too late.

const MOST_FILE = 512 * 1024 * 1024; // kento refuses an original over this, and reads no further
const MOST_SETTINGS = 1 << 20; // kento's settings::MOST_SETTINGS_FILE: a settings file over it is refused unread
const LONGEST = 1600; // the frame's longest side: a change then traces in about 0.3 s and scores in 1.5 s
const WAIT = 250; // ms after the last change before a run starts
// video sites whose pages hold no still the page can fetch: Vimeo's need its API, and a YouTube address that names
// no video has none
const VIDEO_SITES = ["vimeo.com", "youtube.com", "youtu.be", "youtube-nocookie.com"];
const $ = (id) => document.getElementById(id);

let module; // kento's module, compiled once
let worker;
let next = 0; // the last request's id
let running = null; // the id of the run going, if any
let latest = null; // the id of the last run started: what the panes show
const waiting = new Map(); // requests other than runs, sent again if the worker is replaced
let original = null; // the picture's bytes
let name = "picture.jpg";
let settings = null;
let trace = null;
let scores = null;
let pinned = null; // { trace, scores }
let drawn = null; // { run, size }: the run that made the trace in hand, and the size its after pane is drawn at
const hidden = new Set(); // the names of the layers the after pane leaves out, kept from one trace to the next
let held = null; // { key, line, over }: what turning the line off took away, put back when it is turned on again
let opened = null; // the frame the picture opened at: the largest it is traced at, and the shape every frame keeps
let base = null; // what the frame's control scales from, taken at its first move after any other edit
let timer;
let began = 0;
let crashes = 0; // since the last request that finished: a worker that can't start isn't started for ever
let stopped = false; // given up on until a picture is opened again
let coarser = ""; // what the budget's search found, said beside the size
let checking = null; // { id, file, text }: a settings file kento is checking, taken once it passes

/** A whole number from least to most, or an error naming it: a binding never sees one out of range. */
function whole(value, least, most, what) {
  if (!Number.isInteger(value) || value < least || value > most) {
    throw new Error(`${what} must be a whole number from ${least} to ${most}, not ${value}`);
  }
  return value;
}

function say(text, refused = false) {
  $("status").textContent = text;
  $("status").classList.toggle("refused", refused);
}

/** Says how opening a picture went, beside the controls that open one; nothing hides it when there's no news. */
let showing = 0; // the timer that puts the last message in place
function opening(text, refused = false) {
  const line = $("open-status");
  // emptied first, so the same message given again still shows a change and is read out again; a message given
  // before this one and not yet in place is dropped
  clearTimeout(showing);
  line.textContent = "";
  line.hidden = text === "";
  line.classList.toggle("refused", refused);
  if (text !== "") showing = setTimeout(() => (line.textContent = text), 60);
}

function start() {
  worker?.terminate();
  worker = new Worker("worker.js", { type: "module" });
  worker.onmessage = ({ data }) => received(data);
  worker.onerror = (event) => say(`kento couldn't start: ${event.message}`, true);
  worker.postMessage({ type: "init", module });
  if (original) worker.postMessage({ type: "open", bytes: original });
  for (const message of waiting.values()) worker.postMessage(message);
}

function ask(message) {
  if (stopped) return null;
  const id = ++next;
  waiting.set(id, { ...message, id });
  worker.postMessage({ ...message, id });
  return id;
}

/** Draws a picture the worker made on a canvas at its own size. */
function paint(canvas, { width, height, data }) {
  canvas.width = width;
  canvas.height = height;
  canvas.style.aspectRatio = `${width} / ${height}`;
  canvas.getContext("2d").putImageData(new ImageData(data, width, height), 0, 0);
}

function clear(canvas) {
  canvas.getContext("2d").clearRect(0, 0, canvas.width, canvas.height);
}

const seconds = () => `${((performance.now() - began) / 1000).toFixed(1)} s`;

function received(message) {
  if (message.type === "crash") {
    // the instance is unusable after a trap: start afresh, without the request that trapped
    waiting.delete(message.id);
    running = null;
    if (++crashes > 2) {
      worker.terminate();
      stopped = true;
      say(`kento couldn't start (${message.message}). Open the picture again, or reload the page, to try again.`, true);
      return;
    }
    start();
    say(`kento stopped (${message.message}); it has been started again.`, true);
    return;
  }
  if (["before", "after", "scores", "compare"].includes(message.type) && message.id !== latest) return;
  if (message.type === "drawn") {
    // a redraw of a trace a newer run has replaced would paint over that run's
    waiting.delete(message.id);
    if (message.run !== latest) return;
  }
  switch (message.type) {
    case "before":
      paint($("before"), message.picture);
      $("wipe").style.aspectRatio = `${message.picture.width} / ${message.picture.height}`;
      break;
    case "after": {
      if (message.picture) paint($("after"), message.picture);
      else clear($("after"));
      trace = message.trace;
      drawn = { run: message.id, size: message.size };
      layered();
      // a switch moved while this trace was made: its redraw, of the trace before, was dropped
      if (message.hidden.length !== hidden.size || message.hidden.some((name) => !hidden.has(name))) redraw();
      scores = null; // until this trace's arrive, so a pin never pairs it with the last one's
      $("pin").disabled = true;
      $("get-svg").disabled = false;
      $("get-settings").disabled = false;
      // the search starts from the settings' own coarseness (finest 1), so a budget only ever makes a trace coarser:
      // one the settings already fit is left as it is, and only the settings make it finer
      coarser =
        message.by === null
          ? ""
          : message.by === 1
            ? ", within the budget as it is: a budget only makes a trace coarser, so for more detail raise Detail"
            : `, ${message.by} times as coarse to fit the budget`;
      $("bytes-out").textContent = `${trace.length.toLocaleString("en-GB")} bytes${coarser}`;
      say(`Traced in ${seconds()}: ${trace.length.toLocaleString("en-GB")} bytes of trace${coarser}. Scoring…`);
      break;
    }
    case "scores":
      paint($("diff"), message.picture);
      scores = message.scores;
      $("pin").disabled = false;
      showScores();
      say(`Traced and scored in ${seconds()}: ${trace.length.toLocaleString("en-GB")} bytes of trace${coarser}.`);
      break;
    case "compare": {
      paint($("compared"), message.picture);
      $("compared").hidden = false;
      const share = (message.share * 100).toFixed(message.share < 0.01 ? 2 : 1);
      $("pin-caption").innerHTML = "";
      const strong = document.createElement("strong");
      strong.textContent = `${share}%`;
      $("pin-caption").append(strong, ` of the pixels changed since the pin (${message.changed.toLocaleString("en-GB")}), marked in red.`);
      break;
    }
    case "drawn":
      if (message.picture) paint($("after"), message.picture);
      else clear($("after"));
      break;
    case "survey":
      waiting.delete(message.id);
      takeInks(message.colours);
      break;
    case "stages":
      waiting.delete(message.id);
      showStages(message.pictures);
      break;
    case "svg":
      waiting.delete(message.id);
      save(message.bytes, "trace.svg", "image/svg+xml");
      break;
    case "checked":
      waiting.delete(message.id);
      if (checking?.id === message.id) given(checking);
      break;
    case "refused":
      waiting.delete(message.id);
      if (message.id === running) running = null;
      if (checking?.id === message.id) {
        checking = null;
        opening(message.message, true); // kento's own, which starts "settings:"
        break;
      }
      say(message.message, true);
      break;
    case "done":
      crashes = 0;
      waiting.delete(message.id);
      if (message.id === running) running = null;
      break;
  }
}

/** Runs the trace with the settings as they are, a moment after the last change. */
function change() {
  clearTimeout(timer);
  timer = setTimeout(run, WAIT);
}

function run() {
  if (!original || !settings || stopped) return;
  if (settings.inks.length < 2) {
    say("Choose at least two inks: the paper and one more.", true);
    return;
  }
  let budget = null;
  try {
    whole(settings.frame[0], 1, 16384, "The frame's width");
    whole(settings.frame[1], 1, 16384, "The frame's height");
    if ($("budgeted").checked) budget = whole(Number($("budget").value), 1, 1e9, "The budget");
  } catch (error) {
    say(error.message, true);
    return;
  }
  if (running !== null) start(); // the run going is superseded
  began = performance.now();
  running = ++next;
  latest = running;
  worker.postMessage({ type: "run", id: running, settings, budget, pinned: pinned?.trace ?? null, hidden: [...hidden] });
  say("Tracing…");
  command();
  if ($("stages").open) stages();
}

/** Asks for a first palette of the picture's colours, as many as the count says. */
function suggest() {
  let colours;
  try {
    colours = whole(Number($("ink-count").value), 2, 16, "The number of inks");
  } catch (error) {
    say(error.message, true);
    return;
  }
  const [w, h] = settings.frame;
  const width = Math.min(400, w);
  const height = Math.max(1, Math.round((width * h) / w));
  ask({ type: "survey", settings: { version: 1, frame: settings.frame, ...(settings.rectify ? { rectify: settings.rectify } : {}) }, colours, width, height });
  say("Choosing inks…");
}

/** Takes the surveyed colours as the inks, the most common first, as the paper. */
function takeInks(colours) {
  const inks = [...colours].sort((a, b) => b.pixels - a.pixels).map((c) => c.colour.toUpperCase());
  if (inks.length < 2) {
    say("The picture has fewer than two colours to trace.", true);
    return;
  }
  base = null;
  settings.inks = inks;
  settings.names = inks.map((_, i) => (i === 0 ? "paper" : `ink-${i}`));
  // keep the indices other settings give to inks within the new count
  if (settings.spray) {
    settings.spray.over = settings.spray.over.filter((i) => i < inks.length);
    if (settings.spray.over.length === 0) settings.spray.over = [0];
  }
  if (settings.blocks.only) {
    settings.blocks.only = settings.blocks.only.filter((o) => o.ink < inks.length);
    if (settings.blocks.only.length === 0) delete settings.blocks.only;
  }
  $("ink-count").value = inks.length;
  swatches();
  run();
}

function swatches() {
  $("swatches").replaceChildren(
    ...settings.inks.map((ink, i) => {
      const label = document.createElement("label");
      const input = document.createElement("input");
      input.type = "color";
      input.id = `ink-${i}`;
      input.value = ink.toLowerCase();
      input.addEventListener("input", () => {
        settings.inks[i] = input.value.toUpperCase();
        change();
      });
      label.append(input, settings.names[i]);
      return label;
    }),
  );
}

const windows = [0, 3, 5, 7, 9];
// a line for a picture whose settings have none: the Great Wave's key, line and curves, the key at the frame's size
const LINE = { smooth: 3, window: 9, threshold: 8, tolerance: 0.9, min_area: 4 };

/** The ink of least relative luminance, or black when there are no inks yet. */
function darkest(inks) {
  const linear = (c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
  const luminance = (hex) => {
    const [r, g, b] = [1, 3, 5].map((i) => linear(parseInt(hex.slice(i, i + 2), 16) / 255));
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  };
  return inks.length === 0 ? "#000000" : inks.reduce((a, b) => (luminance(b) < luminance(a) ? b : a));
}

/** Sets the controls from the settings. */
function controls() {
  const { blocks, curves, frame } = settings;
  if (settings.inks.length > 0) $("ink-count").value = settings.inks.length; // a new picture keeps the count asked
  // the frame runs to the size the picture opened at, in steps of 10 that land on it
  const longest = Math.max(...opened);
  $("frame").min = longest - 10 * Math.floor((longest - Math.min(100, longest)) / 10);
  $("frame").max = longest;
  $("frame").value = Math.max(...frame);
  swatches();
  $("detail").max = Math.min(800, frame[0]);
  $("detail").value = blocks.width;
  $("median").value = Math.max(0, windows.indexOf(blocks.median));
  $("mode").value = Math.max(0, windows.indexOf(blocks.mode));
  $("tolerance").value = curves.tolerance;
  $("min-area").value = curves.min_area;
  const { key, line, spray } = settings;
  $("lined").checked = Boolean(line);
  $("key-size").min = Math.min(100, frame[0]);
  $("key-size").max = frame[0];
  $("key-size").value = key ? key.width : frame[0];
  $("key-smooth").value = key ? Math.max(0, windows.indexOf(key.smooth ?? 0)) : windows.indexOf(LINE.smooth);
  $("key-window").value = key ? key.window : LINE.window;
  $("line-threshold").value = line ? line.threshold : LINE.threshold;
  // the key's controls work while a line or a spray needs the key; the line's only while there is a line
  for (const id of ["key-size", "key-smooth", "key-window"]) $(id).disabled = !key;
  $("line-threshold").disabled = !line;
  $("spray-controls").hidden = !spray;
  if (spray) $("spray-threshold").value = spray.threshold;
  outputs();
}

function outputs() {
  const { blocks, curves } = settings;
  $("frame-out").textContent = settings.frame.join(" × ");
  $("detail-out").textContent = `${blocks.width} × ${blocks.height}`;
  $("median-out").textContent = blocks.median === 0 ? "none" : `${blocks.median} px`;
  $("mode-out").textContent = blocks.mode === 0 ? "none" : `${blocks.mode} px`;
  $("tolerance-out").textContent = `${Number(curves.tolerance).toFixed(1)} px`;
  $("min-area-out").textContent = `${curves.min_area} px²`;
  const { key, line, spray } = settings;
  $("key-size-out").textContent = key ? `${key.width} × ${key.height}` : "";
  $("key-smooth-out").textContent = !key ? "" : (key.smooth ?? 0) === 0 ? "none" : `${key.smooth} px`;
  $("key-window-out").textContent = key ? `${key.window} px` : "";
  $("line-threshold-out").textContent = line ? `${line.threshold}%` : "";
  $("spray-threshold-out").textContent = spray ? `${spray.threshold}%` : "";
}

function edited(id, apply) {
  $(id).addEventListener("input", () => {
    if (!settings) return;
    base = null;
    apply(Number($(id).value));
    outputs();
    change();
  });
}

edited("detail", (v) => {
  settings.blocks.width = v;
  settings.blocks.height = Math.max(1, Math.round((v * settings.frame[1]) / settings.frame[0]));
});
/** The frame with its longest side `longest`, in the shape the picture opened at. */
function frameAt(longest) {
  const scale = longest / Math.max(...opened);
  return opened.map((side) => Math.max(1, Math.round(side * scale)));
}

/** What the frame's control scales: the sizes and boxes set in the frame's pixels, as they are now. */
function snapshot() {
  const keys = [settings.key, held?.key].filter(Boolean);
  return {
    frame: [...settings.frame],
    blocks: [settings.blocks.width, settings.blocks.height],
    keys: new Map(keys.map((key) => [key, [key.width, key.height]])),
    only: structuredClone(settings.blocks.only ?? null),
    focus: structuredClone(settings.curves.focus?.boxes ?? null),
  };
}

/**
 * Sets the frame, and scales from `base` what is set in its pixels, so each keeps its share of the picture: the
 * blocks, the key (the one held while the line is off too) and the boxes. A tolerance or an area is in the blocks'
 * or the key's pixels, so it stays as it is.
 */
function reframed(frame) {
  const [width, height] = frame;
  const across = width / base.frame[0];
  const down = height / base.frame[1];
  // each side scaled as the frame's is, so the frame it was taken at gives it back exactly; one held to its most
  // takes its height from the frame's shape, as Detail's control gives it
  const scaled = (target, [w, h], most) => {
    const wide = Math.max(1, Math.round(w * across));
    target.width = Math.min(wide, most);
    target.height = wide > most ? Math.max(1, Math.round((most * height) / width)) : Math.max(1, Math.round(h * down));
  };
  settings.frame = frame;
  scaled(settings.blocks, base.blocks, Math.min(800, width));
  for (const [key, was] of base.keys) scaled(key, was, width);
  const boxes = (list) => list.map(([x0, y0, x1, y1]) => [x0 * across, y0 * down, x1 * across, y1 * down]);
  if (base.only) settings.blocks.only = base.only.map((o) => ({ ...o, boxes: boxes(o.boxes) }));
  if (base.focus) settings.curves.focus.boxes = boxes(base.focus);
}

$("frame").addEventListener("input", () => {
  if (!settings) return;
  base ??= snapshot();
  reframed(frameAt(Number($("frame").value)));
  controls();
  change();
});
edited("median", (v) => (settings.blocks.median = windows[v]));
edited("mode", (v) => (settings.blocks.mode = windows[v]));
edited("tolerance", (v) => (settings.curves.tolerance = v));
edited("min-area", (v) => (settings.curves.min_area = v));
edited("key-size", (v) => {
  if (!settings.key) return;
  settings.key.width = v;
  settings.key.height = Math.max(1, Math.round((v * settings.frame[1]) / settings.frame[0]));
});
edited("key-smooth", (v) => settings.key && (settings.key.smooth = windows[v]));
edited("key-window", (v) => settings.key && (settings.key.window = v));
edited("line-threshold", (v) => settings.line && (settings.line.threshold = v));
edited("spray-threshold", (v) => settings.spray && (settings.spray.threshold = v));
$("lined").addEventListener("change", () => {
  if (!settings) return;
  base = null;
  if ($("lined").checked) {
    const [width, height] = settings.frame;
    const back = held ?? {
      key: { width, height, smooth: LINE.smooth, window: LINE.window },
      line: { threshold: LINE.threshold },
      over: { fill: darkest(settings.inks), tolerance: LINE.tolerance, min_area: LINE.min_area },
    };
    settings.key ??= back.key; // a spray's key stays as it is
    settings.line = back.line;
    if (back.over) settings.curves.line = back.over;
  } else {
    held = { key: settings.key, line: settings.line, over: settings.curves.line };
    delete settings.line;
    delete settings.curves.line;
    if (!settings.spray) delete settings.key;
  }
  controls();
  change();
});
$("ink-count").addEventListener("change", () => settings && suggest());
$("suggest").addEventListener("click", () => settings && suggest());
$("budgeted").addEventListener("change", () => {
  $("budget").disabled = !$("budgeted").checked;
  change();
});
$("budget").addEventListener("input", change);
$("settings").addEventListener("submit", (event) => event.preventDefault());
$("wiper").addEventListener("input", () => $("wipe").style.setProperty("--cut", `${$("wiper").value}%`));

const labels = [
  ["colour", "Colour", (s) => s.colour, 2],
  ["structure", "Structure", (s) => s.structure, 3],
  ["accents", "Accents", (s) => s.accents, 2],
  ["focus-colour", "Focus colour", (s) => s.focus?.colour, 2],
  ["focus-structure", "Focus structure", (s) => s.focus?.structure, 3],
  ["line-kept", "Line kept", (s) => s.line?.kept, 2, true],
  ["line-stray", "Line astray", (s) => s.line?.stray, 2],
];

function showScores() {
  $("scores").replaceChildren(
    ...labels
      .filter(([, , get]) => get(scores) !== undefined)
      .map(([key, label, get, places, higher]) => {
        const div = document.createElement("div");
        div.className = "score";
        div.id = `score-${key}`;
        const b = document.createElement("b");
        b.textContent = get(scores).toFixed(places);
        const span = document.createElement("span");
        span.textContent = label;
        div.append(b, span);
        const before = pinned && get(pinned.scores);
        if (before !== undefined && before !== null && before !== false) {
          const i = document.createElement("i");
          const now = Number(get(scores).toFixed(places));
          const then = Number(before.toFixed(places));
          i.textContent = `pinned ${before.toFixed(places)}`;
          if (now !== then) i.className = now < then !== Boolean(higher) ? "better" : "worse";
          div.append(i);
        }
        return div;
      }),
  );
}

$("pin").addEventListener("click", () => {
  if (!trace || !scores) return;
  pinned = { trace, scores };
  $("unpin").hidden = false;
  showScores();
  run();
});
$("unpin").addEventListener("click", () => {
  pinned = null;
  $("unpin").hidden = true;
  $("compared").hidden = true;
  $("pin-caption").textContent = "Pin a trace, then change a setting, to see what the change did.";
  showScores();
});

/** Lists the trace's layers, from the bottom up, each with a switch to hide it and a button to show it alone. */
function layered() {
  const { layers } = JSON.parse(new TextDecoder().decode(trace));
  const paper = layers[0].name;
  $("layer-list").replaceChildren(
    ...layers.map(({ name, fill }) => {
      const row = document.createElement("div");
      row.className = "layer";
      const label = document.createElement("label");
      const box = document.createElement("input");
      box.type = "checkbox";
      box.dataset.name = name;
      box.checked = !hidden.has(name);
      box.addEventListener("change", () => {
        if (box.checked) hidden.delete(name);
        else hidden.add(name);
        redraw();
      });
      const chip = document.createElement("span");
      chip.className = "chip";
      if (/^#[0-9A-Fa-f]{6}$/.test(fill)) chip.style.background = fill;
      label.append(box, chip, name);
      const alone = document.createElement("button");
      alone.type = "button";
      alone.className = "link";
      alone.textContent = "alone";
      alone.setAttribute("aria-label", `Show ${name} alone`);
      // alone over the paper, the backdrop every other layer is laid on
      alone.addEventListener("click", () => show(layers.map((l) => l.name).filter((n) => n !== name && n !== paper)));
      row.append(label, alone);
      return row;
    }),
  );
}

/** Hides the layers named, shows the rest, and draws the after pane again. */
function show(names) {
  hidden.clear();
  for (const name of names) hidden.add(name);
  for (const box of $("layer-list").querySelectorAll("input")) box.checked = !hidden.has(box.dataset.name);
  redraw();
}

/** The after pane drawn again with the layers hidden now, from the trace in hand: the trace isn't made again. */
function redraw() {
  if (!trace || !drawn) return;
  const [width, height] = drawn.size;
  ask({ type: "layers", run: drawn.run, trace, hidden: [...hidden], width, height });
}
$("show-all").addEventListener("click", () => show([]));

function stages() {
  if (original && settings) ask({ type: "stages", settings });
}
$("stages").addEventListener("toggle", () => $("stages").open && stages());

function showStages(pictures) {
  $("stage-list").replaceChildren(
    ...pictures.map((picture) => {
      const figure = document.createElement("figure");
      const canvas = document.createElement("canvas");
      paint(canvas, picture);
      const caption = document.createElement("figcaption");
      caption.textContent = picture.name;
      figure.append(canvas, caption);
      return figure;
    }),
  );
}

/** The picture's name as one shell word. */
const quoted = (word) => (/^[\w.\/-]+$/.test(word) ? word : `'${word.replaceAll("'", "'\\''")}'`);

function command() {
  const picture = quoted(name);
  $("command").textContent = $("budgeted").checked
    ? `kento pixels settings.json ${picture} -o grids && kento curves settings.json grids -o trace.json --budget ${Number($("budget").value)} && kento svg trace.json -o trace.svg`
    : `kento trace settings.json ${picture} -o trace.json && kento svg trace.json -o trace.svg`;
}

function save(content, file, type) {
  const url = URL.createObjectURL(new Blob([content], { type }));
  const a = document.createElement("a");
  a.href = url;
  a.download = file;
  a.click();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

$("get-svg").addEventListener("click", () => trace && ask({ type: "svg", trace }));
$("get-settings").addEventListener("click", () => save(`${JSON.stringify(settings, null, 2)}\n`, "settings.json", "application/json"));
$("copy").addEventListener("click", async () => {
  await navigator.clipboard.writeText($("command").textContent);
  $("copy").textContent = "Copied";
  setTimeout(() => ($("copy").textContent = "Copy the command"), 1500);
});

/** The picture's width and height, read by the browser: kento decodes the pixels itself. */
function measured(bytes) {
  return new Promise((resolve, reject) => {
    const url = URL.createObjectURL(new Blob([bytes]));
    const image = new Image();
    image.onload = () => {
      URL.revokeObjectURL(url);
      resolve([image.naturalWidth, image.naturalHeight]);
    };
    image.onerror = () => {
      URL.revokeObjectURL(url);
      reject(new Error("That isn't a picture this page can read: kento takes JPEG and PNG."));
    };
    image.src = url;
  });
}

/** The frame a picture is traced at: its own size, its longest side at most LONGEST. */
function framed([width, height]) {
  const scale = Math.min(1, LONGEST / Math.max(width, height));
  return [Math.max(1, Math.round(width * scale)), Math.max(1, Math.round(height * scale))];
}

/** Opens a picture, with the settings given, or with settings of its own and inks surveyed from it. */
async function open(bytes, file, given = null) {
  try {
    if (bytes.length > MOST_FILE) throw new Error("That picture is over 512 MiB, the most kento reads.");
    const why = unreadable(bytes.subarray(0, 12));
    if (why) throw new Error(why);
    const frame = given ? given.frame : framed(await measured(bytes));
    opening("");
    original = bytes;
    name = file;
    trace = null;
    scores = null;
    pinned = null;
    held = null;
    drawn = null;
    hidden.clear();
    $("layer-list").replaceChildren();
    opened = [...frame];
    base = null;
    $("bytes-out").textContent = "none yet";
    $("unpin").hidden = true;
    $("compared").hidden = true;
    for (const id of ["before", "after", "diff"]) clear($(id));
    $("scores").replaceChildren();
    $("pin-caption").textContent = "Pin a trace, then change a setting, to see what the change did.";
    $("stage-list").replaceChildren();
    // a new worker, so no request queued for the last picture answers for this one
    waiting.clear();
    running = null;
    crashes = 0;
    stopped = false;
    start();
    if (given) {
      settings = given;
      controls();
      run();
    } else {
      const width = Math.min(300, frame[0]);
      settings = {
        version: 1,
        frame,
        inks: [],
        names: [],
        blocks: { width, height: Math.max(1, Math.round((width * frame[1]) / frame[0])), median: 3, mode: 3 },
        curves: { grid: 2, tolerance: 1.3, min_area: 12 },
      };
      controls();
      suggest();
    }
  } catch (error) {
    opening(error.message, true);
  }
}

/** A response's body, refused once it passes MOST_FILE. */
/** Why the bytes a file starts with aren't a JPEG or PNG, or "" when they are one, or too few to tell. */
function unreadable(start) {
  const at = (offset, text) => [...text].every((c, i) => start[offset + i] === c.charCodeAt(0));
  if (start.length < 12) return "";
  if (start[0] === 0xff && start[1] === 0xd8 && start[2] === 0xff) return "";
  if (start[0] === 0x89 && at(1, "PNG")) return "";
  const video = "That's a video file, not a picture. kento traces a still picture: take a screenshot of the frame you want, then open the file.";
  if (at(4, "ftyp")) return /^(avif|avis|heic|heix|mif1)$/.test(String.fromCharCode(...start.slice(8, 12))) ? "That's an AVIF or HEIC picture; kento takes JPEG and PNG. Save it as a PNG, then open that." : video;
  if (start[0] === 0x1a && start[1] === 0x45 && start[2] === 0xdf && start[3] === 0xa3) return video;
  if (at(0, "RIFF") && at(8, "AVI ")) return video;
  if (at(0, "RIFF") && at(8, "WEBP")) return "That's a WebP picture; kento takes JPEG and PNG. Save it as a PNG, then open that.";
  if (at(0, "GIF8")) return "That's a GIF; kento takes JPEG and PNG. Save the frame you want as a PNG, then open that.";
  if (/^\s*</.test(String.fromCharCode(...start.slice(0, 12)))) return "That's a web page, not a picture. If it's a page with the picture in it, right-click the picture, choose Copy Image Address, and give that instead.";
  return "That isn't a picture this page can read: kento takes JPEG and PNG.";
}

async function body(response) {
  const reader = response.body.getReader();
  const chunks = [];
  let total = 0;
  let shown = 0;
  for (;;) {
    const { done, value } = await reader.read();
    if (done) break;
    total += value.length;
    if (total > MOST_FILE) {
      await reader.cancel();
      throw new Error("That picture is over 512 MiB, the most kento reads.");
    }
    chunks.push(value);
    // a file that isn't a JPEG or PNG is refused from its first bytes, not once all of it has come
    if (total - value.length < 12 && total >= 12) {
      const why = unreadable(concatenated(chunks, 12));
      if (why) {
        await reader.cancel();
        throw new Error(why);
      }
    }
    const mib = Math.floor(total / 2 ** 20);
    if (mib > shown) {
      shown = mib;
      $("open-status").textContent = `Fetching the picture… ${mib} MiB`;
    }
  }
  return concatenated(chunks, total);
}

/** The first `length` bytes of the chunks, in one array. */
function concatenated(chunks, length) {
  const bytes = new Uint8Array(length);
  let at = 0;
  for (const chunk of chunks) {
    if (at >= length) break;
    bytes.set(chunk.subarray(0, length - at), at);
    at += Math.min(chunk.length, length - at);
  }
  return bytes;
}

/** A YouTube video's id, from any of its addresses, or null. */
function youtube(address) {
  const host = address.hostname.toLowerCase().replace(/^(www|m|music)\./, "");
  const id =
    host === "youtu.be"
      ? address.pathname.slice(1)
      : host === "youtube.com" || host === "youtube-nocookie.com"
        ? address.searchParams.get("v") ?? address.pathname.match(/^\/(?:shorts|embed|live|v)\/([^/]+)/)?.[1]
        : null;
  return id && /^[\w-]{11}$/.test(id) ? id : null;
}

/** A YouTube video's thumbnail, the still YouTube shows for it, from i.ytimg.com, which lets other pages read it:
 * the full-size one, or the smaller one a video without it always has. */
async function still(id) {
  for (const file of ["maxresdefault.jpg", "hqdefault.jpg"]) {
    try {
      return await fetched(new URL(`https://i.ytimg.com/vi/${id}/${file}`));
    } catch (error) {
      if (file === "hqdefault.jpg") throw error;
    }
  }
}

async function fetched(address) {
  let response;
  try {
    response = await fetch(address, { mode: "cors", credentials: "omit" });
  } catch {
    throw new Error(
      "Couldn't read that address: the site can't be reached, or doesn't let other pages read it (it sends no CORS header). If it's a page with the picture in it, right-click the picture, choose Copy Image Address, and give that instead. Or download the picture and open the file.",
    );
  }
  if (!response.ok) throw new Error(`The site answered ${response.status} ${response.statusText}.`);
  return body(response);
}

/** Has kento check a settings file before the page takes it: settings it would refuse never reach the controls. */
async function settingsFile(file) {
  if (!original) {
    opening("Open a picture first: settings are given for the picture open.", true);
    return;
  }
  if (file.size > MOST_SETTINGS) {
    opening(`settings: it is over ${MOST_SETTINGS} bytes`, true); // as kento says it
    return;
  }
  const text = await file.text();
  opening("Checking the settings…");
  const id = ask({ type: "check", text });
  checking = id === null ? null : { id, file: file.name, text };
}

/** Traces the picture open with settings kento has checked. */
async function given({ file, text }) {
  checking = null;
  const parsed = JSON.parse(text); // kento refuses a key given twice, so this is the settings it checked
  await open(original, name, parsed);
  if (settings === parsed) opening(`Traced with the settings in ${file}.`); // open says why if it didn't take them
}

$("settings-file").addEventListener("change", async () => {
  const file = $("settings-file").files[0];
  if (file) await settingsFile(file);
  $("settings-file").value = "";
});

$("file").addEventListener("change", async () => {
  const file = $("file").files[0];
  if (file) await open(new Uint8Array(await file.arrayBuffer()), file.name);
  $("file").value = "";
});

$("from-url").addEventListener("submit", async (event) => {
  event.preventDefault();
  let address;
  try {
    address = new URL($("url").value);
    if (!["http:", "https:"].includes(address.protocol)) throw new Error();
  } catch {
    opening("That isn't a web address: give one starting https://.", true);
    return;
  }
  const host = address.hostname.toLowerCase();
  const id = youtube(address);
  if (id) {
    opening("Fetching the video's still…");
    try {
      await open(await still(id), `youtube-${id}.jpg`);
    } catch (error) {
      opening(error.message, true);
    }
    return;
  }
  if (VIDEO_SITES.some((site) => host === site || host.endsWith(`.${site}`))) {
    opening("That's a video page, not a picture. kento traces a still picture: take a screenshot of the frame you want, then open the file.", true);
    return;
  }
  opening("Fetching the picture…");
  try {
    const file = decodeURIComponent(address.pathname.split("/").pop() || "picture");
    await open(await fetched(address), file);
  } catch (error) {
    opening(error.message, true);
  }
});

async function example(which) {
  const [picture, given] = await Promise.all([
    fetch(`examples/${which}.jpg`).then((r) => (r.ok ? body(r) : Promise.reject(new Error(`examples/${which}: ${r.status}`)))),
    fetch(`examples/${which}.json`).then((r) => (r.ok ? r.json() : Promise.reject(new Error(`examples/${which}.json: ${r.status}`)))),
  ]);
  await open(picture, `${which}.jpg`, given);
}
for (const button of document.querySelectorAll("[data-example]")) {
  button.addEventListener("click", () => example(button.dataset.example));
}

document.addEventListener("dragover", (event) => {
  event.preventDefault();
  document.body.classList.add("dropping");
});
document.addEventListener("dragleave", (event) => {
  if (event.relatedTarget === null) document.body.classList.remove("dropping");
});
document.addEventListener("drop", async (event) => {
  event.preventDefault();
  document.body.classList.remove("dropping");
  const file = event.dataTransfer.files[0];
  // a settings file is given for the picture open; anything else is opened as a picture
  if (file && (file.type === "application/json" || /\.json$/i.test(file.name))) await settingsFile(file);
  else if (file) await open(new Uint8Array(await file.arrayBuffer()), file.name);
});

// the line naming the build, which web/build.sh writes; a page without one says nothing
fetch("version.txt")
  .then((r) => (r.ok ? r.text() : ""))
  .then((text) => ($("version").textContent = text.trim().slice(0, 200)))
  .catch(() => {});

try {
  // on a narrow screen the settings' groups start folded, so the picture stays in sight while one is changed
  if (matchMedia("(max-width: 900px)").matches) {
    for (const group of document.querySelectorAll(".settings .group, #layers")) group.open = false;
  }
  say("Loading kento…");
  module = await WebAssembly.compileStreaming(fetch("pkg/kento_web_bg.wasm"));
  start();
  await example("great-wave");
} catch (error) {
  say(`kento couldn't load: ${error.message}`, true);
}
