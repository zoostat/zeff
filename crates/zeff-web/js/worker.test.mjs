// The engine's worker, tested under a worker thread of Node (release 0.7.0, step 33e1).
// Usage: ZEFF_WEB_PKG=<output of wasm-bindgen --target nodejs>
//        ZEFF_BROWSER_FILES=<folder written by `cargo run -p xtask -- browser-files <folder>`>
//        node --test worker.test.mjs
import test, { after } from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { Worker } from "node:worker_threads";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const pkg = process.env.ZEFF_WEB_PKG;
assert.ok(pkg, "ZEFF_WEB_PKG names the folder of the WebAssembly build");
// The files the browser's build leaves out of its own file (open decision #384, point 2): the
// help file and the sample data file, written by a native build of the same sources.
const files = process.env.ZEFF_BROWSER_FILES;
assert.ok(files, "ZEFF_BROWSER_FILES names the folder `xtask browser-files` wrote");

// Every worker a test starts is ended when the tests are over. A test that fails before it
// ends its own worker would otherwise leave Node waiting on it, and the job with it: a failed
// comparison must fail the job, not hold it.
const workers = [];
after(async () => {
  await Promise.all(workers.map((worker) => worker.terminate()));
});

// A worker, what it has said since it was last asked, and a way to wait for a message.
function started(deviceBytes) {
  const worker = new Worker(path.join(here, "worker.node.mjs"), {
    workerData: { pkg: path.resolve(pkg), deviceBytes },
  });
  workers.push(worker);
  const said = [];
  let wake = null;
  worker.on("message", (message) => {
    said.push(message);
    if (wake) wake();
  });
  // The next message of a type, waited for; the others stay in `said`.
  const next = async (type) => {
    for (;;) {
      const at = said.findIndex((message) => message.type === type);
      if (at >= 0) return said.splice(at, 1)[0];
      await new Promise((resolve) => (wake = resolve));
    }
  };
  return { worker, said, next };
}

// A worker with a project open. A build that keeps its sample data apart is given them
// first, as the interface gives them after the start.
async function opened(deviceBytes) {
  const { worker, said, next } = started(deviceBytes);
  const ready = await next("ready");
  worker.postMessage({ type: "data_file" });
  const data = await next("data_file");
  if (data.waiting) {
    worker.postMessage({ type: "supply_data", bytes: readFileSync(path.join(files, data.name)) });
    assert.equal((await next("data_file")).waiting, false);
  }
  const cancel = new SharedArrayBuffer(4);
  worker.postMessage({ type: "open", name: "demo", cancel });
  await next("opened");
  return { worker, said, next, ready, flag: new Int32Array(cancel) };
}

const bytes = (text) => new TextEncoder().encode(text);

test("a run tells its steps and what it prints, then its outcome", async () => {
  const { worker, said, next, ready } = await opened(0);
  assert.match(ready.version, /^\d+\.\d+\.\d+/);
  worker.postMessage({
    type: "run",
    script: "scripts/main.zeff",
    text: 'print("one")\nlet d = frame(x = [1.0, NA, 3])\nprint(d.mean(x))\n',
  });
  const done = await next("done");
  assert.equal(done.exit_code, 0, done.stderr);
  assert.equal(done.stdout, "one\n2\n");
  assert.match(done.stderr, /warning\[W0201\]/);
  // Before the outcome: each statement started and finished, and the pieces of output, which
  // are the whole of what the run printed and said.
  assert.deepEqual(
    said.map((message) => message.type),
    ["started", "output", "finished", "started", "finished", "started", "output", "finished"],
  );
  assert.deepEqual(said[0], { type: "started", statement: 1, of: 3, line: 1 });
  const pieces = said.filter((message) => message.type === "output");
  assert.equal(pieces.map((piece) => piece.stdout).join(""), done.stdout);
  assert.equal(pieces.map((piece) => piece.stderr).join(""), done.stderr);
  await worker.terminate();
});

test("the files of the project are given by messages", async () => {
  const { worker, next } = await opened(0);
  worker.postMessage({ type: "file", path: "data/pay.csv", bytes: bytes("id,wage\n1,23.5\n2,19\n3,31.25\n") });
  const module =
    "/// Twice a number.\n///\n/// The number doubled.\n///\n/// x: The number.\n/// returns: The number times two, a Float.\n/// > twice(2.0)\n/// 4\nfn twice(x: Float) -> Float {\n    x * 2\n}\n";
  worker.postMessage({ type: "file", path: "functions/clean.zeff", bytes: bytes(module) });
  worker.postMessage({
    type: "run",
    script: "scripts/main.zeff",
    text: 'use functions::clean\nlet pay = import("data/pay.csv")\nprint(pay.n_rows())\nprint(twice(pay.mean(wage)))\n',
  });
  const done = await next("done");
  assert.equal(done.exit_code, 0, done.stderr);
  assert.equal(done.stdout, "3\n49.16667\n");
  await worker.terminate();
});

test("help in a script prints the page the browser's own help gives, whole or not yet", async () => {
  const { worker, next } = await opened(0);
  worker.postMessage({ type: "help", name: "mean" });
  const page = await next("help");
  // The page is given in its parts too: those the engine has while its help file is to come.
  assert.equal(page.format, 1);
  assert.equal(page.kind, "function");
  assert.deepEqual(
    page.page.arguments.map((argument) => [argument.name, argument.option]),
    [
      ["data", false],
      ["var", false],
      ["by", true],
      ["weights", true],
      ["weight_type", true],
    ],
  );
  assert.equal(page.page.examples.length === 0, typeof page.page.waiting === "string");
  worker.postMessage({ type: "run", script: "scripts/main.zeff", text: "help(mean)\nversion().is(Str)\n" });
  const done = await next("done");
  assert.equal(done.exit_code, 0, done.stderr);
  assert.equal(done.stdout, `${page.text}true\n`);
  assert.equal(done.stderr, "");
  await worker.terminate();
});

