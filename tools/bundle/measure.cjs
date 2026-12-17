// Measure the browser engine bundle: its compressed size and its cold-start time under Node.
// Risks R2 and R4: the compressed bundle must stay under 5 MB until 0.7.0, and a cold start must
// stay inside its budget (docs/decisions.md records the thresholds).
//
// "Compressed" is as the host sends it. The host that serves Zemp Lite compresses each file as
// it sends it, with Brotli at a low setting, and that is what a visitor downloads: measured on
// the live address on 24 November 2026, the engine of Zeff 0.8.0 travels as 4,080,713 bytes,
// where Brotli at its highest setting, the only figure printed until then, gives 2,922,126.
// Brotli at setting 2 is within half a per cent of what the host sends, so that is the figure
// held to the limit; the highest setting and gzip are printed beside it, for what a host that
// compressed ahead of time would send (risk register, R4; release 0.9.0, step 43).
//
// Usage: node measure.cjs <wasm-bindgen output folder> <entry module name> <output json>
//          [--limit-bytes N] [--limit-ms N] [--runs N] [--web]
//          [--readers <file>] [--limit-readers-bytes N]
// With --web the folder is the engine's worker build (crates/zeff-web), what a browser loads:
// its first call is a project opened and a one-line script run, and there is no report to time.
// With --readers the readers' file of the build is measured too (release 0.11.0, step 19b). It
// is no part of the bundle: a visitor is sent it only once a file of a format it reads is put
// into a project. So it has a limit of its own, and the bundle's limit is held without it.
// Writes a JSON report and a Markdown table (to $GITHUB_STEP_SUMMARY when set), prints both, and
// exits 1 when a limit is exceeded.
"use strict";

const fs = require("fs");
const path = require("path");
const zlib = require("zlib");
const { spawnSync } = require("child_process");

const DEFAULT_LIMIT_BYTES = 5_000_000; // risk R4: 5 MB compressed, before 0.7.0
const DEFAULT_LIMIT_MS = 1000; // half of Zemp Lite web's 2 s start-up target
const DEFAULT_LIMIT_READERS_BYTES = 2_500_000; // half the bundle's limit (docs/decisions.md)
const DEFAULT_RUNS = 5;

function median(numbers) {
  if (numbers.length === 0) throw new Error("no numbers");
  const sorted = [...numbers].sort((a, b) => a - b);
  const middle = sorted.length >> 1;
  return sorted.length % 2 ? sorted[middle] : (sorted[middle - 1] + sorted[middle]) / 2;
}

const HOST_BROTLI_QUALITY = 2; // within half a per cent of what the host of Zemp Lite sends

function brotli(buffer, quality = 11) {
  return zlib.brotliCompressSync(buffer, {
    params: { [zlib.constants.BROTLI_PARAM_QUALITY]: quality, [zlib.constants.BROTLI_PARAM_SIZE_HINT]: buffer.length },
  }).length;
}

// The size of a file as the host sends it.
function sent(buffer) {
  return brotli(buffer, HOST_BROTLI_QUALITY);
}

function gzip(buffer) {
  return zlib.gzipSync(buffer, { level: 9 }).length;
}

// Sizes of every .wasm and .js file in the folder, raw and compressed.
function sizes(folder) {
  const files = fs
    .readdirSync(folder)
    .filter((name) => name.endsWith(".wasm") || name.endsWith(".js"))
    .sort();
  const rows = files.map((name) => {
    const buffer = fs.readFileSync(path.join(folder, name));
    return { name, raw: buffer.length, sent: sent(buffer), brotli: brotli(buffer), gzip: gzip(buffer) };
  });
  const total = (key) => rows.reduce((sum, row) => sum + row[key], 0);
  return { files: rows, raw: total("raw"), sent: total("sent"), brotli: total("brotli"), gzip: total("gzip") };
}

