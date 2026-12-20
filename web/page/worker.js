// kento in a Web Worker: the page posts a picture and settings, and this runs the bindings and posts back what
// they make, each picture as RGBA for a canvas. It keeps the ink grids between runs, so a change to the curves
// alone doesn't redo the pixel work. A binding refuses by throwing the line `--errors json` writes; anything else
// thrown (a trap, out of memory) leaves the instance unusable, so it is posted as a crash and the page starts a
// new worker.

import { initSync, Grids, pixels, curves, search, rectify, draw, score, compare, svg, checked, starter, starter_inks } from "./pkg/kento_web.js";

let original;
let kept = { pixels: undefined, grids: undefined, line: undefined, before: undefined };

/** A netpbm picture kento wrote, P5 or P6 with no comments, as RGBA; a grey is scaled from its maxval to 255. */
function rgba(bytes) {
  let at = 0;
  const field = () => {
    while (bytes[at] === 0x20 || bytes[at] === 0x0a || bytes[at] === 0x09 || bytes[at] === 0x0d) at++;
    const start = at;
    while (at < bytes.length && bytes[at] > 0x20) at++;
    return new TextDecoder().decode(bytes.subarray(start, at));
  };
  const magic = field();
  const width = Number(field());
  const height = Number(field());
  const most = Number(field());
  at++;
  const data = new Uint8ClampedArray(width * height * 4);
  const channels = magic === "P6" ? 3 : 1;
  for (let i = 0, o = 0; i < width * height; i++, o += 4) {
    if (channels === 3) {
      data[o] = bytes[at++];
      data[o + 1] = bytes[at++];
      data[o + 2] = bytes[at++];
    } else {
      const v = most === 255 ? bytes[at++] : Math.round((bytes[at++] * 255) / most);
      data[o] = data[o + 1] = data[o + 2] = v;
    }
    data[o + 3] = 255;
  }
  return { width, height, data };
}

/** What a binding made, read and freed. */
function taken(made) {
  const out = made.out();
  const files = [];
  for (let i = 0; i < made.count(); i++) files.push({ name: made.name(i), bytes: made.bytes(i) });
  const line = made.line();
  made.free();
  return { out, files, line: line === undefined ? undefined : JSON.parse(line) };
}

function post(message, pictures = []) {
  self.postMessage(message, pictures.map((p) => p.data.buffer));
}

/** The settings without what the curve stage alone reads: equal keys mean equal grids. */
function pixelKey(settings) {
  const { curves: _curves, names: _names, ...rest } = settings;
  return JSON.stringify(rest);
}

/** The settings rectify reads: equal keys mean the same picture before. */
function beforeKey(settings) {
  return JSON.stringify([settings.frame, settings.rectify ?? null]);
}

/**
 * The trace's after pane: the trace drawn without the layers named in `hidden`, or null when every layer is hidden
 * (kento refuses a trace with no layers). Only `layers` changes, so kento reads the rest as it wrote it.
 */
function shown(trace, hidden, width, height) {
  if (hidden.length === 0) return rgba(taken(draw(trace, width, height, undefined)).out);
  const read = JSON.parse(new TextDecoder().decode(trace));
  read.layers = read.layers.filter((layer) => !hidden.includes(layer.name));
  if (read.layers.length === 0) return null;
  return rgba(taken(draw(new TextEncoder().encode(JSON.stringify(read)), width, height, undefined)).out);
}

function run({ id, settings, budget, pinned, hidden }) {
  const text = JSON.stringify(settings);
  const [width, height] = settings.frame;
  if (kept.before !== beforeKey(settings)) {
    post({ id, type: "before", picture: rgba(taken(rectify(text, original, width, height)).out) });
    kept.before = beforeKey(settings);
  }
  if (kept.pixels !== pixelKey(settings)) {
    kept.grids?.free();
    kept = { ...kept, pixels: undefined, grids: undefined, line: undefined };
    const grids = new Grids();
    let line;
    for (const file of taken(pixels(text, original, false)).files) {
      grids.add(file.name, file.bytes);
      if (file.name === "line.pgm") line = file.bytes;
    }
    kept = { ...kept, pixels: pixelKey(settings), grids, line };
  }
  const traced = budget === null ? taken(curves(text, kept.grids, false)) : taken(search(text, kept.grids, BigInt(budget), 1));
  const trace = traced.out;
  const after = shown(trace, hidden, width, height);
  post({ id, type: "after", picture: after, trace, size: [width, height], hidden, by: traced.line?.by ?? null }, after ? [after] : []);
  const scored = taken(score(text, original, trace, kept.line, true));
  const diff = rgba(scored.out);
  post({ id, type: "scores", scores: scored.line, picture: diff }, [diff]);
  if (pinned) {
    const compared = taken(compare(trace, pinned, width, height));
    const picture = rgba(compared.out);
    post({ id, type: "compare", picture, changed: compared.line.changed, share: compared.line.share }, [picture]);
  }
}

function stages({ id, settings }) {
  const pictures = taken(pixels(JSON.stringify(settings), original, true)).files.map((file) => ({ name: file.name, ...rgba(file.bytes) }));
  post({ id, type: "stages", pictures }, pictures);
}

/** The inks kento's starter settings would choose for the settings, `inks` of them, and their names. */
function inksFor({ id, settings, inks }) {
  post({ id, type: "inks", chosen: taken(starter_inks(JSON.stringify(settings), original, inks)).line });
}

/** Starter settings for a picture not yet open, as the text `kento init` writes. */
function started({ id, bytes, inks }) {
  post({ id, type: "starter", text: new TextDecoder().decode(taken(starter(bytes, inks)).out) });
}

/** The after pane again, for the run `run` made, with other layers hidden. */
function layers({ id, run, trace, hidden, width, height }) {
  const picture = shown(trace, hidden, width, height);
  post({ id, type: "drawn", run, picture }, picture ? [picture] : []);
}

function svgOf({ id, trace }) {
  post({ id, type: "svg", bytes: taken(svg(trace)).out });
}

self.onmessage = ({ data }) => {
  try {
    if (data.type === "init") initSync({ module: data.module });
    else if (data.type === "open") {
      original = data.bytes;
      kept.grids?.free();
      kept = { pixels: undefined, grids: undefined, line: undefined, before: undefined };
    } else if (data.type === "run") run(data);
    else if (data.type === "stages") stages(data);
    else if (data.type === "inks") inksFor(data);
    else if (data.type === "starter") started(data);
    else if (data.type === "svg") svgOf(data);
    else if (data.type === "layers") layers(data);
    else if (data.type === "check") {
      checked(data.text);
      post({ id: data.id, type: "checked" });
    }
    post({ id: data.id, type: "done" });
  } catch (thrown) {
    let refusal = null;
    try {
      refusal = typeof thrown === "string" ? JSON.parse(thrown).message : null;
    } catch {
      // a string that isn't kento's line of JSON: not a refusal
    }
    if (typeof refusal === "string") post({ id: data.id, type: "refused", message: refusal });
    else post({ id: data.id, type: "crash", message: String(thrown) });
  }
};