test("the last output of a script is shown again in a project put back from its files", async () => {
  const { worker, said, next } = await opened(0);
  const script = "scripts/main.zeff";
  // Before a run there is nothing to show, and no file is kept.
  worker.postMessage({ type: "last_run", script });
  assert.deepEqual(await next("last_run"), { type: "last_run", script, run: null, statements: [] });
  worker.postMessage({ type: "files", folder: ".zeff" });
  assert.deepEqual(await next("files"), { type: "files", folder: ".zeff", files: [] });
  const pay = bytes("id,wage\n1,23.5\n2,19\n3,31.25\n");
  worker.postMessage({ type: "file", path: "data/pay.csv", bytes: pay });
  const text = 'let pay = import("data/pay.csv")\nprint(pay.mean(wage))\nprint(today())\n';
  const before = new Date();
  worker.postMessage({ type: "run", script, text });
  const done = await next("done");
  assert.equal(done.exit_code, 0, done.stderr);
  // The run read the device's clock: the day is the local day, and each statement has its
  // identity.
  const local = (date) =>
    `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, "0")}-${String(date.getDate()).padStart(2, "0")}`;
  const days = [local(before), local(new Date())];
  assert.ok(days.some((day) => done.stdout === `24.58333\n${day}\n`), done.stdout);
  assert.ok(done.statements.every((statement) => /^blake3:[0-9a-f]{64}$/.test(statement.key)));
  said.length = 0;
  // The last output, with no run: nothing is started, and every statement is as the run
  // told it, with the run it is from and when it began.
  worker.postMessage({ type: "last_run", script });
  const last = await next("last_run");
  assert.deepEqual(said, []);
  assert.match(last.run, /^\d{4}-\d{2}-\d{2}T\d{2}-\d{2}-\d{2}$/);
  assert.ok(days.includes(last.on), last.on);
  assert.equal(last.exit_code, 0);
  assert.equal(last.asked, null);
  assert.equal(last.statements.length, 3);
  last.statements.forEach((shown, at) => {
    const told = done.statements[at];
    for (const name of Object.keys(told)) assert.deepEqual(shown[name], told[name], name);
    assert.equal(shown.run, last.run);
    assert.ok(days.some((day) => shown.began.startsWith(`${day}T`)), shown.began);
    assert.equal(shown.cached, false);
  });
  assert.equal(last.statements[1].stdout, "24.58333\n");
  // What the engine keeps of the project: the record of the run, its output, the caches.
  worker.postMessage({ type: "files", folder: ".zeff" });
  const kept = await next("files");
  assert.ok(kept.files.includes(`.zeff/runs/${last.run}/run.json`), kept.files.join(" "));
  assert.ok(kept.files.includes(`.zeff/runs/${last.run}/output.json`));
  assert.ok(kept.files.every((file) => file.startsWith(".zeff/")));
  const held = [];
  for (const file of kept.files) {
    worker.postMessage({ type: "written", path: file });
    const written = await next("written");
    assert.equal(written.path, file);
    assert.ok(written.bytes instanceof Uint8Array, file);
    held.push([file, written.bytes]);
  }
  // The record is a record of the run, as `zeff run` writes one.
  const record = JSON.parse(new TextDecoder().decode(held.find(([file]) => file.endsWith("/run.json"))[1]));
  assert.equal(record.zeff_run, 1);
  assert.equal(record.id, last.run);
  assert.equal(record.engine.target, "web");
  assert.equal(record.engine.build, "source");
  assert.deepEqual(
    record.statements.map((statement) => statement.key),
    done.statements.map((statement) => statement.key),
  );
  await worker.terminate();
  // The page is opened again: a new worker and a new engine, given the files back.
  const again = await opened(0);
  again.worker.postMessage({ type: "file", path: "data/pay.csv", bytes: pay });
  for (const [file, kept] of held) again.worker.postMessage({ type: "file", path: file, bytes: kept });
  again.worker.postMessage({ type: "last_run", script });
  assert.deepEqual(await again.next("last_run"), last);
  assert.deepEqual(again.said, []);
  // The last run of a project with none recorded for the script, and the questions before
  // a project is opened.
  again.worker.postMessage({ type: "last_run", script: "scripts/other.zeff" });
  assert.equal((await again.next("last_run")).run, null);
  await again.worker.terminate();
  const closed = started(0);
  await closed.next("ready");
  closed.worker.postMessage({ type: "last_run", script });
  closed.worker.postMessage({ type: "files", folder: ".zeff" });
  assert.deepEqual(
    [await closed.next("error"), await closed.next("error")],
    [
      { type: "error", message: "the last run was asked for before a project was opened" },
      { type: "error", message: "the files were asked for before a project was opened" },
    ],
  );
  await closed.worker.terminate();
});

test("a second run reads its bindings from the result cache, in the same engine and after the page is opened anew", async () => {
  const script = "scripts/main.zeff";
  // Statements that take long enough to be worth keeping: 589,184 rows made of the sample data.
  const heavy =
    "let w = dataset(wages)\n" +
    "let four = w.append(w).append(w).append(w)\n" +
    "let big = four.append(four).append(four).append(four).append(four).append(four).append(four).append(four)\n" +
    "let fit = big.reg(wage ~ educ + exper + age + hours, se: hc3)\n" +
    "print(fit)\n" +
    "let top = big.sort([wage, educ, exper]).head(5)\n" +
    "top\n";
  const cached = (done) => done.statements.filter((statement) => statement.cached).map((statement) => statement.name);
  const told = (done) => ({
    ...done,
    statements: done.statements.map((statement) => ({ ...statement, cached: false })),
  });
  const run = async (project, text) => {
    project.worker.postMessage({ type: "run", script, text });
    const done = await project.next("done");
    assert.equal(done.exit_code, 0, done.stderr);
    project.said.length = 0;
    return done;
  };
  // The build is named, as an interface that knows the hash of the engine's file names it.
  const open = async (build) => {
    const project = started(0);
    await project.next("ready");
    project.worker.postMessage({ type: "data_file" });
    const data = await project.next("data_file");
    if (data.waiting) {
      project.worker.postMessage({ type: "supply_data", bytes: readFileSync(path.join(files, data.name)) });
      await project.next("data_file");
    }
    project.worker.postMessage({ type: "open", name: "demo", cancel: new SharedArrayBuffer(4), build });
    await project.next("opened");
    return project;
  };
  const project = await open("a1b2c3d4");
  const first = await run(project, heavy);
  assert.deepEqual(cached(first), []);
  assert.match(first.stdout, /N = 580,640/);
  // The second run computes neither the fit nor the sort, and tells what the first told.
  const second = await run(project, heavy);
  assert.ok(cached(second).includes("fit"), cached(second).join(" "));
  assert.ok(cached(second).includes("top"), cached(second).join(" "));
  assert.deepEqual(told(second), told(first));
  // What it shows is the same too: the fit printed at another width, and the frame.
  project.worker.postMessage({ type: "print", statement: 5, width: 60 });
  const narrow = await project.next("printed");
  assert.match(narrow.stdout, /reg: wage ~ educ/);
  project.worker.postMessage({ type: "frame", name: "top" });
  const top = await project.next("frame");
  assert.ok(top.bytes.byteLength > 0);
  // The fit is changed: the frame under it is read, and the fit computed.
  const changed = heavy.replace("se: hc3", "se: hc2");
  const third = await run(project, changed);
  assert.ok(cached(third).includes("big") || cached(third).includes("four"), cached(third).join(" "));
  assert.ok(!cached(third).includes("fit"));
  assert.ok(cached(third).includes("top"));
  // Before anything runs, the engine says which results of the last output still stand
  // and which a run would read from the cache. The last output is of the changed script.
  const standing = async (project, text) => {
    project.worker.postMessage({ type: "standing", script, text });
    const answer = await project.next("standing");
    assert.equal(answer.checked, true);
    return answer.statements;
  };
  const asIs = await standing(project, changed);
  assert.ok(asIs.every((statement) => statement.stands), JSON.stringify(asIs));
  assert.deepEqual(asIs.map((statement) => statement.key), third.statements.map((statement) => statement.key));
  // The first text again: its fit is not the fit of the last output, and the print reads
  // it; a run would read that fit all the same, since the first run kept it.
  const back = await standing(project, heavy);
  assert.deepEqual(
    back.filter((statement) => !statement.stands).map((statement) => [statement.index, statement.reasons]),
    [
      [4, [{ what: "statement" }]],
      [5, [{ what: "reads", index: 4, line: 4, name: "fit" }]],
    ],
  );
  assert.equal(back[3].kept, true);
  assert.equal(back[3].key, first.statements[3].key);
  const afterAsking = await run(project, heavy);
  assert.deepEqual(
    cached(afterAsking),
    back.filter((statement) => statement.kept).map((statement) => statement.name),
  );
  // The page keeps the project's working files and is opened anew, by the same build.
  project.worker.postMessage({ type: "files", folder: ".zeff" });
  const kept = await project.next("files");
  assert.ok(kept.files.some((file) => file.startsWith(".zeff/cache/results/")), kept.files.join(" "));
  const held = [];
  for (const file of kept.files) {
    project.worker.postMessage({ type: "written", path: file });
    held.push([file, (await project.next("written")).bytes]);
  }
  await project.worker.terminate();
  const again = await open("a1b2c3d4");
  for (const [file, bytes] of held) again.worker.postMessage({ type: "file", path: file, bytes });
  const fourth = await run(again, heavy);
  assert.ok(cached(fourth).includes("fit"), cached(fourth).join(" "));
  assert.ok(cached(fourth).includes("top"));
  assert.deepEqual(told(fourth), told(first));
  await again.worker.terminate();
  // Another build takes nothing of what this one kept.
  const other = await open("ffff0000");
  for (const [file, bytes] of held) other.worker.postMessage({ type: "file", path: file, bytes });
  const fifth = await run(other, heavy);
  assert.deepEqual(cached(fifth), []);
  assert.equal(fifth.stdout, first.stdout);
  await other.worker.terminate();
});

