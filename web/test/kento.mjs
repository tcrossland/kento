#!/usr/bin/env node
// kento's command line over the browser build, for the tests: `KENTO_WEB=web/test/kento.mjs cargo test --test
// stages` runs the stage test through it, as KENTO_WASM runs it through kento.wasm, and holds the build to the same
// hashes. It reads and writes the files, and the bindings in web/src/lib.rs do the rest. It takes the commands and
// options the command line does but `--work`, and checks their arguments less: a refusal is printed as the command
// line prints it, `kento: <message>` or with `--errors json` the line of JSON, with exit code 1, and a mistake on
// the command line exits 2.
// Build the bindings it loads first, from web/:
//   cargo build --release --target wasm32-unknown-unknown --target-dir ../target
//   wasm-bindgen --target nodejs --out-dir pkg ../target/wasm32-unknown-unknown/release/kento_web.wasm

import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createRequire } from "node:module";
import { join } from "node:path";

const kento = createRequire(import.meta.url)("../pkg/kento_web.js");

/** Stops with a mistake on the command line. */
function usage(why) {
  process.stderr.write(`kento: ${why}\n`);
  process.exit(2);
}

/** The command's paths and options, each option's value read if it takes one. */
function parsed(args, valued, flags) {
  const paths = [];
  const options = {};
  for (let i = 0; i < args.length; i++) {
    const arg = args[i];
    if (valued.includes(arg)) {
      if (i + 1 >= args.length) usage(`${arg} needs a value`);
      options[arg] = args[++i];
    } else if (flags.includes(arg)) {
      options[arg] = true;
    } else if (arg.startsWith("-") && arg !== "-") {
      usage(`unknown option ${arg}`);
    } else {
      paths.push(arg);
    }
  }
  return { paths, options };
}

/** A `WxH` size as a width and a height, or neither. */
function size(given) {
  if (given === undefined) return [undefined, undefined];
  const match = /^(\d+)x(\d+)$/.exec(given);
  if (!match) usage(`--size takes a width and a height as WxH, not ${given}`);
  return [Number(match[1]), Number(match[2])];
}

const text = (path) => readFileSync(path, "utf8");
/** The count `--inks` gives, 4 if it isn't given, as a whole number the binding takes without wrapping. */
const inks = (given) => {
  if (given === undefined) return 4;
  if (!/^\d+$/.test(given) || Number(given) > 0xffffffff) usage(`--inks takes a whole number of inks, not ${given}`);
  return Number(given);
};
const bytes = (path) => readFileSync(path);

/** Writes what a binding made: its output to `out`, its files to `dir`, its line to standard output. */
function written(made, out, dir) {
  const bytes = made.out();
  if (out !== undefined && bytes !== undefined) writeFileSync(out, bytes);
  if (dir !== undefined) {
    mkdirSync(dir, { recursive: true });
    for (let i = 0; i < made.count(); i++) writeFileSync(join(dir, made.name(i)), made.bytes(i));
  }
  const line = made.line();
  if (line !== undefined) process.stdout.write(`${line}\n`);
  made.free();
}

/** The grids in `dir` the curve stage may ask for. */
function grids(dir) {
  const given = new kento.Grids();
  for (const name of ["blocks.pgm", "line.pgm", "spray.pgm"]) {
    let found;
    try {
      found = readFileSync(join(dir, name));
    } catch {
      continue;
    }
    given.add(name, found);
  }
  return given;
}