// The size of one file, raw and compressed.
function sizeOf(file) {
  const buffer = fs.readFileSync(file);
  return { name: path.basename(file), raw: buffer.length, sent: sent(buffer), brotli: brotli(buffer), gzip: gzip(buffer) };
}

// The problems (empty when every limit holds).
function evaluate(report, limits) {
  const problems = [];
  if (report.size.sent > limits.bytes) {
    problems.push(`the compressed bundle is ${report.size.sent} bytes as the host sends it, over the limit of ${limits.bytes}`);
  }
  if (report.cold_start_ms > limits.ms) {
    problems.push(`the cold start takes ${report.cold_start_ms.toFixed(1)} ms, over the limit of ${limits.ms} ms`);
  }
  if (report.readers && report.readers.sent > limits.readers) {
    problems.push(`the readers' file is ${report.readers.sent} bytes as the host sends it, over its limit of ${limits.readers}`);
  }
  return problems;
}

function kilobytes(bytes) {
  return `${(bytes / 1000).toFixed(1)} kB`;
}

function markdown(report, limits, problems) {
  const lines = [
    report.web ? "### The engine's worker build: bundle and cold start" : "### Browser engine bundle and cold start",
    "",
    "| File | Raw | As the host sends it | Brotli at its highest | Gzip |",
    "| --- | ---: | ---: | ---: | ---: |",
    ...report.size.files.map(
      (f) => `| ${f.name} | ${kilobytes(f.raw)} | ${kilobytes(f.sent)} | ${kilobytes(f.brotli)} | ${kilobytes(f.gzip)} |`,
    ),
    `| **Total** | ${kilobytes(report.size.raw)} | **${kilobytes(report.size.sent)}** | ${kilobytes(report.size.brotli)} | ${kilobytes(report.size.gzip)} |`,
    "",
    `As the host sends it: Brotli at setting ${HOST_BROTLI_QUALITY}, which is what a visitor downloads and what the limit is held to (${((100 * report.size.sent) / limits.bytes).toFixed(0)} per cent of it used).`,
    "",
    `Cold start under Node ${report.node}: **${report.cold_start_ms.toFixed(1)} ms** (median of ${report.runs.length} fresh processes: load ${median(report.runs.map((r) => r.load_ms)).toFixed(1)} ms, first call ${median(report.runs.map((r) => r.first_call_ms)).toFixed(1)} ms, a one-line script).`,
    "",
    ...(report.web
      ? ["This is the engine as a browser loads it: the first call opens a project and runs the script.", ""]
      : [
          `The whole conformance report, for information: ${report.report_ms.toFixed(1)} ms (not limited; it grows with every case).`,
          "",
        ]),
    ...(report.readers
      ? [
          `The readers' file, which is sent apart and only once a file of a format it reads is used: ${report.readers.name}, ${kilobytes(report.readers.raw)} raw, **${kilobytes(report.readers.sent)}** as the host sends it (${((100 * report.readers.sent) / limits.readers).toFixed(0)} per cent of its own limit of ${kilobytes(limits.readers)}), ${kilobytes(report.readers.brotli)} with Brotli at its highest, ${kilobytes(report.readers.gzip)} with gzip.`,
          "",
        ]
      : []),
    `Limits: ${kilobytes(limits.bytes)} as the host sends it (risk R4), ${limits.ms} ms cold start` +
      (report.readers ? `, ${kilobytes(limits.readers)} for the readers' file. ` : ". ") +
      (problems.length ? `**Exceeded:** ${problems.join("; ")}.` : report.readers ? "All three hold." : "Both hold."),
    "",
  ];
  return lines.join("\n");
}