test("a run is cancelled between two steps through the flag the two sides share", async () => {
  const { worker, next, flag } = await opened(0);
  worker.postMessage({
    type: "run",
    script: "scripts/main.zeff",
    text: 'print("started")\nfor i in 1..200000 {\n    let rows = dataset(wages).where(year == 2015).n_rows()\n}\nprint("never")\n',
  });
  // The loop is under way: the worker is computing and reads no message, so the interface
  // writes the flag.
  await next("pass");
  Atomics.store(flag, 0, 1);
  const done = await next("done");
  assert.equal(done.exit_code, 1);
  assert.equal(done.stdout, "started\n");
  assert.match(done.stderr, /^error\[Z0705\]: the run was cancelled before pass \d+ of this loop\n/);
  // The flag is the interface's: cleared, the next run goes to its end.
  Atomics.store(flag, 0, 0);
  worker.postMessage({ type: "run", script: "scripts/main.zeff", text: "print(1 + 1)\n" });
  const again = await next("done");
  assert.equal(again.exit_code, 0);
  assert.equal(again.stdout, "2\n");
  await worker.terminate();
});

test("the window has a memory budget by default, and the project's own comes first", async () => {
  // A device said to have 4 MB: the budget is half of it, and the shipped wages file,
  // 875 kB counted five times, does not fit.
  const text = 'let w = import("zeff:wages.csv")\nprint(w.n_rows())\n';
  const small = await opened(4_000_000);
  small.worker.postMessage({ type: "run", script: "scripts/main.zeff", text });
  const refused = await small.next("done");
  assert.equal(refused.exit_code, 1);
  assert.match(
    refused.stderr,
    /error\[Z0704\]: this statement may need 4\.4 MB of memory, more than the budget of 2\.0 MB/,
  );
  // The project sets its own budget in zeff.toml, which comes before the default.
  const manifest = `[project]\nname = "demo"\nzeff = "${small.ready.version}"\nedition = "preview"\nmemory = "64MB"\n`;
  small.worker.postMessage({ type: "file", path: "zeff.toml", bytes: bytes(manifest) });
  small.worker.postMessage({ type: "run", script: "scripts/main.zeff", text });
  const ran = await small.next("done");
  assert.equal(ran.exit_code, 0, ran.stderr);
  assert.equal(ran.stdout, "18412\n");
  await small.worker.terminate();
  // A device that reports nothing has the largest default, where the file fits.
  const unknown = await opened(0);
  unknown.worker.postMessage({ type: "run", script: "scripts/main.zeff", text });
  assert.equal((await unknown.next("done")).exit_code, 0);
  await unknown.worker.terminate();
});

test("a frame of the last run is passed to the interface as an Arrow stream, not copied", async () => {
  const { worker, said, next } = await opened(0);
  worker.postMessage({
    type: "run",
    script: "scripts/main.zeff",
    text: 'let pay = frame(region = ["north", "south", "north"], wage = [23.5, NA, 31.25])\nlet n = pay.n_rows()\n',
  });
  const done = await next("done");
  assert.equal(done.exit_code, 0, done.stderr);
  // The outcome lists the frames the run's bindings hold; a number is no frame.
  assert.deepEqual(done.frames, [{ name: "pay", rows: 3, variables: 2 }]);
  said.length = 0;
  worker.postMessage({ type: "frame", name: "pay" });
  const frame = await next("frame");
  assert.equal(frame.name, "pay");
  // The bytes are the interface's now: a plain buffer of its own, holding an Arrow stream,
  // which begins with the mark of a message that follows.
  assert.ok(frame.bytes instanceof Uint8Array);
  assert.ok(frame.bytes.byteLength > 200, `only ${frame.bytes.byteLength} bytes`);
  assert.deepEqual([...frame.bytes.subarray(0, 4)], [0xff, 0xff, 0xff, 0xff]);
  assert.ok(!(frame.bytes.buffer instanceof SharedArrayBuffer));
  // The names of the variables are in the stream's schema.
  const text = new TextDecoder("latin1").decode(frame.bytes);
  assert.ok(text.includes("region") && text.includes("wage"));
  // A name that holds no frame is answered; and the worker, which checks that the buffer left
  // it, has said nothing else: the frame was passed, not copied.
  worker.postMessage({ type: "frame", name: "n" });
  assert.deepEqual(await next("error"), { type: "error", message: "no frame called `n` in the last run" });
  assert.deepEqual(said, []);
  await worker.terminate();
});