// `--errors text|json` anywhere, as the command line takes it, but as `--mask`'s value
const args = process.argv.slice(2);
let errors = "text";
for (let i = 0; i < args.length; i++) {
  if (args[i] === "--mask") i++;
  else if (args[i] === "--errors") {
    if (!["text", "json"].includes(args[i + 1])) usage("--errors takes text or json");
    errors = args[i + 1];
    args.splice(i--, 2);
  }
}
const [command, ...rest] = args;
const run = {
  pixels() {
    const { paths, options } = parsed(rest, ["-o"], ["--stages"]);
    if (paths.length !== 2 || !options["-o"]) usage("pixels takes a settings file and an original, and -o <dir>");
    written(kento.pixels(text(paths[0]), bytes(paths[1]), options["--stages"] === true), undefined, options["-o"]);
  },
  curves() {
    const { paths, options } = parsed(rest, ["-o", "--stages", "--budget", "--finest"], []);
    if (paths.length !== 2 || !options["-o"]) usage("curves takes a settings file and a folder, and -o <trace.json>");
    const given = grids(paths[1]);
    if (options["--budget"] !== undefined) {
      const finest = options["--finest"] === undefined ? 1 : Number(options["--finest"]);
      written(kento.search(text(paths[0]), given, BigInt(options["--budget"]), finest), options["-o"]);
    } else {
      written(kento.curves(text(paths[0]), given, options["--stages"] !== undefined), options["-o"], options["--stages"]);
    }
  },
  init() {
    const { paths, options } = parsed(rest, ["-o", "--inks"], []);
    if (paths.length !== 1 || !options["-o"]) usage("init takes an original, and -o <settings.json>");
    if (/\.json$/i.test(paths[0])) usage(`init takes an original, and ${paths[0]} is named as settings`);
    written(kento.starter(bytes(paths[0]), inks(options["--inks"])), options["-o"]);
  },
  trace() {
    const { paths, options } = parsed(rest, ["-o", "--inks"], []);
    const out = options["-o"];
    if (![1, 2].includes(paths.length) || !out) usage("trace takes an original, after a settings file if there is one, and -o <out>");
    if (paths.length === 2 && options["--inks"] !== undefined) usage("--inks is for a trace without a settings file");
    if (paths.length === 1 && /\.json$/i.test(paths[0])) usage(`trace needs an original after ${paths[0]}, which is named as settings`);
    const original = bytes(paths.at(-1));
    // without a settings file, the starter's, as the command line makes them
    let settings;
    if (paths.length === 2) settings = text(paths[0]);
    else {
      const made = kento.starter(original, inks(options["--inks"]));
      settings = new TextDecoder().decode(made.out());
      made.free();
    }
    const traced = kento.trace(settings, original);
    if (!/\.svg$/i.test(out)) return written(traced, out);
    const trace = traced.out();
    traced.free();
    written(kento.svg(trace), out);
  },
  decode() {
    const { paths, options } = parsed(rest, ["-o"], []);
    if (paths.length !== 1 || !options["-o"]) usage("decode takes an original, and -o <picture.ppm>");
    written(kento.decode(bytes(paths[0])), options["-o"]);
  },
  rectify() {
    const { paths, options } = parsed(rest, ["-o", "--size"], []);
    if (paths.length !== 2 || !options["-o"]) usage("rectify takes a settings file and an original, and -o <picture.ppm>");
    written(kento.rectify(text(paths[0]), bytes(paths[1]), ...size(options["--size"])), options["-o"]);
  },
  draw() {
    const { paths, options } = parsed(rest, ["-o", "--size", "--mask"], []);
    if (paths.length !== 1 || !options["-o"]) usage("draw takes a trace, and -o <picture.ppm>");
    written(kento.draw(bytes(paths[0]), ...size(options["--size"]), options["--mask"]), options["-o"]);
  },
  compare() {
    const { paths, options } = parsed(rest, ["-o", "--size"], []);
    if (paths.length !== 2 || !options["-o"]) usage("compare takes two traces, and -o <picture.ppm>");
    written(kento.compare(bytes(paths[0]), bytes(paths[1]), ...size(options["--size"])), options["-o"]);
  },
  svg() {
    const { paths, options } = parsed(rest, ["-o"], []);
    if (paths.length !== 1 || !options["-o"]) usage("svg takes a trace, and -o <picture.svg>");
    written(kento.svg(bytes(paths[0])), options["-o"]);
  },
  score() {
    const { paths, options } = parsed(rest, ["--line", "--diff"], []);
    if (paths.length < 2) usage("score takes a settings file, an original and perhaps traces");
    const traces = paths.slice(2);
    const diff = options["--diff"] !== undefined;
    if (traces.length > 1 && diff) usage("--diff shows where one trace differs: give one trace");
    const line = options["--line"] === undefined ? undefined : bytes(options["--line"]);
    const scored = (trace) => kento.score(text(paths[0]), bytes(paths[1]), trace, line, diff);
    if (traces.length <= 1) {
      written(scored(traces[0] === undefined ? undefined : bytes(traces[0])), options["--diff"]);
      return;
    }
    // several traces: each scored by the binding on its own, which decodes the original each time, and nothing
    // printed until every one is; a refusal names its trace, as the command line's does
    const lines = traces.map((path) => {
      try {
        const made = scored(bytes(path));
        const said = made.line();
        made.free();
        return said;
      } catch (refusal) {
        if (typeof refusal !== "string") throw refusal;
        const { refused, message, ...particulars } = JSON.parse(refusal);
        throw JSON.stringify({ refused, message: `${path}: ${message}`, trace: path, ...particulars });
      }
    });
    process.stdout.write(lines.map((said) => `${said}\n`).join(""));
  },
  survey() {
    const { paths, options } = parsed(rest, ["--colours", "--size", "--accents", "--more", "--hues"], ["--focus"]);
    if (paths.length !== 2 || options["--colours"] === undefined) usage("survey takes a settings file and an original, and --colours N");
    const count = (n) => (n === undefined ? undefined : Number(n));
    written(
      kento.survey(
        text(paths[0]),
        bytes(paths[1]),
        ...size(options["--size"]),
        Number(options["--colours"]),
        count(options["--accents"]),
        count(options["--more"]),
        count(options["--hues"]),
        options["--focus"] === true,
      ),
    );
  },
  measure() {
    const { paths, options } = parsed(rest, ["--size"], []);
    if (paths.length !== 2) usage("measure takes a settings file and an original");
    written(kento.measure(text(paths[0]), bytes(paths[1]), ...size(options["--size"])));
  },
}[command];
if (run === undefined) usage(`unknown command ${command}`);
try {
  run();
} catch (refusal) {
  // a binding throws the line --errors json writes; anything else is a failure of this script or of Node
  if (typeof refusal !== "string") throw refusal;
  process.stderr.write(errors === "json" ? `${refusal}\n` : `kento: ${JSON.parse(refusal).message}\n`);
  process.exit(1);
}