// One cold start, in a fresh process: load (compile and instantiate) and the first call, which
// is the engine's start on a one-line script (`start()`); the whole conformance report is timed
// after it for information, since its length grows with every case and says nothing about a start.
function once(folder, entry) {
  const t0 = process.hrtime.bigint();
  const engine = require(path.resolve(folder, `${entry}.js`));
  const t1 = process.hrtime.bigint();
  engine.start();
  const t2 = process.hrtime.bigint();
  engine.report();
  const t3 = process.hrtime.bigint();
  process.stdout.write(
    JSON.stringify({ load_ms: Number(t1 - t0) / 1e6, first_call_ms: Number(t2 - t1) / 1e6, report_ms: Number(t3 - t2) / 1e6 }),
  );
}

// One cold start of the engine's worker build, in a fresh process: load, then a project
// opened and a one-line script run. The worker script's two functions are stood in for.
function onceWeb(folder, entry) {
  globalThis.zeffHost = { event() {}, cancelled: () => false };
  const t0 = process.hrtime.bigint();
  const engine = require(path.resolve(folder, `${entry}.js`));
  const t1 = process.hrtime.bigint();
  const done = JSON.parse(new engine.Engine("measure").run("scripts/main.zeff", "print(1 + 1)\n", 0));
  const t2 = process.hrtime.bigint();
  if (done.exit_code !== 0 || done.stdout !== "2\n") throw new Error(`the first run failed: ${JSON.stringify(done)}`);
  process.stdout.write(JSON.stringify({ load_ms: Number(t1 - t0) / 1e6, first_call_ms: Number(t2 - t1) / 1e6, report_ms: 0 }));
}

function coldStarts(folder, entry, count, web) {
  const runs = [];
  for (let i = 0; i < count; i++) {
    const child = spawnSync(process.execPath, [__filename, web ? "--once-web" : "--once", folder, entry], { encoding: "utf8" });
    if (child.status !== 0) throw new Error(`a cold-start run failed:\n${child.stderr}`);
    runs.push(JSON.parse(child.stdout));
  }
  return runs;
}

function option(args, name, fallback) {
  const at = args.indexOf(name);
  return at === -1 ? fallback : Number(args[at + 1]);
}

function main(args) {
  if (args[0] === "--once") return once(args[1], args[2]);
  if (args[0] === "--once-web") return onceWeb(args[1], args[2]);
  const web = args.includes("--web");
  const [folder, entry, output] = args;
  if (!folder || !entry || !output) {
    console.error("usage: node measure.cjs <folder> <entry module> <output json> [--limit-bytes N] [--limit-ms N] [--runs N] [--web] [--readers <file>] [--limit-readers-bytes N]");
    process.exit(2);
  }
  const limits = { bytes: option(args, "--limit-bytes", DEFAULT_LIMIT_BYTES), ms: option(args, "--limit-ms", DEFAULT_LIMIT_MS) };
  const readersAt = args.indexOf("--readers");
  const readers = readersAt === -1 ? null : sizeOf(args[readersAt + 1]);
  if (readers) limits.readers = option(args, "--limit-readers-bytes", DEFAULT_LIMIT_READERS_BYTES);
  const runs = coldStarts(folder, entry, option(args, "--runs", DEFAULT_RUNS), web);
  const report = {
    web,
    node: process.version,
    size: sizes(folder),
    ...(readers ? { readers } : {}),
    runs,
    cold_start_ms: median(runs.map((r) => r.load_ms + r.first_call_ms)),
    report_ms: median(runs.map((r) => r.report_ms)),
    limits,
  };
  const problems = evaluate(report, limits);
  report.problems = problems;
  fs.mkdirSync(path.dirname(path.resolve(output)), { recursive: true });
  fs.writeFileSync(output, JSON.stringify(report, null, 2) + "\n");
  const table = markdown(report, limits, problems);
  console.log(table);
  if (process.env.GITHUB_STEP_SUMMARY) fs.appendFileSync(process.env.GITHUB_STEP_SUMMARY, table + "\n");
  if (problems.length) {
    for (const problem of problems) console.error(`over the limit: ${problem}`);
    process.exit(1);
  }
}

module.exports = { median, evaluate, sizes, markdown, brotli, sent };
if (require.main === module) main(process.argv.slice(2));