test("a plot of the last run is drawn at a size without a new run, and given as its scene", async () => {
  const { worker, said, next } = await opened(0);
  worker.postMessage({
    type: "run",
    script: "scripts/main.zeff",
    text: 'let d = frame(x = [1.0, 2, 3, 4, 5, 6], y = [2.0, 1, 4, 3, 6, 5])\nlet p = d.scatter(x, y)\nd.histogram(x, bins: 3)\nlet n = d.n_rows()\n',
  });
  const done = await next("done");
  assert.equal(done.exit_code, 0, done.stderr);
  // The outcome says of each statement what its result is and what it reads.
  assert.equal(done.statements.length, 4);
  assert.deepEqual(
    done.statements.map((s) => [s.index, s.line, s.name, s.type, s.rows, s.columns, s.reads]),
    [
      [1, 1, "d", "Frame", 6, 2, []],
      [2, 2, "p", "Plot", null, null, [1]],
      [3, 3, null, "Plot", null, null, [1]],
      [4, 4, "n", "Int", null, null, [1]],
    ],
  );
  // The outcome lists the plots the statements made: one a `let` binds, one a statement gives.
  // Neither has a theme of its script's: an interface draws such a plot in the theme it chooses.
  assert.deepEqual(done.plots, [
    { index: 0, name: "p", line: 2, kind: "points", theme: "journal", themed: false },
    { index: 1, name: null, line: 3, kind: "bars", theme: "journal", themed: false },
  ]);
  const before = said.length;
  // The pane's size in points, twice: each answer is the plot at that size, and no run is made.
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300 });
  const small = await next("plot");
  assert.deepEqual([small.index, small.width, small.height, small.theme], [0, 420, 300, "journal"]);
  assert.ok(small.svg.includes("<svg ") && small.svg.trimEnd().endsWith("</svg>"), small.svg.slice(0, 80));
  worker.postMessage({ type: "plot", index: 0, width: 840, height: 600, theme: "minimal" });
  const large = await next("plot");
  assert.deepEqual([large.width, large.height, large.theme], [840, 600, "minimal"]);
  assert.notEqual(large.svg, small.svg);
  // The theme for a screen, light, dark and light again: the same plot turned without a run,
  // the first and the third the same picture.
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, theme: "screen" });
  const light = await next("plot");
  assert.deepEqual([light.theme, light.mode], ["screen", undefined]);
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, theme: "screen", mode: "dark" });
  const dark = await next("plot");
  assert.deepEqual([dark.theme, dark.mode], ["screen", "dark"]);
  assert.ok(dark.svg.includes("#15171D") && !light.svg.includes("#15171D"));
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, theme: "screen", mode: "light" });
  assert.equal((await next("plot")).svg, light.svg);
  // The dark form is that theme's alone.
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, theme: "journal", mode: "dark" });
  assert.match((await next("error")).message, /is the dark form of `screen`/);
  // The same plot as data: its scales, and the marks of its layer in the units of the data.
  worker.postMessage({ type: "scene", index: 0 });
  const scene = await next("scene");
  assert.equal(scene.index, 0);
  assert.equal(typeof scene.scene.zeff_scene, "number");
  assert.ok(Array.isArray(scene.scene.scales) && scene.scene.scales.length >= 2);
  assert.ok(Array.isArray(scene.scene.panels) && scene.scene.panels.length === 1);
  // The same plot as a viewer looks at it, still without a run: within limits along `x`
  // with `y` fitted to the rows in sight, and the frame of the layout beside the picture.
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, view: {} });
  const framed = await next("plot");
  assert.equal(framed.svg, small.svg);
  assert.equal(small.frame, undefined);
  assert.equal(framed.frame.coord, "cartesian");
  assert.equal(framed.frame.panels.length, 1);
  assert.deepEqual(framed.frame.limits, { x: null, y: null });
  assert.deepEqual(
    [framed.frame.panels[0].across.scale, framed.frame.panels[0].up.scale],
    ["x", "y"],
  );
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, view: { x: [1.5, 4.5], fit: true } });
  const zoomed = await next("plot");
  assert.notEqual(zoomed.svg, small.svg);
  // Rows 2, 3 and 4 are in sight, their `y` 1, 4 and 3: from 1 to 4, a twentieth of 3 beyond.
  assert.deepEqual(zoomed.frame.limits, { x: [1.5, 4.5], y: [0.85, 4.15] });
  assert.deepEqual(zoomed.frame.panels[0].across.limits, [1.5, 4.5]);
  worker.postMessage({ type: "scene", index: 0, view: { x: [1.5, 4.5], fit: true } });
  const seen = await next("scene");
  assert.deepEqual(seen.scene.scales.find((scale) => scale.id === "y").limits, [0.85, 4.15]);
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, view: { x: [4, 1] } });
  assert.match((await next("error")).message, /the lower below the upper/);
  // What a statement printed, made again at another width: the frame of six rows is printed
  // by statement 3 as a plot's line, and a `let` printed nothing.
  worker.postMessage({ type: "print", statement: 1, width: 60 });
  const silent = await next("printed");
  assert.deepEqual([silent.statement, silent.width, silent.stdout], [1, 60, ""]);
  worker.postMessage({ type: "print", statement: 3, width: 60 });
  const printed = await next("printed");
  assert.equal(printed.statement, 3);
  assert.ok(printed.stdout.length > 0 && printed.stdout.endsWith("\n"), printed.stdout);
  worker.postMessage({ type: "print", statement: 9, width: 60 });
  assert.match((await next("error")).message, /none is numbered 9/);
  // A pane too small for the plot's labels, a theme there is not, a plot there is not: each
  // is answered, and the size is said to be at fault where it is.
  worker.postMessage({ type: "plot", index: 0, width: 40, height: 30 });
  const tiny = await next("error");
  assert.equal(tiny.of_size, true);
  assert.match(tiny.message, /too small for this plot/);
  worker.postMessage({ type: "plot", index: 0, width: 420, height: 300, theme: "dark" });
  assert.match((await next("error")).message, /is no theme of a plot/);
  worker.postMessage({ type: "scene", index: 5 });
  assert.match((await next("error")).message, /no plot numbered 5/);
  // Nothing was run for any of it: no step of a run was told.
  assert.equal(said.slice(before).filter((message) => ["started", "finished", "done"].includes(message.type)).length, 0);
  await worker.terminate();
});

test("the statement that stopped a run carries its error, with the chain as fields", async () => {
  const { worker, next } = await opened(0);
  worker.postMessage({
    type: "run",
    script: "scripts/main.zeff",
    text: '/// Half of a positive number.\nfn half(x: Float) -> Float {\n    assert(x > 0, "a positive number is needed")\n    x / 2\n}\nlet two = half(4.0)\nlet halves = [for x in [3.0, -1.0, 5.0] { half(x) }]\nprint("never")\n',
  });
  const done = await next("done");
  assert.equal(done.exit_code, 1);
  // The message is as a run prints it: one line for the call, none for the pass.
  assert.match(done.stderr, /= in: `half\(x: -1\)`, called at scripts\/main\.zeff:7:43/);
  assert.deepEqual(
    done.statements.map((s) => [s.index, s.ran, s.error === null]),
    [
      [1, true, true],
      [2, true, false],
      [3, false, true],
    ],
  );
  const error = done.statements[1].error;
  assert.equal(error.code, "Z0001");
  assert.equal(error.message, "a positive number is needed");
  assert.deepEqual(error.span, { line: 3, column: 5, end_line: 3, end_column: 11 });
  assert.deepEqual(error.trace, ["`half(x: -1)`, called at scripts/main.zeff:7:43"]);
  // The chain, the innermost first: the call with what it was given, then the pass.
  assert.deepEqual(error.chain, [
    { kind: "call", function: "half", given: [{ name: "x", value: "-1" }], file: "scripts/main.zeff", line: 7, column: 43 },
    { kind: "pass", pass: 2, of: 3, variable: "x", value: "-1", file: "scripts/main.zeff", line: 7, column: 19 },
  ]);
  await worker.terminate();
});

test("a message the worker cannot act on is answered, not passed over", async () => {
  const { worker, said, next } = started(0);
  await next("ready");
  worker.postMessage({ type: "run", script: "scripts/main.zeff", text: "print(1)\n" });
  worker.postMessage({ type: "file", path: "data/x.csv", bytes: new Uint8Array() });
  worker.postMessage({ type: "dance" });
  const answers = [await next("error"), await next("error"), await next("error")];
  assert.deepEqual(answers, [
    { type: "error", message: "a run was asked for before a project was opened" },
    { type: "error", message: "a file was sent before a project was opened" },
    { type: "error", message: "no such message: dance" },
  ]);
  assert.deepEqual(said, []);
  await worker.terminate();
});

test("a code is explained and the codes are listed, with no project open", async () => {
  const { worker, next } = started(0);
  await next("ready");
  worker.postMessage({ type: "explain", code: "Z0101" });
  const explained = await next("explained");
  assert.equal(explained.page.code, "Z0101");
  assert.equal(explained.page.kind, "error");
  assert.equal(explained.page.title, "no such name");
  assert.equal(explained.page.link, "zeff://explain/Z0101");
  if (explained.page.waiting) {
    // A build that keeps its texts apart has the title of a code's page from the start, and
    // says where the rest is, in the words a function's page says it with (open decision
    // #481, point 2). The whole pages are compared once the help file is given, further down.
    assert.match(explained.page.waiting, /^The rest of this page is in the help file/);
    assert.deepEqual(explained.page.causes, []);
    assert.deepEqual(explained.page.example, []);
    assert.equal(
      explained.page.text,
      "Z0101: no such name\n\nTHE REST OF THIS PAGE\n    The rest of this page is in the help file of this build, which the engine has not been given\n    yet.\n",
    );
    assert.equal(explained.page.markdown, "# Z0101: no such name");
  } else {
    assert.ok(explained.page.causes.length > 0);
    assert.match(explained.page.example[0], /^> /);
    assert.match(explained.page.text, /^Z0101: no such name\n\nMEANING\n/);
    assert.match(explained.page.markdown, /^# Z0101: no such name\n/);
  }
  // By the link a diagnostic carries: the same page.
  worker.postMessage({ type: "explain", code: "zeff://explain/Z0101" });
  assert.deepEqual((await next("explained")).page, explained.page);
  worker.postMessage({ type: "explain", code: "Z9999" });
  assert.deepEqual(await next("error"), { type: "error", message: "no code `Z9999` has an explained page" });
  worker.postMessage({ type: "explain" });
  assert.deepEqual(await next("error"), { type: "error", message: "no code `` has an explained page" });
  worker.postMessage({ type: "codes" });
  const listed = await next("codes");
  assert.equal(listed.families[0].name, "Z00xx");
  const all = listed.families.flatMap((family) => family.codes);
  assert.ok(all.length > 100);
  assert.ok(all.some((entry) => entry.code === "W1007" && entry.kind === "warning"));
  await worker.terminate();
});

test("a problem is reported for the interface to show, and nothing is written", async () => {
  const { worker, next } = await opened(0);
  worker.postMessage({ type: "file", path: "data/pay.csv", bytes: bytes("id,wage\n1,23.5\n2,19\n3,31.25\n") });
  const text = 'let pay = import("data/pay.csv")\nprint("between")\npay.mean(wagee)\n';
  worker.postMessage({ type: "report", script: "scripts/main.zeff", text });
  const report = await next("report");
  assert.match(report.name, /^main-Z0101-[0-9a-f]{8}\.md$/);
  assert.equal(report.kind, "error");
  assert.equal(report.code, "Z0101");
  assert.deepEqual([report.kept, report.of, report.reduced], [2, 3, true]);
  assert.deepEqual(report.files, ["data/pay.csv"]);
  assert.match(report.text, /^# Zeff bug report: an error, Z0101\n/);
  assert.match(report.text, /- platform: WebAssembly, in a browser\n/);
  assert.ok(!report.text.includes("31.25"));
  // A result believed wrong, with its reference.
  const fine = 'let pay = import("data/pay.csv")\npay.mean(wage)\n';
  worker.postMessage({
    type: "report",
    script: "scripts/main.zeff",
    text: fine,
    line: 2,
    reference: { name: "r.txt", text: "[1] 24.58333\n" },
  });
  const wrong = await next("report");
  assert.equal(wrong.kind, "wrong result");
  assert.equal(wrong.code, null);
  assert.match(wrong.text, /\[1\] 24\.58333/);
  // Nothing to report.
  worker.postMessage({ type: "report", script: "scripts/main.zeff", text: fine });
  const none = await next("error");
  assert.match(none.message, /^the script ran without an error: there is nothing to report/);
  await worker.terminate();
});

// The help pages of the browser's build (open decision #384, point 2). The build keeps of
// each page what a start needs and takes the whole pages from the help file of the same
// build, which a native build of the same sources wrote. The test is the same for a build
// that has its pages inside, which waits for none and takes no file.
test("the help file is asked for by name, refused from another build, and gives every page as the engine prints it", async () => {
  const folder = files;
  const printed = JSON.parse(readFileSync(path.join(folder, "printed.json"), "utf8"));
  assert.ok(printed.pages.length > 250, "every function and dataset has its page");
  const { worker, said, next } = started(0);
  await next("ready");
  const ask = async (message, type) => {
    worker.postMessage(message);
    return next(type);
  };

  // The name carries the version and the digest of the pages: the build under test and the
  // native build that wrote the folder are of the same sources, so they name the same file.
  const before = await ask({ type: "help_file" }, "help_file");
  assert.equal(before.name, printed.file);
  assert.match(before.name, /^zeff-help-\d+\.\d+\.\d+(-[a-z0-9.]+)?-[0-9a-f]{16}\.txt$/);
  const file = readFileSync(path.join(folder, before.name));

  if (before.waiting === 0) {
    assert.deepEqual(await ask({ type: "supply_help", bytes: file }, "error"), {
      type: "error",
      message: "this engine has its help pages inside and takes no help file",
    });
  } else {
    // Every page given with the engine's macro waits, and until the file comes a page is
    // what the engine has of it: the header, the usage, the arguments, and where the rest is.
    assert.ok(before.waiting > 250, `${before.waiting} pages wait`);
    const short = await ask({ type: "help", name: "mean" }, "help");
    assert.match(short.text, /^mean: Mean of a variable /);
    assert.match(short.text, /\nUSAGE\n/);
    assert.match(short.text, /\nARGUMENTS\n/);
    assert.match(
      short.text,
      /\nTHE REST OF THIS PAGE\n {4}The rest of this page is in the help file of this build, which the engine has not been given yet\.\n$/,
    );
    assert.doesNotMatch(short.text, /\nEXAMPLES\n/);
    assert.match(short.page.waiting, /^The rest of this page is in the help file/);
    assert.deepEqual(short.page.examples, []);
    // The other texts of Help wait with the pages (open decision #481, point 2): the page
    // of every explained code, of which the engine has the title.
    assert.ok(before.waiting > 250 + printed.codes.length, `${before.waiting} wait`);
    const title = await ask({ type: "explain", code: "Z0103" }, "explained");
    assert.equal(title.page.title, "no such function");
    assert.match(title.page.waiting, /^The rest of this page is in the help file/);
    assert.match(title.page.text, /^Z0103: no such function\n\nTHE REST OF THIS PAGE\n/);

    // The two indexes are whole from the start: the list of methods with the call of each,
    // and the list of the language's pages with the words each is found by. A page of them
    // has what its index lists and says where the rest is (release 0.12.0, step 3b).
    assert.ok(printed.records.length > 100, "the two indexes and every page of them");
    for (const one of printed.records) {
      const got = await ask({ type: "help", name: one.ask }, "help");
      if (one.ask === "methods" || one.ask === "language") {
        assert.deepEqual(got, one.record, `the index ${one.ask}`);
        continue;
      }
      assert.equal(got.kind, one.record.kind, `the kind of ${one.ask}`);
      assert.equal(got.page.name, one.record.page.name);
      assert.equal(got.page.summary, one.record.page.summary);
      assert.match(got.page.waiting, /^The rest of this page is in the help file/, one.ask);
      assert.deepEqual(got.page.about, []);
      assert.deepEqual(got.page.example, { code: [], output: [] });
      assert.match(got.text, /\nTHE REST OF THIS PAGE\n/);
      if (got.kind === "method") assert.equal(got.page.call, one.record.page.call);
      else assert.deepEqual(got.page.words, one.record.page.words);
    }
    // A word of the language finds its page before the file is there, as after.
    const loop = await ask({ type: "help", name: "for" }, "help");
    assert.equal(loop.kind, "language_page");
    assert.match(loop.page.waiting, /^The rest of this page/);

    // A function of a later release is named with its release from the start, as the
    // checker names it; what it will do is a row's description, which the catalogue of this
    // build is without until its help file is given (release 0.12.0, step 3c).
    assert.ok(printed.later.length > 200, "the names of later releases");
    let described = 0;
    for (const one of printed.later) {
      const got = await ask({ type: "help", name: one.ask }, "help");
      assert.equal(got.kind, one.record.kind, `the kind of ${one.ask}`);
      assert.equal(got.notes.length, one.record.notes.length, one.ask);
      got.notes.forEach((note, at) => {
        const whole = one.record.notes[at];
        assert.equal(note.about, whole.about);
        // The line of a function has its description after a colon; a package's line, which
        // says when its first function arrives, has none and is whole from the start.
        const line = whole.text.match(
          /^(.* arrives with (?:release \d+\.\d+(?:\.\d+)?|a release after 1\.0)(?:, in the `\w+` package)?): ./,
        );
        if (note.about !== "later" || !line) return assert.deepEqual(note, whole);
        described += 1;
        assert.equal(
          note.text,
          `${line[1]}. What it will do is in the help file of this build, which the engine has not been given yet.`,
          one.ask,
        );
      });
    }
    assert.ok(described > 200, `${described} lines wait for a description`);

    // A file whose page of a code is another: one letter of its Meaning. Nothing is taken.
    const otherText = Uint8Array.from(file);
    const inText = file.indexOf("## Meaning\n") + "## Meaning\n".length;
    otherText[inText] = otherText[inText] === 0x41 ? 0x42 : 0x41;
    assert.match(
      (await ask({ type: "supply_help", bytes: otherText }, "error")).message,
      /^the help file is of another build of Zeff: its text `[ZW]\d{4}` \(code\) is not the text of this engine$/,
    );
    // A file without its last text.
    const lastText = file.lastIndexOf("\ntext ") + 1;
    assert.match(
      (await ask({ type: "supply_help", bytes: file.subarray(0, lastText) }, "error")).message,
      /^the help file is of another build of Zeff: it has no text `\S+` \(\w+\)$/,
    );
    assert.deepEqual(await ask({ type: "help_file" }, "help_file"), before);

    // A file of another build: one letter of one page is another letter. Nothing is taken.
    const other = Uint8Array.from(file);
    const at = file.indexOf("## Description\n") + "## Description\n".length;
    other[at] = other[at] === 0x41 ? 0x42 : 0x41;
    const refused = await ask({ type: "supply_help", bytes: other }, "error");
    assert.match(
      refused.message,
      /^the help file is of another build of Zeff: its page of `[a-z]+::\w+` is not the page of this engine$/,
    );
    // A file cut short, a file without one of the pages, and bytes that are no help file.
    assert.match(
      (await ask({ type: "supply_help", bytes: file.subarray(0, file.length - 10) }, "error")).message,
      /^the help file is cut short in its page \d+$/,
    );
    const second = file.indexOf("\npage ", 30) + 1;
    const without = Buffer.concat([file.subarray(0, 18), file.subarray(second)]);
    assert.match(
      (await ask({ type: "supply_help", bytes: without }, "error")).message,
      /^the help file is of another build of Zeff: it has no page of `[a-z]+::\w+`$/,
    );
    assert.deepEqual(await ask({ type: "supply_help", bytes: new Uint8Array([1, 2, 3]) }, "error"), {
      type: "error",
      message: "this is not a help file of Zeff",
    });
    assert.deepEqual(await ask({ type: "help_file" }, "help_file"), before);

    // The file of this build is taken, and given again it changes nothing.
    const after = await ask({ type: "supply_help", bytes: file }, "help_file");
    assert.deepEqual(after, { type: "help_file", name: before.name, waiting: 0 });
    assert.deepEqual(await ask({ type: "supply_help", bytes: file }, "help_file"), after);
  }

  // Every page, asked for as `zeff help` is asked, is the page the native engine prints.
  for (const page of printed.pages) {
    const got = await ask({ type: "help", name: page.ask }, "help");
    assert.equal(got.text, page.text, `the page of ${page.ask}`);
    assert.ok(got.page.examples?.length > 0 || got.kind === "functions", `the parts of ${page.ask}`);
    assert.ok(!got.page.waiting, `the whole page of ${page.ask}`);
  }
  assert.match(
    (await ask({ type: "help", name: "no_such_function" }, "error")).message,
    /^no function or package is called `no_such_function`\. /,
  );
  // Every explained code's page is the record the native engine writes for it, and
  // `zeff help <code>` prints the page.
  assert.ok(printed.codes.length >= 175, "every explained code has its page");
  for (const code of printed.codes) {
    const got = await ask({ type: "explain", code: code.code }, "explained");
    assert.deepEqual(got.page, code.page, `the page of ${code.code}`);
    assert.ok(got.page.causes.length > 0 && !got.page.waiting, `the whole page of ${code.code}`);
    const asHelp = await ask({ type: "help", name: code.code }, "help");
    assert.equal(asHelp.text, code.page.text, `zeff help ${code.code}`);
  }
  // What is said of a function of a later release is what the native engine says.
  for (const one of printed.later) {
    const got = await ask({ type: "help", name: one.ask }, "help");
    assert.deepEqual(got, one.record, `the record of ${one.ask}`);
  }
  // The two indexes and every page of them are the records the native engine writes.
  for (const one of printed.records) {
    const got = await ask({ type: "help", name: one.ask }, "help");
    assert.deepEqual(got, one.record, `the record of ${one.ask}`);
    assert.ok(!got.page?.waiting, `the whole page of ${one.ask}`);
  }
  assert.deepEqual(said, []);
  await worker.terminate();
});

// The sample datasets of the browser's build (open decision #384, point 2). The build knows
// each dataset's variables from the start and takes the data from the sample data file of
// the same build. Until then a script that reads a sample dataset is told that the data have
// not arrived (Z0721). A build that has its data inside never waits and takes no file.
test("the sample data file is asked for by name, refused from another build, and then every dataset reads", async () => {
  const printed = JSON.parse(readFileSync(path.join(files, "printed.json"), "utf8"));
  const { worker, said, next } = started(0);
  await next("ready");
  const ask = async (message, type) => {
    worker.postMessage(message);
    return next(type);
  };
  const run = (text) => ask({ type: "run", script: "scripts/main.zeff", text }, "done");
  const before = await ask({ type: "data_file" }, "data_file");
  assert.equal(before.name, printed.data);
  assert.match(before.name, /^zeff-data-\d+\.\d+\.\d+(-[a-z0-9.]+)?-[0-9a-f]{16}\.bin$/);
  const file = readFileSync(path.join(files, before.name));
  worker.postMessage({ type: "open", name: "demo", cancel: new SharedArrayBuffer(4) });
  await next("opened");
  const rows = 'print(dataset(wages).n_rows())\nprint(import("zeff:wages.csv").n_rows())\nprint(dataset(sleep).n_rows())\n';

  if (!before.waiting) {
    assert.deepEqual(await ask({ type: "supply_data", bytes: file }, "error"), {
      type: "error",
      message: "this engine has its sample data inside and takes no sample data file",
    });
  } else {
    // What the engine knows without the data: the listing, with each dataset's shape and size.
    const listed = await run("datasets()\n");
    assert.equal(listed.exit_code, 0, listed.stderr);
    assert.match(listed.stdout, / {2}wages {11}18,412 × 11 {3}synthetic {3}CC0-1\.0\n/);
    // A script that needs the data is told that they have not arrived, by name and by file.
    const early = await run(rows);
    assert.equal(early.exit_code, 1);
    assert.match(early.stderr, /^error\[Z0721\]: the sample dataset `wages` has not arrived yet\n/);
    const by_file = await run('let w = import("zeff:wages.csv")\n');
    assert.match(by_file.stderr, /^error\[Z0721\]: the sample file `zeff:wages\.csv` has not arrived yet\n/);

    // A file of another build: one byte of one dataset is another byte. Nothing is taken.
    const other = Uint8Array.from(file);
    other[file.length - 100] ^= 1;
    assert.deepEqual(await ask({ type: "supply_data", bytes: other }, "error"), {
      type: "error",
      message:
        "the sample data file is of another build of Zeff: its `wages.arrow` is not the file of this engine",
    });
    assert.match(
      (await ask({ type: "supply_data", bytes: file.subarray(0, file.length - 10) }, "error")).message,
      /^the sample data file is cut short in its file 19$/,
    );
    assert.deepEqual(await ask({ type: "supply_data", bytes: new Uint8Array([1, 2, 3]) }, "error"), {
      type: "error",
      message: "this is not a sample data file of Zeff",
    });
    assert.deepEqual(await ask({ type: "data_file" }, "data_file"), before);
    assert.equal((await run(rows)).exit_code, 1);

    // The file of this build is taken, and given again it changes nothing.
    const after = await ask({ type: "supply_data", bytes: file }, "data_file");
    assert.deepEqual(after, { type: "data_file", name: before.name, waiting: false });
    assert.deepEqual(await ask({ type: "supply_data", bytes: file }, "data_file"), after);
  }

  const read = await run(rows);
  assert.equal(read.exit_code, 0, read.stderr);
  assert.equal(read.stdout, "18412\n18412\n20\n");
  await worker.terminate();
});

// The readers of the browser's build (risk R4; release 0.11.0, step 19b). The build leaves the
// heavy readers of `import` out of its own file and takes them from the readers' file of the
// same build, a WebAssembly file of its own that this worker starts. Until it is given, a
// script that imports a Parquet file is told that the reader has not arrived (Z0723). Then
// every file reads to what the native engine reads: the same print, the same notes, and the
// same frame, byte for byte. A build that has its readers inside never waits and takes no file.
test("the readers' file is asked for by name, refused from another build, and then every file reads as the native engine reads it", async () => {
  const expected = JSON.parse(readFileSync(path.join(files, "printed.json"), "utf8")).readers;
  assert.ok(expected, "`xtask browser-files` was given the readers' file with `--readers`");
  assert.ok(expected.cases.length >= 25, `${expected.cases.length} files`);
  const { worker, said, next } = started(0);
  await next("ready");
  const ask = async (message, type) => {
    worker.postMessage(message);
    return next(type);
  };
  const run = (text) => ask({ type: "run", script: "scripts/main.zeff", text }, "done");
  const put = (name) =>
    worker.postMessage({
      type: "file",
      path: `data/${name}`,
      bytes: readFileSync(path.join(files, "readers/files", name)),
    });
  const before = await ask({ type: "readers_file" }, "readers_file");
  assert.equal(before.name, expected.file);
  assert.match(before.name, /^zeff-readers-\d+\.\d+\.\d+(-[a-z0-9.]+)?-[0-9a-f]{16}\.wasm$/);
  const file = readFileSync(path.join(files, before.name));
  worker.postMessage({ type: "open", name: "demo", cancel: new SharedArrayBuffer(4) });
  await next("opened");
  const parquet = 'print("before")\nlet d = import("data/r_frame_snappy.parquet")\nprint(d.n_rows())\n';

  if (!before.waiting) {
    assert.deepEqual(await ask({ type: "supply_readers", bytes: file }, "error"), {
      type: "error",
      message: "this engine has its readers inside and takes no readers' file",
    });
  } else {
    // A Parquet file put into the project: the interface is told at once that the readers are
    // wanted, and by what name to fetch them. A file of text is not theirs.
    put("r_frame_snappy.parquet");
    assert.deepEqual(await next("readers_wanted"), {
      type: "readers_wanted",
      name: before.name,
      path: "data/r_frame_snappy.parquet",
    });
    worker.postMessage({ type: "file", path: "data/plain.csv", bytes: bytes("x\n1\n") });
    // A script that needs the readers is told that they have not arrived, at the run: the
    // check lets it pass, and what comes before the import is done.
    const early = await run(parquet);
    assert.equal(early.exit_code, 1);
    assert.equal(early.stdout, "before\n");
    assert.match(early.stderr, /^error\[Z0723\]: the reader of Parquet files has not arrived yet\n/);
    assert.equal(early.statements[1].error.code, "Z0723");
    // The run stopped for want of the readers' file, so the interface is asked for it again,
    // this time without a path.
    assert.deepEqual(await next("readers_wanted"), {
      type: "readers_wanted",
      name: before.name,
      path: null,
    });
    // An Arrow file is theirs too, however it is packed (release 0.12.0, step 11; open
    // decision #454): a stop of the Arrow reader on a damaged batch then ends the readers
    // and not the engine. The interface is told when such a file is put into the project,
    // and a script that imports it sooner is told that the readers have not arrived.
    for (const name of ["r_frame_zstd.arrow", "r_frame_plain.arrow"]) {
      put(name);
      assert.deepEqual(await next("readers_wanted"), {
        type: "readers_wanted",
        name: before.name,
        path: `data/${name}`,
      });
      const early_arrow = await run(`print("before")\nlet d = import("data/${name}")\nprint(d.n_rows())\n`);
      assert.equal(early_arrow.exit_code, 1, name);
      assert.equal(early_arrow.stdout, "before\n", name);
      assert.match(early_arrow.stderr, /^error\[Z0723\]: the reader of Arrow files has not arrived yet\n/, name);
      assert.equal((await next("readers_wanted")).path, null);
    }
    // The writer of Parquet files travels with the readers: `save` writes nothing before
    // they have come, and the interface is asked for them.
    const unsaved = await run('print("before")\nframe(x = [1, 2]).save("early.parquet")\n');
    assert.equal(unsaved.exit_code, 1);
    assert.equal(unsaved.stdout, "before\n");
    assert.match(unsaved.stderr, /^error\[Z0723\]: the writer of Parquet files has not arrived yet\n/);
    assert.equal((await next("readers_wanted")).path, null);
    assert.deepEqual(await ask({ type: "written", path: "output/early.parquet" }, "written"), {
      type: "written",
      path: "output/early.parquet",
      bytes: null,
    });
    // An Arrow file is written by the engine itself, and a file of text is read by it:
    // neither waits. The Arrow file the script wrote is read back by the readers, like any
    // other.
    const own = await run(
      'frame(x = [1, 2]).save("own.arrow")\nprint(import("data/plain.csv").n_rows() + 20)\n',
    );
    assert.equal(own.exit_code, 0, own.stderr);
    assert.equal(own.stdout, "21\n");
    const saved_own = await ask({ type: "written", path: "output/own.arrow" }, "written");
    assert.ok(saved_own.bytes !== null && saved_own.bytes.length > 0);
    const back = await run('print("before")\nprint(import("output/own.arrow").n_rows())\n');
    assert.equal(back.exit_code, 1);
    assert.equal(back.stdout, "before\n");
    // The file is of an earlier run, which a warning says first (W0704).
    assert.match(back.stderr, /\nerror\[Z0723\]: the reader of Arrow files has not arrived yet\n/);
    assert.equal(back.statements[1].error.code, "Z0723");
    assert.equal((await next("readers_wanted")).path, null);

    // The file of another build, whole: its readers are not this engine's. Nothing is taken.
    const other = readFileSync(path.join(files, expected.other));
    assert.deepEqual(await ask({ type: "supply_readers", bytes: other }, "error"), {
      type: "error",
      message: "the readers' file is of another build of Zeff: its readers are not those of this engine",
    });
    // A file cut short, a file with one byte changed, and bytes that are no readers' file.
    assert.deepEqual(
      await ask({ type: "supply_readers", bytes: file.subarray(0, file.length - 10) }, "error"),
      { type: "error", message: "the readers' file is cut short" },
    );
    const changed = Uint8Array.from(file);
    changed[file.length >> 1] ^= 1;
    assert.deepEqual(await ask({ type: "supply_readers", bytes: changed }, "error"), {
      type: "error",
      message: "the readers' file is damaged: its bytes are not those the build wrote",
    });
    assert.deepEqual(await ask({ type: "supply_readers", bytes: new Uint8Array([1, 2, 3]) }, "error"), {
      type: "error",
      message: "this is not a readers' file of Zeff",
    });
    assert.deepEqual(await ask({ type: "readers_file" }, "readers_file"), before);
    assert.equal((await run(parquet)).exit_code, 1);

    // The file of this build is taken, and given again it changes nothing.
    const after = await ask({ type: "supply_readers", bytes: file }, "readers_file");
    assert.deepEqual(after, { type: "readers_file", name: before.name, waiting: false });
    assert.deepEqual(await ask({ type: "supply_readers", bytes: file }, "readers_file"), after);
  }
  said.length = 0;

  // Every file: what the run prints and says, and the frame it binds, as the native engine
  // has them. The last file has a page on which a reader stops. That ends the readers and
  // not the engine, which says what the native engine says of the file.
  const same = async (written) => {
    put(written.name);
    const done = await run(written.script);
    const what = `${written.name}, read by ${JSON.stringify(written.script)}`;
    assert.equal(done.stderr, written.stderr, what);
    assert.equal(done.stdout, written.stdout, what);
    assert.equal(done.exit_code, written.exit_code, what);
    if (written.frame !== null) {
      const frame = await ask({ type: "frame", name: "d" }, "frame");
      assert.ok(
        Buffer.from(frame.bytes).equals(readFileSync(path.join(files, written.frame))),
        `the frame of ${what}`,
      );
    }
    // A Parquet file or a workbook the run saved: the bytes the native engine writes.
    if (written.written !== null) {
      const saved = await ask({ type: "written", path: written.written.path }, "written");
      assert.ok(saved.bytes !== null, `${written.written.path} of ${what}`);
      assert.ok(
        Buffer.from(saved.bytes).equals(readFileSync(path.join(files, written.written.file))),
        `the file ${written.written.path} of ${what}`,
      );
    }
  };
  for (const written of expected.cases) await same(written);
  // Two Parquet files, an Excel workbook and an Arrow file.
  assert.equal(expected.cases.filter((written) => written.written !== null).length, 4);
  assert.ok(expected.cases.some((written) => written.written?.path === "output/book.xlsx"));
  assert.ok(expected.cases.some((written) => written.written?.path === "output/own.arrow"));
  // Every Arrow file of the reference was read through the readers' file, and three with a
  // batch on which the Arrow reader stops, each in another way. The engine went on after
  // each, and said of each what the native engine says.
  const arrow = expected.cases.filter((written) => /\.(arrow|arrows|feather)$/.test(written.name));
  assert.ok(arrow.length >= 19, `${arrow.length} cases of Arrow files`);
  // The damaged file the nightly fuzzing found is refused by a check of the reader, in the
  // reader's own words, which cross from the readers' file as they are.
  const nightly = arrow.find((written) => written.name === "nightly_2026_12_29.arrow");
  assert.equal(nightly.exit_code, 1);
  assert.match(nightly.stderr, /^error\[Z0612\]: /);
  assert.match(nightly.stderr, /negative fixed size/);
  assert.ok(arrow.filter((written) => written.exit_code === 0 && written.frame !== null).length >= 10);
  const stopped = arrow.filter((written) => /^damaged_batch_\d\.arrow$/.test(written.name));
  assert.equal(stopped.length, 3);
  for (const written of stopped) {
    assert.equal(written.exit_code, 1, written.name);
    assert.match(written.stderr, /^error\[Z0612\]: `data\/damaged_batch_\d\.arrow` is not a whole Arrow file\n/);
    assert.match(written.stderr, /= help: the Arrow reader says: a batch of the file is not as the format says\n/);
  }
  const last = expected.cases.at(-1);
  assert.equal(last.name, "damaged_page.parquet");
  assert.match(last.stderr, /= help: the Parquet reader says: a page of the file is not as the format says\n/);
  // After the stop the readers are started afresh, and the next file reads.
  for (const written of expected.cases.slice(0, 3)) await same(written);
  // No file was wanted once the readers were there, and nothing went wrong.
  assert.deepEqual(
    said.filter((message) => message.type === "error" || message.type === "readers_wanted"),
    [],
  );
  await worker.terminate();
});
