# Zeff Engine and Project Specification

Version of this document: 17 October 2026 (audited; revisions so far: storage formats and the Parquet profile, a 1.0 limited to linear and binary models, `fe:`, `re:` and `instruments:` arguments, failure handling, file schemas, shared memory, data roots, accuracy classes, names and case rules, engine architecture, language at a glance, definitions with `=`, causal graphs, model-matrix rules, contrasts, random-number generator, interoperability, package bundle and release plan, lexical rules and limits, the command line and installation, column types and metadata, reserved types, figure rendering and source files per function) · Engine today: none; the code starts afresh at 0.1.0 (section 14)

Zeff is a statistics language for empirical and causal research. The Zeff Specification is published in two volumes with section numbers shared between them; each volume is edited directly, and the text both carry (the status paragraph and the headers) is kept identical by hand. This volume, the **Engine and Project Specification**, holds the purpose, principles and constraints (1.1 to 1.4), projects and the command line (2), packages, tiers and the engine (8), the function catalogue and the help contract (9), editor support (12), accuracy and validation (13), the build order and release plan (14) and the open decisions (15). The companion volume, the **Language Reference**, holds the language itself: the language at a glance (1.5), syntax (3), types and values (4), control flow, functions and errors (5), frames (6), the declarative forms (7), a complete analysis with its output (10), diagnostics (11) and the glossary (16). A reference to a section of the other volume says so.

**Status of this document.** The rules for the language, types, frames, formulas, results, diagnostics and projects that apply to 1.0 are normative: an implementation of Zeff 1.0 must follow them. Anything marked with a later release ("from 1.1", "after 1.0"), "proposed" or "roadmap" is a plan, not yet a requirement, and the open decisions of section 15 are unsettled. Code examples and printed outputs are illustrative: their numbers are invented, but their form is normative.

**Conformance.** Zeff has no implementation-defined, unspecified or undefined behaviour: every operation's result is fixed by this document or by the function's entry in zeff_functions.csv, and every failure is a named diagnostic (section 11 of the Language Reference). The grammar of section 3.4 of the Language Reference is normative for syntax and the prose for meaning; where two readings of this document conflict, the conformance suite (section 13) decides and the document is corrected in the next release.

---

## 1. What Zeff is

### 1.1 Users

| User | What they need from Zeff |
| --- | --- |
| Applied researchers in management, economics, organisational behaviour and operations | Causal and latent-variable methods in one language, without stitching packages together |
| Analysts who know Stata or SPSS | Short commands with options, and less boilerplate |
| Zemp users who never type code | A readable script of everything they did, which they can save and re-run |

### 1.2 Principles

Every design decision must pass these eight rules; when two conflict, the earlier one wins.

1. **Correct before fast.** A method ships only when it matches R or Stata within the tolerance of its accuracy class (section 13).
2. **Code is the canonical form.** Zemp writes Zeff and runs it; it never calls the engine directly.
3. **One statement, one analysis.** A model is one call: a formula (or, for designs such as `did`, an outcome) plus named arguments.
4. **Statistics are built in.** Frames, formulas, model blocks and results are language types, not add-ons.
5. **Reproducible by default.** A project re-runs to identical numbers on any machine; random seeds are recorded even when not given.
6. **Nothing disappears silently.** Dropped rows, skipped missing values, singletons, coercions and failed resampling draws are always reported with counts.
7. **Readable by a referee.** Someone who has never used Zeff can tell from the code what model was run.
8. **One meaning per argument.** `by:`, `cluster:`, `weights:`, `se:`, `fe:` and `re:` mean the same in every function.

### 1.3 Not goals

Zeff is not a general-purpose language (no web servers or arbitrary programs), does not copy R or Stata source syntax, has no third-party packages before 2.0 (every built-in method is validated by the project; zeff_open_decisions.md, #123), and is not a data-engineering tool.

### 1.4 Licence and technical constraints

| Area | Commitment |
| --- | --- |
| Licence | Apache 2.0 for the language and engine, decided 16 October 2026 (general information, not legal advice) |
| Engine | Rust, compiled to WebAssembly for the browser and to native code for the desktop app and command line; a project gives identical results on both |
| Data in memory | Columnar Apache Arrow buffers, shared between frames rather than copied (section 6 of the Language Reference) |
| Linear algebra | A kernel crate of Zeff's own with fixed SIMD width and block sizes, so results are bit-identical in the browser and natively (section 8.3) |
| Parallelism | From 1.1, loops, bootstraps and forest trees run in parallel on a thread pool with reproducible streams; Web Workers and WebAssembly threads in the browser. 1.0 runs each statement on one thread |
| Large data | After 1.0, estimators that need only running totals (OLS and fixed effects, through a streaming QR decomposition that keeps the accuracy of in-memory fits) stream files larger than memory |
| Dependencies | Permissive licences only (MIT, Apache 2.0, BSD); no GPL code linked into the engine |
| Cost | Every tool and library used is free. The expected costs are code signing for the desktop apps' setup files (the Apple Developer Program for macOS, and a Windows signing certificate unless a free open-source signing service is used), a domain name for the installer, documentation and registry hosts, and trademark filing for the names Zeff and Zemp (section 15; zeff_open_decisions.md, #23, #31 and #37) |
| Privacy | Data stays on the user's machine unless the user moves it; a script reaches the network only through `fetch`, in a project that sets `network = true` (section 8.6) |
| Browser limit | 32-bit WebAssembly caps memory at 4 GB; in practice about 2–3 GB of input data fits, after the engine, results and browser overhead; larger jobs go to the desktop app |

Section 1.5, the language at a glance, opens the Language Reference.

---

## 2. Projects and running code

Zeff code runs only inside a project: a folder whose `zeff.toml` pins the engine version, so a copied project re-runs unchanged on any machine.

```
schooling/
    zeff.toml          project name, engine version and data roots
    zeff.lock          exact versions and hashes of third-party packages (not before 2.0)
    scripts/main.zeff  the script `zeff run` starts from
    functions/         the project's own functions, brought in with `use`
    data/              input files
    output/            tables, plots and saved frames
    .zeff/runs/        recorded seeds, warnings, file hashes and outputs of each run
    .zeff/data.json    the data manifest: every file the scripts read, with its hash
    .zeff/schemas/     cached column names and types of each data file
    .zeff/cache/       results of earlier runs, and Arrow copies of imported files, reused while code and inputs are unchanged (section 8.7)
    .zeff/packages/    vendored copies of third-party packages, so a replication package needs no network (not before 2.0)
```

```toml
[project]
name = "schooling"
zeff = "0.1.0"
edition = "preview"   # "2027" from 1.0.0 (section 2, Editions)
memory = "3.5GB"      # optional; overrides the default browser memory budget
cache = "10GB"        # optional; the most `.zeff/cache/` may take on disk (section 8.3, point 7); 10 GB without it
network = false       # true lets `fetch` reach the network (section 8.6)
writable = ["data/derived"]   # optional; folders of the project, beside output/, that scripts may write into
run = ["scripts/clean.zeff", "scripts/fit.zeff"]   # optional; the scripts in the order `zeff run` runs them

[data]
lfs = {}                                 # always read-only; its folder on each machine is in ~/.zeff/config.toml
census = { path = "../shared/census" }   # a relative folder, the same from the project on every machine

[packages]            # not before 2.0: third-party packages by version requirement; zeff.lock records what was resolved
survival = "^1.2"
```

| Rule | What it means |
| --- | --- |
| Project only | Every script, dataset and output belongs to a project; there are no loose scripts |
| Paths from the root | `import("data/wages.csv")` resolves from the project folder; other paths are refused unless they sit under a data root. `zeff check` compares each path's case with the directory listing and reports a mismatch (Z0702), so a script that works on Windows or macOS does not fail on Linux. A script reads nothing of `.zeff/` or `.zemp/`, by the path as written or through a link (Z0719): what an earlier run left there is no input, so that a clean run of the same scripts on the same data gives the same result. A file of `output/`, or of a folder declared writable, that the run did not write itself is read with a warning naming the run that wrote it, or saying that no recorded run did (W0704); a file the run wrote earlier is read without one |
| Data roots | A folder declared under `[data]` is read with its name as a prefix, `import("lfs:wages.parquet")`, so large shared datasets are not copied into every project. Roots are read-only; each run records the hash of every file it read and warns when a file has changed since the last run. The project names the root, and each machine says where its folder lies, under `[roots]` in the user's `config.toml` (section 2.1), so that collaborators share one `zeff.toml`; a `path` in `zeff.toml` is relative to the project and the same on every machine, and an absolute one is an error (Z0713). A root is refused (Z0720) when it has no folder on this machine, or when its folder, wherever its links lead, is a whole disk, the home folder or a folder holding it, the user's Zeff folder or a folder in or above it, a folder holding the project, or a folder inside the project, which would give the project's files a second name. In the browser, the user grants access to the folder once |
| Editions | An edition is a named set of lexical and grammatical rules, reserved words, diagnostic codes, term names and printed layouts (section 3.7 of the Language Reference), as Rust's editions are. It never changes a number: results depend on the pinned engine version alone, so two editions of one script on one engine print the same estimates. All files of a project share its edition. `edition` is required; before 1.0.0 the only value is `"preview"`, which may change between minor releases, and 1.0.0 declares `"2027"`. An engine runs every edition from 2027 on; an edition it does not know is an error (Z0706) naming the engine version needed. `zeff fix --edition` rewrites a project to a newer edition and shows each changed line (section 8.3) |
| Writes | `save` and `export` write into `output/`, where a bare name goes, and into a folder of the project that `zeff.toml` names under `writable`; any other path is an error (Z0707): a path in a data root or outside the project, a path in `scripts/`, `functions/`, `.zeff/` or `.zemp/` (none of which can be declared writable), a file beside `zeff.toml`, and a path that reaches any of these through a link. So a script cannot replace its data, its own code, the project file or the engine's records and caches. A file that a run has read is never overwritten (Z0718): not by the run that read it, and not by a later run where a recorded run read the file and no recorded run wrote it. A file that a script makes is written again by any run |
| Scripts | Each file in `scripts/` is a complete program with its own bindings; scripts do not include one another, and code shared between them lives in `functions/` (section 5.3 of the Language Reference). A project of several scripts lists them once, under `run` of `[project]`, in the order they run (open decision #395): each by its path from the project folder to a script of `scripts/`, at least one, none twice (Z0713). `zeff run` with no script named then runs them in that order, and `zeff check`, the replication package and `zeff verify` follow it (section 2.1). A project that lists none is as it was, and `zeff run` alone runs `scripts/main.zeff` |
| Locked packages | Once third-party packages arrive (not before 2.0), `zeff.lock` records the exact version and content hash of every third-party package the project uses; a run uses the lock, never the requirement in `zeff.toml`, and refuses to start when an installed package differs from it (Z0703). The lock is part of the project and of every replication package (section 8.1, rule 9) |
| Recorded runs | Each run stores its seeds, warnings, file hashes, engine version, package versions and outputs in `.zeff/runs/`, with the files it read and the files it wrote and the passes of each loop a statement runs. A file of `output/` is current where the latest run of a script still in the project wrote it (its latest whole run, or a partial run after that), and stale otherwise: a table that no script makes as the scripts now stand, which a paper or a package could carry out of date. A script that reads a file another script writes is joined to it through the file and runs after it; nothing in `scripts/` says so, and `zeff check` names both (section 2.1), but for two scripts that `run` of `zeff.toml` lists with the writer first. Where the project lists its scripts, the record of each run keeps the list as it then stood (`order`) |
| Data manifest | Each run brings `.zeff/data.json` up to date: every file the project's scripts read, with its hash, its size, the scripts that read it and, for a file a script writes, that script. It holds no time, so runs on the same files leave it unchanged. A repository carries it where it leaves `data/` out, and `zeff check` compares the project with it: a file that is missing (W0707) and a file that is not the one listed (W0708) are named, so a copy of the project says which data it needs and checks each file supplied. Its form is in `zeff_run_record.md`, section 16 |
| One project per window | A window holds one project, fully isolated; nothing is shared between windows |
| No duplicate opening | A project open in one window cannot be opened in a second; a lock file in `.zeff/` enforces this. The lock names the machine, the program and the process that took it, and when; the system's own lock of the file ends with the process, however it ends. A lock whose process has ended is cleared with a note. A lock that a synced folder brought from another machine is reported with that machine (Z0722) and cleared only by `zeff unlock`, since this machine cannot see whether the program there still runs; a lock in use is never cleared. Data-root files are opened read-only with shared read access, so several projects can read the same files at once on every system |
| Scratch project | Zemp opens a Scratch project for quick exploration; its work can be promoted to a named project |
| Explicit sharing | Code moves between projects only through Import from another project; data through Import or a data root. A project is never made inside another (`zeff new` and `zeff init` refuse, Z0707, naming the outer `zeff.toml`) or around one (`zeff init` refuses, naming the inner), a script reads nothing of a folder below its project that holds a `zeff.toml` of its own (Z0701) and writes nothing into one (Z0707), and `zeff check` names any such folder (W0706) |

**Command line.**

| Command | What it does |
| --- | --- |
| `zeff new <name>` | Create a project folder, never inside another project (Z0707), with `zeff.toml`, `scripts/main.zeff`, `data/` and a `.gitignore` that leaves out the caches (`.zeff/cache/`, `.zeff/fetched/`), the run records (`.zeff/runs/`), the project lock file and `.zeff/session.zeff`, `.zemp/views.json` and `data/`, so a project can go into Git without its caches, its lock or, unless the user adds them, its data (Zemp Specification, section 5) |
| `zeff init [name]` | Make the folder it is run in a project, named after the folder unless a name is given: it lists first what it will add, then writes `zeff.toml`, `scripts/main.zeff` when `scripts/` holds no script, the folders `scripts/` and `data/` that are missing, and the `.gitignore` of `zeff new` when there is none, and it moves and changes nothing. Refused in a project, inside one or around one (Z0707), and in the home folder or a folder holding it, a whole disk or the Zeff folder, since a project there would hold every folder beneath it |
| `zeff run [script]` | Run `scripts/main.zeff` or the named script. Where `zeff.toml` lists the project's scripts under `run`, `zeff run` with no script named runs them in the order listed (open decision #395): each is a whole run of its own, with its own bindings and its own record and with the options given; a line on standard error names each as it begins; and the first that fails ends the command with its exit code and a line that names the scripts not run. A listed script that is not in the project is an error before any script runs (Z0714). Under `--format json` each script gives its own object, one to a line. `--fresh` takes nothing that earlier runs kept, neither a result of the result cache nor the copy, the hash or the schema of a file (sections 8.3 and 8.7), `--replay` reuses the recorded values of `today()` and `now()` (section 3.8 of the Language Reference), `--clean-output` first removes each file of `output/` that no script's latest run wrote and, after a run that reaches its end, each file it then left so (section 2, "Recorded runs"), `--deny-warnings` turns warnings into errors (section 11.1 of the Language Reference), `--no-external` refuses external steps (section 8.3), and `--refresh` and `--offline` repeat or forbid network requests (section 8.6); `--frozen` downloads nothing at all, and `--install` installs a missing pinned engine without asking (section 2.1) |
| `zeff check [script]` | Parse, then check names, arguments, types and variables against the cached file schemas, without running any model (section 11 of the Language Reference). It also names a project inside this one (W0706) and a conflicted copy that a sync service left in `scripts/`, `functions/` or `data/` (W0705), and compares the project's data with its data manifest: a file that is missing (W0707) and a file that is not the one listed (W0708). From the run records it names each file of `output/` that no script's latest run wrote (W0709), and from the manifest each script that reads a file another script writes (W0710), but for two that `run` of `zeff.toml` lists with the writer first. With no script named, in a project that lists its scripts under `run`, every listed script is checked, in the order listed, and what is found in the project as a whole is said once, after the last |
| `zeff unlock` | Clear the project's lock when the program that took it has ended, or when a synced folder brought it from another machine where the project is no longer open; a lock in use is not cleared (Z0722) |
| `zeff fmt` | Format every script in the project, the `.zeff` files of `scripts/` and `functions/` (section 3.5 of the Language Reference). The style has no settings. `--check` writes nothing, names the scripts that would change and exits with 1 if there is one |
| `zeff test` | Run the project's `assert` checks and function tests |
| `zeff lsp` | Start the language server used by editors (section 12) |
| `zeff help <name>` | Print a function's help page (section 9.1); `zeff help regress` lists a package, and `zeff help package plot` lists one whose name is also a function's, which that function's page says under it (zeff_open_decisions.md, #216). A name that two functions share, `histogram` of a frame and of a plot, is answered with a short chooser that gives each its usage, its one line and how to ask for its page, `zeff help histogram of a frame`; that page is titled by what the function is called on, words read from the type of its first value (#215). `--format json` gives the page in its parts, as one record (section 9.1; #388) |
| `zeff version` | Print the engine version |
| `zeff fix --edition` | Rewrite the project's scripts to a newer edition, showing each changed line (section 2) |
| `zeff explain <code>` | Explain an error or warning code: meaning, common causes, an example and the fix (section 11.1 of the Language Reference) |
| `zeff report-bug` | Build a local bug report with a shrunk reproducer, for the user to review before sharing (section 11.1 of the Language Reference) |
| `zeff audit` | Check the project's run records against the list of known wrong-result bugs (section 11.1 of the Language Reference) |
| `zeff repl [script]` | Open the project's console. Each statement is appended to the session script `.zeff/session.zeff` and run from there, so bindings stay immutable and the session replays like any script; `:undo`, `:save`, `:load`, `:help`, `:vars`, `:quit`. Outside a project the session runs in the scratch project (section 2.1) |
| `zeff eval "<statement>"` | Run one statement in the scratch session and print its value |
| `zeff selftest` | Run the conformance cases shipped with the engine against their published checksums and say whether this installation is conformant (section 8.3, point 3) |
| `zeff engine list \| install \| remove \| default \| use` | Manage the installed engines; `use <version>` runs the project on the pinned engine and on another, compares every result, lists the bare names the other engine's built-ins would capture (Z0109) and the warning codes it newly raises, and with `--write` rewrites those calls to their full form and moves the pin (section 2.1; section 3.6 of the Language Reference) |
| `zeff runs list \| show \| diff` | Read the run records in `.zeff/runs/`; `diff` compares two runs in sentences |
| `zeff cite [script]` | Print or write the bibliography of the project's latest runs: Zeff at its version, the works behind the functions and options used, and the datasets; `--format text \| bibtex \| ris`, `--out <file>` |
| `zeff export replication` | Build the project's replication package (section 11.1 of the Language Reference) |
| `zeff verify <package>` | Re-run a replication package in a temporary folder and compare every result and output with its run record (section 11.1 of the Language Reference) |
| `zeff doctor` | Report the versions and builds installed, the paths, the settings in effect and their source, PATH and completions, connectivity and disk space, each problem with the command that fixes it |
| `zeff app install \| list \| update \| remove` | Install and manage the desktop apps, Zemp Lite (`lite`) and Zemp Studio (`studio`), from the command line; `--from <file>` installs from the offline bundle (Zemp Specification, section 9) |
| `zeff self update \| uninstall \| install \| path` | Update or remove the launcher; register an unpacked archive; print the PATH line (section 2.1) |
| `zeff completions <shell>` | Completions for bash, zsh, fish and PowerShell: commands, flags, function names, diagnostic codes and engine versions |
| `zeff add <package>` | Not before 2.0: add a third-party package to `zeff.toml` and record the version and hash resolved in `zeff.lock` (section 8.1, rule 9) |
| `zeff update [package]` | Not before 2.0: move third-party packages to the newest versions their requirements allow, rewrite `zeff.lock` and show what changed |
| `zeff remove <package>` | After 1.0: remove a package from `zeff.toml` and the lock; `zeff check` then reports every call that used it |
| `zeff packages` | After 1.0: list the project's packages with version, licence, validated badge and functions (section 8.4) |
| `zeff vendor` | After 1.0: copy the packages a project uses into `.zeff/packages/` for a self-contained replication package |
| `zeff publish` | After 1.0: check, build, sign and submit a package to the registry (section 8.4) |

### 2.1 Installing and running from the command line

**The launcher and the engines.** The `zeff` command is two things: a small *launcher*, which rarely changes, and *engines*, one per version, installed on demand. The launcher reads the project's `zeff.toml`, selects the engine it pins, verifies it and hands the command over; outside a project it uses the default engine. For `zeff verify` the engine is the one the package pins, or the one `--engine` names, wherever the command is given. This is what exact pins, patch releases installed side by side (section 11.1 of the Language Reference) and one engine store shared with the Zemp desktop app (Zemp Specification, section 9) need, and it is how Rust's `rustup`, `uv` and `nvm` work. Before 0.9.0 launcher and engine are one binary; the split arrives with patch releases.

```
~/.zeff/                   ZEFF_HOME; one folder, no administrator rights
    bin/zeff               the launcher, on PATH
    engines/0.11.0/        one self-contained folder per engine version: the language,
    engines/0.11.1/        every first-party package, the help pages, the small datasets
    packages/              third-party packages (section 8.4, not before 2.0)
    datasets/              datasets fetched on first use (section 8.5)
    config.toml            user settings: external interpreters, colour, mirror, proxy
    secrets.toml           keys for fetch (section 8.6); never in a project
    cache/                 downloads awaiting verification; safe to delete
    scratch/               the scratch project of zeff repl and zeff eval
```

A system-wide install (`/opt/zeff`, `C:\Program Files\Zeff`) holds `bin/`, `engines/`, `packages/` and `datasets/` read-only for every user; `config.toml`, `secrets.toml`, `cache/` and `scratch/` always live in the user's own `~/.zeff`, which the launcher searches first.

**Installing.** The host is `zeff-lang.dev` (decided 6 November 2026, open decision #31); the GitHub organisation in the channels below is a placeholder until it is decided (section 15).

| Channel | Command | Notes |
| --- | --- | --- |
| Installer script | `curl -fsSL https://zeff-lang.dev/install.sh \| sh`; `irm https://zeff-lang.dev/install.ps1 \| iex` | Prints every step before taking it (`--dry-run` takes none); installs the launcher and the newest engine into `~/.zeff`, verifies checksums and signatures, adds one line to the shell's start-up file or the user's PATH on Windows, shown first and removed by `zeff self uninstall`; never asks for administrator rights; `--system` with `ZEFF_HOME` for a shared install |
| Homebrew | `brew install zeff-lang/tap/zeff` | macOS and Linux; launcher only, engines on demand; completions and man page installed |
| winget | `winget install Zeff.Zeff` | Windows, per user |
| Archive | `zeff-<version>-<target>.tar.zst` or `.zip`, with `SHA256SUMS` and its signature | Launcher and engine together; unpack anywhere and run `zeff self install` |
| Offline bundle | `zeff-offline-<version>-<target>` | Launcher, engine, help and datasets for machines without network; `zeff engine install --from <file>` |
| Container image | `ghcr.io/zeff-lang/zeff:<version>` | A static binary on a minimal image, for continuous integration and clusters; `--frozen` by default |
| From source | `cargo install zeff --locked` | An unofficial build: `zeff version` and every run record say so, and `zeff selftest` says whether it is conformant |
| Desktop apps | `zeff app install lite \| studio`, `zeff app list \| update \| remove` | The launcher installs Zemp Lite or Zemp Studio beside its engines, verified against the same built-in key; setup files for Zeff and the apps are deferred (Zemp Specification, section 17) |
| Zemp desktop | Settings → Install command-line tool | Puts `~/.zeff/bin` on PATH; the app and the command share one engine store |
| After 1.0 | A GitHub Action that reads the pin from `zeff.toml` and caches engines; on request, PyPI wheel, conda-forge, Nix, Debian | Community packaging is safe because the launcher verifies every engine it installs |

| Target | Minimum | Build |
| --- | --- | --- |
| Linux x86-64 and ARM64 | Any distribution of the last ten years (kernel 3.2) | Static (musl), no system libraries |
| macOS x86-64 and Apple silicon | macOS 12 | Separate binaries |
| Windows x86-64 and ARM64 | Windows 10 | The console is switched to UTF-8 for the run; `--ascii` for fonts without box drawing (section 3.8 of the Language Reference) |
| WebAssembly | — | Zemp web only, not a command-line target. The engine's file for the browser holds the messages, each function's one line and usage, and the names; the full help pages and the sample datasets are files of the same build, each named with the engine's version and digest, fetched after the start and refused when the digest is not that of the engine. The large readers of `import` (Parquet, Arrow, and Excel and OpenDocument workbooks) are a third such file, itself WebAssembly, fetched the first time a file of such a format is put into the project. It is refused unless it was built from the engine's own sources and is whole, and a script that needs it sooner stops with Z0723 |

Results are bit-identical across these targets by the determinism contract (section 8.3, point 3). The x86-64 build targets the baseline instruction set (SSE2): the kernels use 128-bit SIMD with no run-time dispatch, so a wider build would gain little and run on fewer machines.

**Trust.** Every archive is signed (ed25519, minisign format) with a key built into the launcher, and the launcher refuses an engine or package whose checksum or signature does not match (Z0711) before unpacking it; key rotation ships as a signed key list. Official binaries are reproducible builds: a tagged commit, a pinned Rust toolchain, `--locked`, fixed flags and a fixed build date, so anyone can rebuild and compare. `zeff version --verbose` prints version, launcher version, target, commit, toolchain and *official build* or *source build*, and the run record stores the same line. None of this is operating-system code signing: a terminal binary installed by the script or a package manager runs without Apple notarisation or a Windows certificate, and a browser-downloaded archive, which is quarantined on macOS and warned about on Windows, is the last choice on the download page. Code signing (section 15) concerns the Zemp desktop app.

**Running.** `zeff` walks up from the current folder to the nearest `zeff.toml`, as Cargo and Git do, or `--project <dir>` (`-p`) names one. Outside a project, `run`, `check`, `test` and `fmt` stop with Z0709 ("not inside a Zeff project; `zeff new <name>` creates one", exit code 1); `repl`, `eval` and `help` work anywhere. What the script prints goes to stdout; diagnostics, progress and the closing line `run recorded: .zeff/runs/<id>` go to stderr, and the closing line also names each file of a data root that has changed since the last run (W0701), so `zeff run > results.txt` captures exactly the printed output. Off a terminal, colour is off and the width is `print`'s default. A pinned engine that is not installed is installed after a question on a terminal, without one under `--install` or `-y`, and is otherwise exit code 4 naming `zeff engine install <version>` (Z0710). The exit codes of section 3.8 of the Language Reference are unchanged.

| Flag on every command | Meaning |
| --- | --- |
| `-p, --project <dir>` | The project to act on; default the nearest ancestor with `zeff.toml` |
| `--format text \| json` | Machine-readable output for `check`, `test`, `audit`, `runs`, `verify`, `doctor`, `version` and `engine list`; a diagnostic in JSON carries code, span, message and fixes, the record the editor shows (section 8.3, point 1) |
| `--color auto \| always \| never`; `NO_COLOR` | Colour; `auto` means a terminal |
| `--ascii`, `--width <n>` | Rules and symbols in ASCII; printing width (section 3.8 of the Language Reference) |
| `-q, --quiet`; `-v, --verbose` | Hide notes; show progress, cache hits and timings |
| `--frozen` | Nothing is downloaded: no engine, package or dataset; implies `--offline` (section 8.6) |
| `--install`, `-y, --yes` | Install a missing pinned engine without asking |
| `--memory <size>` | Overrides the project's memory budget for this run (section 8.3, point 7) |
| `--threads <n>` | From 1.1; results do not depend on it (section 8.3, point 10) |

**The console.** `zeff repl` is the command-line counterpart of Zemp's console. Inside a project it opens a session with the project's functions available; each statement typed is appended to `.zeff/session.zeff`, the session script, and run from there, so bindings stay immutable (a later `let m` shadows the earlier one, as in any script, section 3.1 of the Language Reference) and the session replays like any script. `:undo` removes the last statement and re-runs the session from the result cache; `:save scripts/explore.zeff` promotes the session to a script; `:load scripts/main.zeff` runs a script's statements into the session; `:help reg`, `:vars` and `:quit` do what they say. Outside a project the session runs in the scratch project, `~/.zeff/scratch/`, as Zemp's Scratch project does, and `:save` can create a project with `zeff new`. `zeff eval "dist.normal().quantile(0.975)"` runs one statement in the scratch session and prints its value.

**Engines.** `zeff engine list` shows the installed engines with size, build and the default; `install <version>` downloads (or reads with `--from <file>`), verifies and unpacks atomically, and `install 0.11` means the newest 0.11.x; `remove <version>` warns that projects pinning it will install it again; `default <version>` sets the engine used outside projects and by `zeff new`, which pins it exactly, never as a range. `zeff engine use <version>` is Zemp's "Update engine" from the command line: it runs the project on the pinned engine and on `<version>`, compares every result, prints the differences in sentences and rewrites the pin in `zeff.toml` only with `--write`.

**Verifying and replicating.** `zeff export replication [--out <file.zip>] [--data copy \| checksums] [--messages full \| codes]` builds the replication package of section 11.1 of the Language Reference, `replication.zip` in the project folder unless `--out` names another file: `zeff.toml`, `zeff.lock`, the scripts of `scripts/` and `functions/`, every file the scripts read that no script writes, wherever it lies in the project, the record of the latest whole run of each script, the data manifest those records give, vendored packages, and a first page (`REPLICATION.md`) naming the engine version, how to run with the scripts in the order they run, the data, every external step, each silenced warning with its reason, the time of the author's runs and the Git commit the project folder is at. The files of a data root are left out, their sizes and hashes standing in for them (`--data checksums`, the default), or are copied in under `.zeff/roots/<root>/` (`--data copy`). Every file is read again in full and its hash compared with the record's, and a project that no longer agrees with its records, a script or a file having changed since its run, is refused with what to do. So is a project whose `zeff.toml` lists, under `run`, a script before the script that wrote a file it read, since `zeff run` could not run that order from nothing. A record keeps each message of its run in full, and a message can quote values of the data, so a package that leaves data out names each message, each silenced warning and each loop of a run on that data (W0711). `--messages codes` writes those records with `left out of the package` for the words and nothing of a loop's values, each message keeping its code, severity and place, and `--deny-warnings` refuses the package instead. The same project gives the same bytes on every target. `zeff verify <file.zip \| folder> [--engine <version>] [--data <root>=<folder>]` unpacks the package into a temporary folder, or copies there the folder one was unpacked into, and refuses, before a file of it is written, a package that holds a file whose name would leave that folder or a file that says it unpacks to more than 4,294,967,295 bytes, the most a file of a package can be; installs the pinned engine if allowed; runs every script that has a record from nothing (`--fresh --offline --no-external`), in the order the records give, a script after each script that writes a file it reads, and among the scripts free to run first those that `run` of the package's `zeff.toml` lists, in the order listed, then the rest by name; and compares each new run with the author's record: how it ended, the text of the script, each file read and each file written by its hash, each statement's result hash and the hash of what it printed, the seed, the readings of the clock and the messages. The times, the memory and the machine the engine was built for are not compared. Each run is given the clock as its author's run read it, so a date printed is the author's; a seed is not given, so a script that draws without setting its seed differs, and the report, like a note of `zeff export replication` before it, names the seed to write. The first line printed is the verdict, one of four: *identical*; *identical, external steps not verified*, where a record lists steps made outside the engine; *partly verified, data not available*, where a script reads a data root whose files are neither in the package nor named with `--data`, that script and every script that reads what it writes not being run; and *differs*. Under it stand the package and the engine, then each script with what was compared, or with each difference in a sentence as `zeff runs diff` says it, or with why it was not run. `--format json` gives the same as data, and `--quiet` the verdict alone. It exits 0 on *identical*, 1 on *differs* and on what cannot be verified at all, 5 on *identical, external steps not verified* and 6 on *partly verified, data not available*. Nothing is written in the project or in the folder of the package. `--engine` replays on another engine, to show that a result survives an engine update. `zeff runs list`, `show <id>` and `diff <a> <b>` read `.zeff/runs/`; `diff` is the comparison Zemp shows. A referee's whole procedure is to install, run `zeff verify replication.zip` and read one word.

```yaml
# continuous integration, GitHub Actions
- uses: zeff-lang/setup-zeff@v1          # the launcher and the pinned engine; engines cached
- run: zeff check --format json           # names, arguments, types against the cached schemas
- run: zeff test                          # assert checks and function tests
- run: zeff run --deny-warnings --frozen  # the analysis; a warning fails the build
- run: zeff export replication            # the replication package, replication.zip
- run: zeff verify replication.zip        # the package re-runs to identical numbers
```

On a cluster: the offline bundle or an institutional mirror (`ZEFF_MIRROR`), `ZEFF_HOME` on the shared file system read-only, `--frozen` on compute nodes, `--threads` and `--memory` to match the job's allocation, and `zeff selftest` on the node to show its results are the laptop's.

**Diagnosis and settings.** `zeff selftest` runs the conformance cases shipped with the engine against their published checksums, in seconds, and prints `conformant: 1,240 of 1,240 cases match the published results of Zeff 0.11.0 on this machine (x86-64)` or names the cases that differ: the user-facing side of the determinism contract and the test of a source build. `zeff doctor` reports version and build of launcher and engines, `ZEFF_HOME` and the user folder, PATH and completion status, the settings in effect with their source, whether the release host is reachable (unless offline), free disk space and the last `selftest`, each problem with the command that fixes it. Settings come, in order of precedence, from the flag, the environment variable, the project's `zeff.toml`, the user's `config.toml` and the default.

```toml
# ~/.zeff/config.toml                      user settings; never read from a project
[external]
r = "/usr/local/bin/Rscript"               # section 8.3, point 8
python = "/opt/miniconda3/bin/python"

[network]
mirror = "https://mirror.univ.edu/zeff"    # release and registry hosts, for institutions
proxy = "http://proxy.univ.edu:3128"       # otherwise HTTPS_PROXY is honoured

[console]
color = "auto"                             # auto | always | never
ascii = false

[roots]                                    # where each data root lies on this machine (section 2)
lfs = "D:/surveys/lfs"                     # a whole path, or one that begins with ~/
```

`ZEFF_HOME` names the engine store (default `~/.zeff`), `ZEFF_OFFLINE=1` and `ZEFF_FROZEN=1` act as the flags, `ZEFF_MIRROR` as `[network] mirror`, and `NO_COLOR` and `HTTPS_PROXY` are honoured as the wider ecosystem defines them.

| Code | Meaning |
| --- | --- |
| Z0709 | A command that needs a project was run outside one; the message names `zeff new`. Exit code 1 |
| Z0710 | The pinned engine is not installed and cannot be installed: frozen, offline, or no such version. Exit code 4 |
| Z0711 | A downloaded engine or package failed its checksum or signature check; nothing was unpacked |

---

---

## 8. Packages and tiers

Zeff's functions live in 32 packages on four tiers around a centre, `core`. Packages are grouped by method family, not by research question, because most methods serve several questions; every function also carries `purpose` tags (one or more of the 13 research goals of the Zemp Specification, section 11, or `general` for infrastructure), which Zemp uses to build question-first menus.

```
Tier 4  extensions   project functions/ · third-party packages not before 2.0
Tier 3  designs      identify → experiment → quasi → adjust → mediate →
                     hetero → structural → decide → meta
Tier 2  models       regress → glm → multilevel → explore → series → latent →
                     measure → learn → groups
Tier 1  toolkit      time → text → data → dist → results → stats → optim →
                     resample → survey → plot → datasets → web → publish
Tier 0  centre       core
        engine kernel (Rust only; its modules are fixed by rule 8)
```

### 8.1 Rules

1. **`core` calls nothing above it.** It is the language and changes least; it freezes at 1.0. A continuous-integration check enforces this: the `core` crate may depend only on the engine kernel's crates, and the build fails otherwise. Three `core` functions that touch other packages' values do so without calling them: `print` uses the display interface `core` declares (rule 5); `help` reads the engine's function registry, built from every package's help files and `///` text when the engine is compiled (section 9.1); and `x.to(Date)` uses the kernel's date parsing, not the `time` package.
2. **Calls go down freely.** A package may call any package on a lower tier.
3. **Calls go sideways only in order.** Within a tier, a package may call only the packages listed before it (`→`), so calls can never go round in a circle. Each package is its own Rust crate, and Rust refuses to build circular dependencies; the loader holds Zeff-written functions to the same rule. The order within a tier is also a build order: a package's prerequisites are the packages before it, so a roadmap package is scheduled only after they exist.
4. **Shared types are declared in `core`.** `Frame`, `Column`, `Date`, `DateTime`, `Table`, `Plot`, `Result`, `Failed`, `Model`, `Dag`, `Formula`, `Terms`, `Term`, `Distribution` and `SurveyDesign` are declared in `core` and implemented by packages, so a package that only accepts a result never depends on the package that makes it. Machinery several tiers need, such as date parsing, resampling and design-based variance, lives in the engine kernel, so `data` and `stats` honour a declared survey design without calling `survey`.
5. **Lower packages define interfaces; higher ones implement them.** `core` declares the display interface, how any value prints, which every type implements in its own package. `results` builds on it and defines the two interfaces every fitted model implements: the result interface (`summary`, `estimates`, `std_errors`, `p_values`, `ci`, `n_obs`, `export`, and `report` for tables) and the estimator interface (`coef`, `vcov`, `fit_measures`, `predict`, `residuals`, `fitted`, `compare`, `test`, `derive`; `margins` from 0.9.0 and `contrasts` after 1.0), which is the Zeff face of the estimator trait of section 8.3. A model package implements both for its own result types and adds only what is specific to its models (`r_squared`, `influence`, `vif` and `first_stage` in `regress`), so no model package depends on another model package, a new estimator has every generic method on its first day, and `plot` adds `.plot()` to every result.
6. **One home per name per type.** A name may be defined for several types of first argument, once per type, and the type of the first argument chooses the definition when the script is checked: `summary` (frames in `data`, results in `results`), `quantile` (columns in `data`, distributions in `dist`), `append` (lists in `core`, frames in `data`), `min` and `max` (several values row by row in `core`; one column in `data`), `plot` (frames and results in `plot`, causal graphs in `identify`), `histogram`, `density` and `boxplot` (frames as shorthands, plots as layers, both in `plot`), `aggregate` (frames in `data`, plots in `plot` from 1.2), and the recipe steps `impute`, `pca`, `standardize`, `center`, `bin`, `winsorize` and `add` (recipes in `learn`; frames or columns in `data` and `explore`). Two definitions whose types overlap, such as one for every `Result` and one for `IvFit`, are not allowed, which is why the instrument check is `exclusion_check` rather than a second `check`. A project function that reuses a built-in name is written in full, as `functions::name`. A package is never named after a frame verb or one of the shared arguments of section 6 of the Language Reference (`by:`, `group:`, `cluster:`, `fe:`, `re:`, `se:`, `weights:` and the rest), so `cluster:` and `panel()` keep their one meaning each; an ordinary argument such as `time:`, `data:` or `text:` may share a package's name, since an argument name means something only before a colon.
7. **Packages ship with the engine and load on use.** All packages are available without imports; pinning the engine version in `zeff.toml` pins every function. The browser loads `core`, `text`, `time` and `data` at start and fetches the rest on first use, and bundles only packages that have shipped a function. `zeff help` and Zemp's menus list a package, and a research goal, only once at least one of its functions has shipped; the rest appear in a roadmap view with their planned release, so an empty package is never a menu entry.
8. **The engine kernel is not a package.** It is Rust code every package uses and scripts cannot call. Its modules are fixed here, and adding one is a change to this specification, so the kernel cannot grow silently as the escape from rule 3: column store and selection vectors · NA rules · date parsing · compensated sums · linear algebra (`zeff-kernels`) · special functions · random streams (Philox) · resampling · design-based variance · the likelihood optimiser · thread pool (from 1.1) · display registry · function registry.
9. **Third-party packages (not before 2.0) are qualified, declared and locked.** A third-party package is a WebAssembly component (section 8.3, point 6) with a manifest: name, version, tier (at or above every package it calls), purpose tags, and for every function its accuracy class and reference test. Its functions are always written qualified, `pkg::fn`, unless `use pkg` brings them in, and `use` refuses a name that collides with a built-in or with another imported package (Z0107), so no third-party function ever shadows a built-in and rule 6 holds across the whole namespace. `zeff.toml` names each package with a version requirement; `zeff.lock` records the exact version and content hash resolved, and a project runs from the lock, never from the requirement (Z0703 when an installed package differs from it). A package earns a *validated* badge only when its reference tests pass in Zeff's own continuous integration; Zemp shows the badge beside the package and marks results from unvalidated packages in the run record.

### 8.2 The packages

Counts are functions in 1.0 / proposed for 1.0 (none since 16 October 2026) / on the roadmap after 1.0 (zeff_functions.csv has every one).

**Tier 0: centre**

| Package | Objective | Focus | 1.0 / proposed / roadmap |
| --- | --- | --- | --- |
| `core` | The language and the types every package shares | Values, types, collections, missing values, maths, program control; matrices from 1.15 | 79 / 0 / 3 |

**Tier 1: toolkit**, general machinery every method uses

| # | Package | Objective | Focus | 1.0 / proposed / roadmap |
| --- | --- | --- | --- | --- |
| 1 | `time` | Work with dates and times | Parsing, date parts, date arithmetic | 16 / 0 / 2 |
| 2 | `text` | Work with text | Matching, replacing, splitting, formatting numbers and dates | 14 / 0 / 0 |
| 3 | `data` | Make any dataset ready for analysis | Frames, verbs, panels, reducers, files | 68 / 0 / 12 |
| 4 | `dist` | Probability distributions | Fifteen families, the studentized range, truncation and mixtures; `pdf`, `cdf`, `quantile`, `draw` | 22 / 0 / 0 |
| 5 | `results` | Every result looks and behaves the same | Result interface, estimator interface with marginal effects, export | 25 / 0 / 3 |
| 6 | `stats` | Classical inference | Correlation, tests, post-hoc comparisons, power, effect sizes, smoothing | 26 / 0 / 6 |
| 7 | `optim` | Fit anything defined by an objective | Minimisers, MLE and GMM frameworks, mathematical programming | 0 / 0 / 11 |
| 8 | `resample` | Uncertainty and validation by resampling | Bootstrap, jackknife, permutation, holdout splits and cross-validation folds | 2 / 0 / 5 |
| 9 | `survey` | Design-correct estimates from survey data | Design declaration, replicate weights, calibration | 0 / 0 / 8 |
| 10 | `plot` | Draw anything the same way | Layered plot grammar and renderer (section 7.6 of the Language Reference), shorthands, result plots | 42 / 0 / 88 |
| 11 | `datasets` | Data for examples, tests and users | Shipped public and synthetic datasets with help pages; the `zeff:` data root (section 8.5) | 2 / 0 / 0 |
| 12 | `web` | Data from APIs, reproducibly | `fetch` with caching, pagination and recorded provenance; secrets kept out of projects (section 8.6) | 0 / 0 / 4 |
| 13 | `publish` | Say what was found, and cite it | Citations of Zeff, of methods and of datasets; publication tables, moved here from `results` at release 0.10.0; reports written in Markdown after 1.0 (zeff_open_decisions.md, #135 and #141) | 2 / 0 / 0 |

**Tier 2: models**, which fit a model and return a result

| # | Package | Objective | Focus | 1.0 / proposed / roadmap |
| --- | --- | --- | --- | --- |
| 1 | `regress` | Linear and IV regression | OLS, fixed effects, IV with the Anderson–Rubin test, event-study terms, linear-model diagnostics, wild bootstrap, quantile regression | 18 / 0 / 7 |
| 2 | `glm` | Non-linear outcomes | Binary models with their classification table, ROC curve and calibration table; count, ordinal, multinomial, censored and selection models | 9 / 0 / 7 |
| 3 | `multilevel` | Repeated and nested data | Random effects (`re:`), mixed and growth models, dynamic panels | 2 / 0 / 5 |
| 4 | `explore` | Find structure before testing | Dimension reduction, missingness, imputation and outlier checks | 9 / 0 / 3 |
| 5 | `series` | Time series and forecasting | ARIMA, ETS, VAR, state space, dynamic factors | 5 / 0 / 5 |
| 6 | `latent` | Latent-variable models | EFA (0.16.0), CFA and SEM (0.17.0), latent classes and profiles (1.13), ESEM (1.25) | 12 / 0 / 7 |
| 7 | `measure` | Reliability and validity of measures | Reliability, validity, invariance, IRT, agreement | 9 / 0 / 11 |
| 8 | `learn` | Leakage-safe prediction | Recipes, model specifications, supervised learners, tuning, metrics, explanation | 1 / 0 / 37 |
| 9 | `groups` | Hidden groupings | Clustering, mixtures, topic models, communities | 1 / 0 / 4 |

**Tier 3: designs**, which use fitted models to answer a research question

| # | Package | Objective | Focus | 1.0 / proposed / roadmap |
| --- | --- | --- | --- | --- |
| 1 | `identify` | Say what a causal question needs before anything is fitted | Causal graphs, adjustment sets, implied independencies, the instruments a graph allows, checks of fitted models and instruments against a graph, graph drawing | 7 / 0 / 1 |
| 2 | `experiment` | Design and analyse randomised trials | Designed experiments, randomisation, balance, variance reduction, randomisation inference, non-compliance | 3 / 0 / 9 |
| 3 | `quasi` | Natural-experiment designs | DiD and event studies, RDD, synthetic control, shift-share | 2 / 0 / 12 |
| 4 | `adjust` | Selection on observables | Matching, weighting, double machine learning, sensitivity | 4 / 0 / 7 |
| 5 | `mediate` | How and why an effect happens | Indirect effects, moderated mediation, front-door | 3 / 0 / 3 |
| 6 | `hetero` | For whom and when | Moderation, conditional average treatment effects | 2 / 0 / 9 |
| 7 | `structural` | Counterfactual policy simulation | SMM, discrete choice and demand, dynamic models, simulation, welfare | 0 / 0 / 9 |
| 8 | `decide` | What should be done | Policy learning, treatment regimes, bandits, operational decisions | 0 / 0 / 8 |
| 9 | `meta` | What the evidence says | Meta-analysis, publication bias, specification curves | 0 / 0 / 16 |

**Tier 4: extensions.** The project's own functions in `functions/` (they may call every package) and, from 2.0 at the earliest, third-party packages under rule 9.

Totals: 385 rows in 1.0 (79 in tier 0, 219 in tier 1, 66 in tier 2, 21 in tier 3): 286 functions built by 0.11.0, of which 273 are written in Rust and 13 in Zeff, and 99 rows planned for 0.12.0 to 0.17.0, two of them rows of further options (of `predict`, and the further families of `glm`); the planned count grows as each of those releases enters the functions its checklist names; none remain proposed, and 302 are on the roadmap, 687 in all (at the opening of release 0.12.0 nine rows were added, `cross` twice, `subsets`, `expand`, `rescale` and `values` for 0.12.0, and `outer`, `apply` and `scalability` as names kept for later releases, zeff_open_decisions.md, #233, #240, #241 and #253, and 93 rows of the roadmap were placed before 1.0, #357 and #480; at release 0.11.0 `suggest_kinds` and `with_outcome` were added, zeff_open_decisions.md, #305 and #274; at release 0.10.0 `cite`, `instruments` and the `calibration` of a binary fit were added, and `residual_plot` and `influence_plot` brought forward from 1.2, zeff_open_decisions.md, #135, #159 and #218; at release 0.9.0 `n_chars` and `row_number` were added, zeff_open_decisions.md, #165 and #167, and `glm` took the place of `logistic` and `probit` and `curve` that of `roc`, zeff_open_decisions.md, #112; at release 0.8.0 `time_between` took the place of `days_between` and `months_between`, and `hour`, `minute`, `second` and `start_of` were added, zeff_open_decisions.md, #96; `add_time` took the place of `add_days` and `add_months`, `bin` took in `quantile_group` as its option `n:`, and `fill_missing` took in `fill_forward` as its option `method:` and moved from `core` to `data`, and `variance_test` joined 1.0 in the place of the two variance tests planned for after it, #97; `running` took the place of `running_sum` and `running_product`, and `row` of `row_mean` and `row_sum`, #99; at release 0.8.0 the merges of the plan of releases after 1.0 took eighteen roadmap rows, zeff_open_decisions.md, #113, and the graphics and diagram proposals added 148, of which 41 are further options of functions that exist, #121 and #122; eight functions joined 1.0 on 7 November 2026, five of them from the roadmap; zeff_open_decisions.md, #88; six methods of a test's result joined `results` on 9 November 2026, #94, and `design` joined `regress` at release 0.7.0, #71). Eighteen packages have no function built at 0.11.0 (four in tier 1, six in tier 2 and every tier-3 package but `identify`). Twelve of them gain their first before 1.0, and six, `optim`, `survey`, `web`, `structural`, `decide` and `meta`, have none in 1.0: they give the roadmap its structure and stay out of menus until they ship (rule 7). Most 1.0 functions are small; what limits the schedule is the seven hard engine pieces listed in section 14.

### 8.3 Engine architecture

The packages sit on an engine built so that the principles of section 1.2 hold by construction rather than by care. Ten decisions define it.

```
script ──► parser ──► typed IR ──┬──► zeff check · language server · Zemp dialogs
                        ▲        └──► planner ──► executor ──► results (versioned schema)
          file schemas ─┘                           │   ▲
                                                    ▼   │
                                   estimators ◄── variance layer      result cache
                                        │                              (content-addressed)
                                   kernel: columns · linear algebra · special functions · RNG
```

**1. One typed intermediate representation.** A script is parsed once and lowered to a typed IR in which every name is resolved (column, binding or function), every argument is checked against its parameter type, and every frame carries its schema. `zeff check`, the language server, the interpreter, the planner and Zemp's dialogs all read this IR and nothing else, so what the editor accepts is exactly what the engine runs. A diagnostic is data on the IR (code, span, message, fixes) and is printed by the command line, underlined by the editor and shown by Zemp from the same record.

**2. Estimators and a separate variance layer.** Every model implements one Rust trait:

| Step | What an estimator provides |
| --- | --- |
| `design` | The model matrix and the rows used, with dropped rows counted |
| `fit` | Estimates, and convergence information for iterative fits |
| `scores` | Each observation's contribution to the estimating equations |
| `bread` | The Hessian or its equivalent |

Standard errors are computed by one variance layer from `scores` and `bread`: classical, HC1 to HC3, clustered (CR1) and, from 1.1, bootstrap. So `se:`, `cluster:` and `weights:` work identically for every model without each one coding them, and a new estimator gets every variance option on its first day. Clustering is one *dependence structure*: a rule giving, for each pair of observations, the weight of their score product in the middle of the sandwich (1 within a cluster, 0 across). Two-way clustering, Conley spatial errors (a kernel of distance with a cutoff) and network-robust errors (adjacency) are further structures, each a few lines in the variance layer and available to every model at once (section 14.1). Likelihood models (logistic, probit, then Poisson, SEM and mixed models) also implement a likelihood trait and share one optimiser, one convergence report and one sandwich.

**3. Floating-point determinism.** "Identical results on every machine" is a contract with six parts:

| Part | Rule |
| --- | --- |
| Arithmetic | IEEE 754 binary64 in round-to-nearest-even, never changed, with subnormals never flushed to zero; no fast-math and no fused multiply-add unless written explicitly; the same operations in the same order on every target |
| Elementary functions | `exp`, `log`, `sin` and the rest come from one pure-Rust implementation compiled into the engine, never the platform's C maths library, whose results differ between systems |
| Reductions | Sums, dot products and matrix products use a fixed blocking and reduction order, whatever the SIMD width or thread count |
| Linear algebra | A kernel crate of Zeff's own (`zeff-kernels`): tall-skinny Householder QR, Cholesky, triangular solves, symmetric eigendecomposition, matrix products and compensated reductions, written with explicit 128-bit SIMD (SSE2, NEON and simd128, present on every supported target) and fixed block sizes; no run-time feature dispatch, no system BLAS or LAPACK. Third-party linear-algebra crates (such as `faer`) are used only in tests and build tooling, never on a path that produces a result, because they choose SIMD width at run time |
| Random numbers | A counter-based generator, Philox4x32-10: each draw is a function of (seed, the ordinal of the drawing statement within the run, loop pass, draw number), never of thread scheduling, so parallel and serial runs give the same draws. As in R and Stata, inserting or removing a statement that draws random numbers changes the draws of the statements after it; two identical statements draw different numbers. A uniform Float is built from two 32-bit outputs (53 bits), and every distribution draws by inverse CDF from the uniform stream (`dist.mixture` uses two uniforms), so draws are a pure function of the stream and the algorithm changes only with a note in the known-issues list. The seed chosen when none is given comes from the operating system's entropy and is recorded; `seed` may appear once, before any draw (Z0111) |
| Proof | Continuous integration runs the validation suite on WebAssembly, on two x86-64 machines of different SIMD levels (one without AVX-512) and on ARM64, and requires bit-identical output. `zeff selftest` runs the same cases' published checksums on the user's machine (section 2.1), so any installation, including a source build, can show that it is conformant. Official x86-64 builds target the baseline instruction set (SSE2), since the kernels use nothing wider |

**4. Content-addressed incremental runs.** Because bindings never change and every input file is hashed, each statement's result is stored under a hash of its IR, the IR of every project function it reaches, the hashes of its inputs, and the engine version and edition. What a statement meets only as it runs is kept beside its result and looked at again before the result is used: the hash of each file it read and, where it drew random numbers, the seed and its place among the statements that draw. The seed therefore counts for a statement that drew and for no other, and a statement that draws nothing keeps its result under every seed. Re-running a script recomputes only statements whose code or inputs changed. A cached statement gives again what it printed and the warnings and notes it raised, and pragmas and `--deny-warnings` (section 11.1 of the Language Reference) apply to them as to any other. Some statements are never cached and always run: one that depends on `today()` or `now()` (section 3.8 of the Language Reference) or uses `timer`; one that writes a file; one that sets the seed, or draws under a seed the engine chose; one that fails; one inside which a pragma silenced a warning; and one in which `attempt` caught a failure that a file or a cancelled run may have caused. A statement quicker to compute again than to read back is not kept either. The cache lives in `.zeff/cache/` as Arrow IPC files (section 8.7), can be cleared at any time, and is never needed for correctness. `zeff run --fresh` takes nothing from it and keeps what it computes, and the run record says which results came from the cache. Files are hashed with BLAKE3, on all cores; a file whose size and modification time are unchanged since it was last hashed keeps its hash, as the schema cache keeps its schema, and `--fresh` and `zeff verify` hash everything again.

**5. Stable formats.** Everything that leaves the engine has a versioned schema: frames as Arrow IPC, whose fields carry each column type's extension name and version and the column's metadata (section 4.3 of the Language Reference), results as Arrow tables plus a JSON description of their type (the Zeff result schema, a public page, `zeff_result_schema.md`, that names every type and member), plot scenes as a JSON description of marks, scales and layout (section 7.6 of the Language Reference), and run records in `.zeff/runs/` (the Zeff run record, a public page, `zeff_run_record.md`, that names every member); what `save` writes as Parquet follows the Zeff Parquet profile (section 8.7), a public page that names every key and type the file carries. An Arrow or a Parquet file that `save` writes names the engine that wrote it, so its bytes and their hash change with the engine. The frame read from it does not: its `source` gives such a file by its path alone, where the file of another tool is given by its path and the hash of its bytes, and the hash of a result therefore names no engine, also for a script that reads back a file it saved (open decision #475). Zemp, exports and other tools read these formats, never engine internals, so the engine can change freely behind them. Syntax changes after 1.0 come only with a new edition (section 2), and anything removed is deprecated with a warning for at least one edition first.

**6. Extension boundary.** When they arrive, not before 2.0, third-party packages will be WebAssembly components that run sandboxed: no network or file access, only the frames and arguments passed to them, and the same estimator, variance and result interfaces as built-in packages. First-party packages are built against these interfaces from the start, so a built-in package is simply a package that ships with the engine, and the privacy promise of section 1.4 covers extensions too. Each component carries the manifest of section 8.1, rule 9 (name, version, tier, purpose tags, and the accuracy class and reference test of every function); `zeff.toml` names the packages a project uses and `zeff.lock` the exact versions resolved, so a replication package pins its extensions as exactly as its engine.

**7. Resource governance.** The engine runs in its own worker (a Web Worker in the browser, a thread natively), so the interface never freezes. Long operations report progress and can be cancelled between steps. Each window has a memory budget. In the browser the default is the smaller of 3.5 GB and half the memory the device reports; a project can set its own with `memory = "3.8GB"` under `[project]` in `zeff.toml`, up to what WebAssembly allows, so a collaborator on a smaller machine gets the same limit and a clear error rather than a crash. The desktop app uses available memory minus a safety margin. The setting is a budget, not the WebAssembly limit, so it carries over unchanged when 64-bit WebAssembly lifts the 4 GB ceiling. A step whose estimated memory would exceed the budget stops before it starts, with an error that gives the estimate and suggests the desktop app or a narrower `select`. The result cache lives on disk (the project folder, or the browser's private file system) and never in the memory budget. It and the import cache (section 8.7) are held together to a limit, 10 GB unless the project sets its own with `cache = "<size>"` under `[project]` in `zeff.toml` (in a browser, where the cache lies in the memory of the page, an eighth of the memory budget unless the project sets its own): when they pass it, the least recently used results and copies are removed first, down to nine tenths of the limit, and never one that the run at hand used. A memory-mapped file (section 8.7) counts by the pages a step has touched, never by its size, so a 10 GB file is not refused by a script that reads three of its columns. The estimate is a step's peak allocation, not its steady state, because WebAssembly memory grows in pages and never shrinks; the engine worker is restarted when a project closes, which returns its memory to the browser.

**8. Interoperability at the data boundary.** Zeff exchanges data with other tools, never memory. Frames, with their labels and categories, and results, through `fit.estimates()`, save to and load from Arrow IPC and Parquet with nothing lost, so R (`arrow`), Python (`pyarrow`, `polars`), DuckDB and Stata (through Parquet) read Zeff's output directly, and read its labels and categories as their own through the Zeff Parquet profile (section 8.7). From 1.1, the desktop app adds one opt-in step for methods Zeff lacks: `external("r", script: "scripts/rdd.R", input: frame, output: "output/rdd.parquet")` runs a local R or Python script on a frame passed as Parquet and imports the frame it writes. It is enabled per project (`external = true` under `[project]` in `zeff.toml`), while the interpreter's path is a user setting outside the project (`~/.zeff/config.toml`, or Zemp's settings) and is never read from the project, so opening a downloaded project cannot run a program of its author's choosing; the user confirms the first external step of each project. It is never available in the browser, and the run record marks every result that depends on it as outside Zeff's validation and bit-identical guarantees, recording the interpreter's version, its package versions (`sessionInfo()` or `pip freeze`) and the script's hash. `zeff run --no-external` refuses such steps, for checking a replication package, and the package export lists every external step on its first page. There is no shared memory, foreign function interface or embedded interpreter: each would break the browser build, determinism and the privacy promise.

**9. Automatic differentiation (after 1.0).** Built-in estimators use analytic derivatives written in Rust. User-written objectives in `mle`, `gmm` and `minimize` get forward-mode automatic differentiation on the typed IR: because Zeff functions are pure and typed, each such function is differentiated and compiled into one kernel instead of being interpreted at every evaluation, and `gradient` and `hessian` become exact rather than numerical.

**10. Performance design.** Speed comes first from avoiding work, then from doing it efficiently; none of these measures changes a result.

| Measure | What it does | Release |
| --- | --- | --- |
| Tall-skinny QR | OLS and IV process the design in row blocks of at most one million rows: each block's R factor is combined with the next, no n × k matrix is ever allocated, residuals and fitted values are `y − Xβ`, and leverage comes from R. The same path serves files larger than memory later | 0.4.0 |
| Text columns | 64-bit offsets (`LargeUtf8`) or chunked arrays, so no single text column is limited to 2 GB | 0.2.0 |
| Import cache | The first import of any file that is not Parquet or Arrow stores an Arrow IPC copy in `.zeff/cache/`, keyed by the file's hash and the import options; later runs memory-map the copy on the desktop (LZ4-compressed in the browser), typically 10–50 times faster than parsing, and a changed file or option is parsed again (section 8.7) | 0.11.0 |
| Deterministic Parquet | `save` writes Parquet with fixed settings, statistics and a page index, and a panel sorted by unit and time, so a file is byte-identical on every target and a `where` on the sort key skips whole row groups (section 8.7) | 0.11.0 |
| Fast hashing | BLAKE3 on all cores for every input, cached copy, output and fetched response; a file whose size and modification time are unchanged keeps its last hash (section 8.7) | 0.2.0 |
| Reused fixed-effect work | Group indexes and demeaned columns are cached under (fixed effects, rows used), so a robustness table of models sharing `fe:` and sample demeans once | 0.6.0 |
| Reused model matrices | The same formula on the same rows reuses its model matrix and QR factorisation, so changing only `se:` or `cluster:` costs almost nothing | 0.4.0 |
| Fused column expressions | A column expression such as `log(wage) - mean(lwage)` is compiled from the typed IR into one pass over the data, with no temporary columns | 0.6.0 |
| Integer-coded categories | Categories, and text used as keys, are stored as integer codes, so grouping, fixed effects and merges compare integers | 0.4.0 |
| Panel indexes | `panel()` sorts once and keeps its index for every `lag`, `diff`, `by:` and `fe:` on that panel | 0.6.0 |
| Sufficient statistics and warm starts | X′X and X′y are computed once for estimates, standard errors and tests; iterative fits start from a nearby solution (a binary `glm` from the linear-probability fit, bootstrap draws from the full-sample estimate); adding a term updates a QR factorisation instead of recomputing it | 0.4.0 to 0.9.0 |
| Sparse structures | Fixed-effect indicators, random-effect design matrices and influence functions stay sparse | 0.6.0, then as each method arrives |
| Rows ordered by the largest fixed effect | Group sums are scatter-adds by group index, and with a million firms the sums array misses the cache on every add; sorting rows once by the largest fixed effect (free when it is the panel unit) makes that effect's accumulation sequential | 0.6.0 |
| Read only what is needed | Lazy chains read only the columns a chain uses from Parquet and skip row groups a `where` rules out | 1.1 |
| Deterministic parallelism | Rows split into fixed blocks whose partial results are always combined in the same order, so 1 or 64 threads give identical results; first used for separate models, bootstrap draws, DiD cells and CSV parsing | 1.1 |
| Browser transfers | Results move from the engine worker to the interface as Arrow buffers without copying; packages are optimised and compressed and load on first use | 0.7.0 |
| Benchmarks in CI | A benchmark suite runs on every build and fails it when a case slows by more than 5%; cases include two-way fixed effects on 10 million rows, double lasso on a 2 GB file and Callaway–Sant'Anna DiD on 4 million panel rows, each compared with the fastest reference tool (fixest, data.table or Polars, hdm, did) | 0.4.0 onwards |

Determinism has a price: fixed blocking and no system BLAS cost about 20–40% on the largest matrix products. The measures above recover far more, because they remove work rather than speed it up.

### 8.4 Packages from outside: format, registry, installing and publishing (not before 2.0)

Rule 9 of section 8.1 fixes how a third-party function is named and locked. This section fixes what a package is, where it comes from and how it is trusted. No third-party package ships before 2.0.0; the release that ships them is set when 2.0.0 is planned (zeff_open_decisions.md, #123). The format is fixed now so that the first-party packages are built to it and a project's `zeff.toml` needs no change later.

**Two kinds of package, one contract.**

| Kind | Contents | Who writes it |
| --- | --- | --- |
| Zeff-source package | `package.toml`, `functions/*.zeff` with `///` help, one function per file (section 9.1, Files), `tests/`, optional `data/` and `articles/` (runnable vignettes, checked by `zeff test`) | Statisticians: the equivalent of an R package written in R, interpreted by the engine and sandboxed by the language itself |
| Component package | The same files plus a WebAssembly component built from Rust or any language that compiles to the component model, using the kernel's linear algebra and the estimator, variance and result interfaces | Engineers writing compiled methods |

Both carry the help contract, the manifest and the conformance tests, so a package function gets a dialog, a help page and an accuracy line exactly like a built-in.

**The manifest** (`package.toml`): `name` (lowercase, one word, never a built-in package's name or a reserved word), `version` (major.minor.patch), `tier` (at or above every dependency), `purpose` tags, `engine = ">=1.0, <2.0"`, `edition`, `license` (an SPDX identifier), `authors`, `[dependencies]` on other packages with version requirements, `effects = "none"` (the only value), and for every function its accuracy class and reference test. A package may ship data: its `data/` folder is a data root named after it, `import("survival:lung.csv")`, as the engine's own examples use `zeff:` (section 8.5).

**Importing.**

```toml
[packages]
survival = "^1.2"                                             # resolved to 1.2.4 and hashed in zeff.lock
pls_sem  = { git = "https://github.com/.../pls-sem", tag = "v0.9.0" }
mypkg    = { path = "../mypkg" }                              # local development
```

```
use survival                                          // every public name; refused if one collides (Z0107)
use pls_sem::pls                                      // one name
let fit = lung.coxph(time ~ age + sex, event: status)  // after `use survival`
let fit2 = lung.survival::coxph(time ~ age + sex, event: status)  // always available, qualified
```

`use` lines come before the first statement and apply file-wide; a qualified name works in method position (`"." qname "("` in section 3.4 of the Language Reference). One version of a package per project, so the flat namespace holds; a package may not override a built-in or another package's name; a package's functions may be methods on built-in types (any function whose first parameter is a `Frame` is a frame method) and must implement the result and estimator interfaces for their own result types, which is what makes `report`, `plot` and Zemp's dialogs work for them.

**Installing and locking.**

| Command | What it does |
| --- | --- |
| `zeff add <package>[@req]`, `--git <url> --tag <t>`, `--path <dir>` | Resolves the newest version that meets the requirement and the engine range, downloads it, checks the hash and the index signature, writes `zeff.toml` and `zeff.lock` |
| `zeff update [package]` | Moves packages to the newest versions their requirements allow and rewrites the lock, showing what changed |
| `zeff remove <package>` | Removes a package from `zeff.toml` and the lock; `zeff check` then reports every call that used it |
| `zeff packages` | Lists the project's packages with version, licence, validated badge and the functions each provides |
| `zeff vendor` | Copies the packages a project uses into `.zeff/packages/`, so a replication package needs no network; `zeff run` prefers the vendored copies |
| `zeff publish` | Runs the help contract and the conformance tests locally, builds the component if there is one, signs the archive and submits it to the registry |

A run uses the lock, never the requirement (Z0703). The desktop stores packages in `~/.zeff/packages/<name>/<version>/`; the browser caches them in its private file system, fetched on first use, and nothing but the package name leaves the machine.

**The registry.** A signed, static index in the style of Cargo's sparse registry, served from a static host, with package archives on a release host: it costs nothing to run. Each index entry carries the version, the hash, the engine range, the licence and the badge. The registry's own continuous integration re-runs a submitted package's conformance tests on all four targets (section 13) before it grants the *validated* badge; a package whose tests do not run, or fail, is listed without the badge, and results from it are marked in the run record. A yanked version stays downloadable for existing lock files, is never chosen anew, and `zeff audit` flags the runs that used it.

**Trust and determinism.** Components run sandboxed: no network, file or clock access, only the frames and arguments passed to them (section 8.3, point 6). Zeff-source packages inherit the language's own restrictions and may not call `external`. Components run as WebAssembly natively as well as in the browser, which makes their floating point bit-identical by construction, so the determinism contract covers them without a special case.

### 8.5 The `datasets` package

`datasets`, eleventh in tier 1, ships every dataset the help pages, tests and samples use, and lets a user load one by name. It is also the package behind the `zeff:` data root, so the two spellings are one thing:

```
let wages = dataset(wages)                            // by name, with labels, categories and panel declaration
let wages = import("zeff:wages.csv")                  // the data root the help pages use; Parquet is also there
datasets()                                            // name · rows × columns · kind · licence · source · size
```

**Two kinds of dataset, one rule each.**

| Kind | Rule |
| --- | --- |
| Public, open access | Redistributable under a stated licence: CC0, CC-BY 4.0, ODC-BY or ODbL, or public-domain government data. Each ships with its source URL, retrieval date, checksum, citation and the cleaning script that turned the raw file into the shipped one, so the derivation is reproducible. No "licence unknown", no scraped data, nothing beyond what the source itself publishes |
| Synthetic | Generated by a Zeff script shipped in the package, with its seed, so the data re-generate bit for bit; the true parameters are documented (the synthetic `wages` has a return to education of 0.074), which gives help examples stable numbers and truth-recovery tests a known answer |

**Help.** Every dataset has a help page under the contract of section 9.1, in the shape R gives `?mtcars`: Summary, Description, Format (each variable's name, type, label, units and missing codes, generated from the file's schema), Source or Generation, Licence and citation, References, Examples. `zeff help wages` prints it; Zemp shows it in the variable view. A dataset without a complete page does not ship.

| Rule | Detail |
| --- | --- |
| Immutability | A dataset never changes within an engine version; a corrected one gets a new name (`wages_v2`), because a replication package depends on the old |
| Size | Datasets under a megabyte, the ones examples and tests use, ship inside the engine; larger ones are fetched on first use from the registry, hash-checked and cached in `~/.zeff/datasets/` or the browser's private storage; `zeff vendor` copies the ones a project used into its replication package, and the offline bundle carries them for a machine without network (section 2.1) |
| Formats | Each dataset is stored as Parquet with labels and categories, and as CSV; `dataset(name)` reads the Parquet |
| The 1.0 set | Synthetic: `wages`, `firms`, `staff`, `counties`, `loans`, `engagement`, `pupils`, `sims`; public: `sleep` (Student 1908) and others as their licences are verified; candidates from applied work enter with their cleaning scripts once their licences are confirmed |

### 8.6 The `web` package: data from APIs (from 1.1)

Zeff scripts reach the network only through `fetch`, and only in a project that allows it (`network = true` under `[project]` in `zeff.toml`). The design is the discipline of R's `pins` and `targets`: a request is made once, recorded and cached, and the script then runs from the cache like any other file, so a fetched dataset is as reproducible as an imported one.

**Sources.** `fetch` is the first of a family. Anything a project reads from outside its folder and data roots, an API, a database server, a survey platform or a cloud folder, is a *source*, and every source follows the same four rules: it is enabled per project in `zeff.toml`; credentials come only through `secret()`; every response is hashed, cached and recorded in the run record; and it is replayed by default, fetched again with `--refresh` and forbidden with `--offline`. Database queries and survey-platform downloads arrive as further source functions after 1.0 (section 14.1), each with its own key under `[project]` beside `network`.

```
let gdp = fetch(
    "https://api.worldbank.org/v2/country/all/indicator/NY.GDP.MKTP.CD",
    params: {format: "json", per_page: 100, date: "2000:2024"},
    as: json,
    records: "1",                                     // the array of records in the response
)
    .select([date, value])

let prices = fetch(
    "https://api.example.org/resource/...",
    params: {`api-key`: secret("DATA_API_KEY"), format: "csv", limit: 1000},
    as: csv,
    pages: {param: offset, step: 1000, until: empty},
)
```

| Function | Rule |
| --- | --- |
| `fetch(url, params: Record, headers: Record, body: Record, as: json \| csv \| text \| parquet, records: Str, pages: Record, cache: Bool = true)` | A GET request, or a POST when `body:` is given. The response is stored in `.zeff/fetched/` under its hash and parsed by the `import` reader for its format (`records:` as for JSON files). `pages:` follows offset, page-number or cursor pagination into one frame. The run record stores the URL with secrets removed, the parameters, the time, the status and the response's hash |
| `secret(name)` | Reads a key from the system keychain or `~/.zeff/secrets.toml`, never from the project; its value never appears in a script, a printed value, a run record or a replication package |
| `flatten(frame)` | Turns record columns from JSON into dotted columns, with the rules `import` uses |
| `rate_limit(per_second: Float)` | Limits requests for the rest of the run, so a loop over pages respects the server |

| Rule | Detail |
| --- | --- |
| Replay | Later runs read the cache; `zeff run --refresh` fetches again, and `--offline` refuses any request not cached. A changed response is a note with both hashes |
| Replication | `zeff vendor` copies fetched responses into `data/fetched/`, readable as `import("fetched:gdp.parquet")`, so a replication package carries the data rather than depending on a server that may change |
| Marking | Results that depend on a fetch are marked in the run record, as results that depend on `external` are |
| Browser | `fetch` works where the server allows cross-origin requests; otherwise Zemp's "Add from URL" fetches through the desktop app or asks for the file |
| Scope | GET and POST with JSON, CSV, text and Parquet responses; no other methods, sockets or streaming. API wrappers (World Bank, IMF, OECD) are ordinary packages built on `fetch` and come through the registry (section 8.4), not the engine |
| Errors | A network failure, a status other than 2xx, or a response that does not parse is an error naming the URL and status (Z0708); `attempt` catches it like any other |

---

### 8.7 Storage: working files, kept files and the Parquet profile

Zeff has no file format of its own. Data on disk is in one of two open formats, each used where it is fastest, and nothing an analysis produces can be read only by Zeff. A format of Zeff's own could not load faster than Arrow IPC, which is the engine's memory layout, nor be smaller than Parquet without years of work, and it would tie every replication package to one program, which is what `.dta`, `.sav` and `.RData` do and what principle 5 forbids.

| Files | Format | Rule |
| --- | --- | --- |
| Working files: the import cache and the result cache in `.zeff/cache/`, read on every run and never shared | Arrow IPC | The in-memory layout written to disk. On the desktop and the command line the file is memory-mapped, so a frame of several gigabytes opens at once and only the columns a script reads are paged in, with nothing to decode; in the browser, where mapping is not available, the buffers are LZ4-compressed, which decodes at memory speed and keeps the private file system small |
| Kept files: `save`, exports, replication packages, the shipped datasets | Parquet, packed with gzip | Several times smaller than Arrow IPC, which matters for disk, downloads and journal uploads; read directly by R, Python, DuckDB and Stata; decoded once per import, into the cache |

**The import cache.** The first import of any file that is not Parquet or Arrow (delimited text, fixed width, Excel, OpenDocument, Stata, JSON, from 0.12.0 SPSS and SAS, and from 1.1 R's own files) stores an Arrow IPC copy in `.zeff/cache/`, keyed by the file's hash and the import options; later runs read the copy, and a changed file or a changed option is parsed again. Parquet files are read in place, with column projection and the row-group skipping below. Stata, SPSS and SAS files are therefore parsed once: `save` still writes them, for colleagues who work in those programs, but Zeff never works from them.

**Parquet writing.** Every file `save` writes is deterministic: fixed writer settings (gzip at level 6 in place of zstd at level 3, which has no packer in Rust at that setting (zeff_open_decisions.md, #406), row groups of 1,048,576 rows, dictionary encoding for text and categories, statistics and a page index for every column), so the same frame gives byte-identical files on every target and `zeff verify` compares output files by hash (section 2.1). A panel is written sorted by unit and time, and any other frame in the order it has, so the row-group statistics let a `where` on the sort key skip whole row groups: from 1.1, lazy chains read only the columns a chain uses and the row groups a `where` cannot rule out. The file carries the column metadata store and the extension types (section 4.3 of the Language Reference) under the profile below.

**The Zeff Parquet profile.** A public, versioned page (the file's key–value metadata holds `zeff.profile = "1"`) that fixes what a Zeff-written Parquet or Arrow file carries beyond plain Parquet: the frame keys (`zeff.panel`, the unit and time variables; `zeff.source`; `zeff.engine`); the column keys of section 4.3 of the Language Reference, each stored as JSON in the field metadata under `zeff.<key>` (`label`, `value_labels`, `missing_codes`, `measure`, `unit`, `question`, `source`, `format`, `crs`); the category encoding (an Arrow dictionary with `zeff.ordered` and `zeff.contrast`, and in a Parquet file `zeff.levels`, the levels in their order, since such a file keeps only the levels its rows hold, in the order they are met, and for the same reason does not mark the Arrow type as ordered: zeff_open_decisions.md, #408); the file key `zeff.columns`, which repeats every column's keys as one JSON object by the column's name, for the tools that show a file's keys and not a field's, R's `arrow` among them (#407); and the extension type names and versions of the opaque types, using community names where they exist (`geoarrow.wkb` for `Geometry`) and `zeff.` names otherwise (`zeff.fileref`, `zeff.period`). A reader that does not know a key ignores it, and a file without the profile key is ordinary Parquet and imports like one from any other tool. Readers that turn the profile into `haven` labels and factors in R, or categoricals in pandas, are small packages outside the engine (section 14.1, Ecosystem). The page is `zeff_parquet_profile.md`, beside this document. It is published with 0.11.0, when the Parquet reader and writer arrive, and its version changes only with an edition.

**Hashing.** Every input file, cached copy, output file and fetched response is hashed with BLAKE3, which runs on all cores and is several times faster than SHA-256 on large files; the run record stores the hash with the algorithm's name, so a record stays readable if the algorithm ever changes, which it does not within edition 2027. A file whose size and modification time are unchanged since it was last hashed keeps its hash, as the schema cache keeps its schema (section 11 of the Language Reference); `zeff run --fresh` and `zeff verify` hash everything again, and with that read every schema and parse every import again, whatever the caches hold. Engines, packages and archives keep their SHA-256 checksums and minisign signatures (section 2.1), which are a different matter: trust, not change detection.

**Memory accounting.** A memory-mapped file counts against the memory budget (section 8.3, point 7) by the pages a step has touched, not by its size, and the estimate made before a step counts the columns the step will read, so a 10 GB file on the desktop is not refused by a script that reads three columns of it. In the browser nothing is mapped, and a cached copy counts in full once decoded.

**Results, and several objects in one file.** `save` writes one frame. Fitted results need not be saved in 1.0: the result cache and `zeff run` reproduce them exactly, and `fit.estimates()` saves what a table or a plot needs. Whether a file holding several frames and results together arrives with the heavy models of 1.14 (a zip of Arrow files and JSON result descriptions in the versioned form of section 8.3, point 5, never a binary format of Zeff's own) is an open decision (section 15).

---

## 9. Function catalogue

Each package's functions by group. Usage, behaviour, R and Stata equivalents, purpose tags, release, status and implementation language for each are in zeff_functions.csv; the conventions there are: usage is written `name(required, optional: Type = default)`; `a | b` lists the allowed values; a leading `data.` marks a frame method, `fit.` a method on any result, and `iv.`, `did.`, `lasso.`, `forest.`, `sem.`, `lca.`, `fits.`, `med.`, `matching.` and `meta.` a method on that result type only; `g.` marks a method on a causal graph and `distribution.` one on a distribution.

### 9.1 The help contract

Every function in this catalogue, built in or written in a project module, ships with a help page, and a function without a complete one does not exist: the engine does not build with a built-in function whose page is incomplete, and `zeff check` fails a module in `functions/` whose function lacks one (Z0319). The page follows R's manual pages, the best in the field, with two differences. Usage and Arguments are generated from the signature, so the help can never disagree with the code (R's "codoc mismatch" cannot happen), and every example is run by the test suite, so the help can never go stale. `zeff help reg` prints the page; the editor shows the summary in completion and the page on hover (section 12); Zemp builds each dialog's labels and tooltips from Arguments and offers the examples as "Try it"; the reference manual on the website is generated from the same files. One source, four views.

An interface that sets the page itself reads it as data (zeff_open_decisions.md, #388): `zeff help <name> --format json`, and the same record through the web host, gives the page in the parts of the table below, each argument with its name, type, default and sentence and each example with the output the engine printed, beside the text the command line prints. The record states the version of its form, and a test holds that the parts of every page, joined, are its text.

| Part | Content | Source | Required |
| --- | --- | --- | --- |
| Summary | One line under 80 characters that completes "`reg` — …" | Written | Always |
| In brief | The two or three commonest forms of the call, each a statement with one line saying what it does, read before anything else | Written | Functions with more than one way of being called: several usage forms, or two or more optional arguments of the function's own (shared arguments not counted) |
| Usage | The signature with defaults, in method form (`data.reg(...)`); several forms when a function has them (`t_test`) | Generated | — |
| Description | What the function does and how, in one to three paragraphs, and what differs from R and Stata | Written | Always |
| Arguments | One entry per parameter in signature order: type, default and meaning. A shared argument (section 6 of the Language Reference) takes its text from the shared table, so `se:` reads the same everywhere, and the function may add one sentence | Written per parameter; shared text inserted | Every parameter |
| Value | The type returned and what it holds; for a result type, the methods that apply to it | Written; the method list generated from the interfaces (section 8.1, rule 5) | Always |
| Missing values | What the function does with `NA`: the values or rows it drops, counts or produces, and what it prints when it does | Written | Every function that reads data: one that takes or returns a frame, a variable, a column, terms or a formula |
| Details | Algorithm, formulas, edge cases, canonical order, under short headings where the function has several distinct matters to explain | Written | Statistical methods (closed form, distribution, iterative and stochastic classes) |
| A common mistake | The wrong call a newcomer is most likely to write, the diagnostic the engine prints for it (its message and help, as the engine prints them) and the corrected call | Written | Every function with a coded diagnostic of its own |
| Coming from R or Stata | The equivalent calls, as a table of three columns (Zeff, R, Stata), then the differences that would surprise a user of either | The first line generated from the catalogue's `equivalent` column; the table and the differences written | Every function whose `equivalent` column names a function or command |
| Related tasks | "To do this other thing, use that function", one line each; the function named is checked against the registry | Written | Where it helps |
| Warnings and notes | Every diagnostic the function can raise and when | Generated from the diagnostics the implementation declares, and checked both ways: a code raised but not declared, or declared but never raised, fails the build. For a function written in Zeff, generated from the functions its body calls and from the codes it gives `warn` and `note` (section 5.4 of the Language Reference); a code no warning has fails the build. A built-in written in Zeff also carries two short lists, kept beside its file: the codes of the called functions that its body cannot raise, each with its reason, which are left off the page, and the codes of its own operators and conditions, each with when, which are put on it. A line that no longer applies fails the build, and the tests raise every code left on such a page through the function | — |
| Accuracy | Accuracy class, reference software with versions, datasets, and the latest conformance result | Generated from the catalogue and the conformance suite (section 13) | — |
| References | The definition implemented, with chapter, page or equation | Written | Statistical methods |
| See also | Related functions, checked against the registry | Written | Always |
| Examples | Statements with their printed output, each example opening with a caption, a comment line saying what it shows; every optional argument of the function's own appears in at least one example, and every example runs on the datasets that ship with the engine (`dataset(wages)`, `import("zeff:wages.csv")`, a built-in data root) or on values written in the statement, never on a file of its own; `zeff test` runs a project's, the conformance suite runs the built-ins', and the output is compared | Written | At least one |
| Availability | Package, tier, release, status, purpose tags | Generated from the catalogue | — |

**Sources.** A built-in function written in Rust has one Markdown file per function in its package crate (`regress/help/reg.md`), with the parts above as headings; paragraphs, `code`, bullet lists, level-three headings inside Details, a table of three columns under Coming from R or Stata and a comment line (`// …`) as the caption of an example are the only markup. The build compiles every file into the function registry (section 8.1, rule 1) and fails on a missing file or heading, an argument without an entry or an entry naming no parameter, a missing reference for a statistical method, an unknown name under See also, an example that fails or prints something else, or a diagnostic mismatch. A function written in Zeff, built in or in a project, carries the same content in `///` lines (section 5.3 of the Language Reference): the summary line, description paragraphs, one `parameter: text` line per parameter, `returns: text`, optional `details:`, `reference:`, `see also:`, `in brief:`, `missing values:`, `common mistake:` (with `mistake call:` and `mistake prints:` for the wrong call and what the engine prints), `coming from:` (a row `zeff | R | Stata`, or a sentence) and `related:` lines, an `example:` line as the caption of the example that follows, and `> statement` examples followed by their output. For a module in `functions/`, `zeff check` requires the summary, every parameter, `returns:` and one example (Z0319), and of a private helper, whose name begins with `_`, the summary line alone (open decision #269); a `fn` inside a script needs only the summary line (W0303 without it), since Zemp uses it for the function's dialog. A help line that names a parameter the function does not have is an error (Z0320). In the `fn` line of a built-in's file, and there only, a parameter may be declared with several types, `x: Bool | Int | Float | Str` or `x: List | Column`, and the result typed `Join` (the one type of the arguments, section 3.7 of the Language Reference) or `Same` (the first argument's); the body is checked once per type, as it is once per column form, under at most 256 forms in all, and a call runs the form of its arguments' types (open decision #68). A project function declares one type per parameter. There too, and there only, the first parameter may be written `data: Frame = enclosing`: it is the enclosing frame, the frame of the frame method the call stands in (the group's rows under `by:`), which the engine supplies at the call and which the usage line and the page leave out, since a call never gives it; a call that stands in no frame method is refused (Z0401), as `n()` is (open decision #69). A project function takes the frame as an argument. A list of variables given to a built-in written in Zeff is resolved against the frame the function works on, its first argument or the enclosing frame, before the body sees it: a range is expanded by position, each name stands once, and a name the frame lacks (Z0101) or a range that runs backwards (Z0401) is refused in the words of the verbs written in Rust, so that `for v in vars` and `name_of(v)` meet plain names (open decision #90); a `Vars` given to a project function is the names as written. There too, and there only, `error` takes `code:` and `argument:` (section 5.4 of the Language Reference): the code is one of the engine's error codes with an explained page, checked when the registry is built, and joins the page's "Warnings and notes" as the codes given to `warn` and `note` do (open decision #89).

**References as entries.** From release 0.10.0 (zeff_open_decisions.md, #135) a page of the engine does not write a reference out. Each package keeps one file, `references.txt`, of the works its pages refer to, one entry for a work: a key in square brackets, then its fields (`authors`, several separated by `; `, each written `Family, I. I.` with the initials as the work prints them, or in braces when it is an organisation or a name the work gives alone, `{R Core Team}`, `{Student}`, so that no author lacks initials (open decision #418, A3); `editors`, `year`, `title`, `edition`, `book` and `book_editors` for a chapter, `journal`, `volume`, `issue`, `pages`, `publisher`, `address`, `note`, `url`, `doi`), of which only the title is required. Under References a page gives one line for each work: its key, and after a comma the place in the work the page rests on, which is the page's own text (`abramowitz1964, chapter 6`); after ` | `, the options of the function that rest on the work (`mackinnon1985 | se: robust, se: hc2`), which `cite` reads for a fit; or a remark that begins `note: ` and is printed as written. The line the reader sees is written from the entry in one form, authors and year, title, where it appeared, then the place, so that a work is spelt one way on every page. The contract refuses a page of the engine whose line is neither a key of its package's file nor a remark, a remark that is itself a reference (it holds a year in brackets), and a file that does not read; the tests hold that every entry is used and that one key is one work in every package. A function a user writes in a project keeps its `reference:` lines as text.

**The contract of 0.8.0.** The parts In brief, Missing values, A common mistake, Coming from R or Stata and Related tasks, the caption of every example, the rule that every optional argument appears in an example and the rule that every example runs on the shipped datasets were added at release 0.8.0 (open decision #103). Every function released at 0.8.0 or later meets them in the commit that ships it; the pages written before 0.8.0 were revised package by package through releases 0.8.0, 0.9.0 and 0.10.0, and until a page was revised the build held it to the contract as it stood, through one list of the pages not yet revised kept with the registry, from which each page was struck as it was revised. The list was empty at 0.10.0 and was removed there with its check: from 0.10.0 the build holds every page to the contract in full. A module in `functions/` is held to what Z0319 requires and no more.

**Files.** Help is always one file per function; code is one file per function only when it is written in Zeff.

| Written in | Code | Help |
| --- | --- | --- |
| Rust (built-in) | One module per family of related functions in the package crate's `src/` (`regress/src/ols.rs` for `reg`, `regress/src/iv.rs` for `ivreg` and `first_stage`, `glm/src/binary.rs` for `glm` with `family: binomial`), so functions that share private helpers, such as one fitting loop or one variance routine, share a module instead of copying code; `src/lib.rs` registers the package's functions | One Markdown file per function in the crate's `help/`, named as the function's entry in zeff_functions.csv without its receiver prefix where the package has one home for the name (`help/reg.md`, `help/first_stage.md`) and with it where the name needs one (`identify/help/g.plot.md`, `dist/help/dist.normal.md`); a name with two homes (section 8.1, rule 6) has one page in each package that defines it |
| Zeff (built-in, Zeff-source package, or a project's `functions/`) | One `.zeff` file per function in the package's or project's `functions/`, named after it (`functions/share_missing.zeff`); a function and private helpers that only it uses may share its file, and a small family always read together (a shorthand and the function it wraps) may share a file named after the family's main function | In the same file, as `///` lines above each `fn` |

```
packages/tier2/regress/          a first-party package crate
    Cargo.toml
    src/lib.rs                   registers reg, ivreg, first_stage, r_squared, …
    src/ols.rs                   reg and its tall-skinny QR fit
    src/iv.rs                    ivreg, first_stage
    src/diagnostics.rs           r_squared, influence, vif, design
    src/terms.rs                 interact, event
    help/reg.md  help/ivreg.md  help/first_stage.md  help/r_squared.md
    help/influence.md  help/vif.md  help/design.md  help/interact.md  help/event.md
    tests/                       reference, edge-case and property tests
    functions/                   functions of this package written in Zeff, one per file
```

The registry build (section 8.1, rule 1) matches help to functions by name, whatever module defines them: it fails on a registered function with no help file and on a help file that names no registered function, so moving a function between modules never touches its help, and the page count always equals the function count.

**Datasets.** A dataset of the `datasets` package (section 8.5) has a page of the same kind: Summary, Description, Format (every variable's name, type, label, units and missing codes, generated from the schema), Source or Generation (the cleaning or generating script and its seed), Licence and citation, References, Examples; `zeff help wages` prints it, and a dataset without a complete page does not ship.

```
/// Share of rows where a variable is missing.
///
/// Counts the rows where `var` is `NA` and divides by the row count. An empty frame gives `NA`
/// with a warning, never a division by zero.
///
/// data: The frame to check.
/// var: The variable whose missing values are counted.
/// returns: The share, a Float between 0 and 1.
/// see also: n_missing, is_missing, drop_missing
///
/// > import("zeff:wages.csv").share_missing(educ)
/// 0.0125
fn share_missing(data: Frame, var: Var) -> Float {
    data.where(is_missing(var)).n_rows() / data.n_rows()
}
```

**The index of methods and the pages of the language** (zeff_open_decisions.md, #211, stage 2 and item 8; #315; #316). Beside the pages of the functions the engine holds two further kinds of page, written in its own words, compiled into it and held by its tests as the pages of the functions are. A *method* is what an analyst asks for, which is often an option rather than a function (clustered standard errors are `reg(cluster:)`): its page has a name, one line, the call, a few sentences, one example on a shipped dataset with the output the engine printed, the functions and options it uses, each with the line of its own page, how R and Stata write it, and its neighbours. The methods are grouped in topics of the analyst's work, in a fixed order; `zeff help methods` prints the index and `zeff help method <name>` a method. A *page of the language* does the same for a part of the language a script is written in (values and types, missing values, `for` loops, formulas and the rest): one line, a few sentences, one example with its output, the rules worth knowing, R's and Stata's forms, the functions it names, and the words of the language it is found by; `zeff help language` prints the list, `zeff help language <name>` a page, and `zeff help <word>` the page of a word that no function, package or dataset has (`let`, `NA`, `for`). Three rules hold for both, and a break of any fails `cargo test`: every example prints what its page says; every function and option a page names is the registry's; and every function the engine implements is used by a method or named by a page of the language, so that a reader who starts from either list reaches every help page. An interface is given the index, the list and each page as JSON (`methods`, `method`, `language` and `language_page` of `zeff-web`), each page carrying the link it is asked for by, `zeff://method/<file name>` or `zeff://language/<file name>`; it shows what the engine in use holds and nothing of a later release.

### 9.2 The functions by package

#### `core` (tier 0) · 79 in 1.0, 0 proposed, 3 on the roadmap

- **Maths:** `abs`, `sign`, `sqrt`, `exp`, `log`, `log2`, `log10`, `log1p`, `expm1`, `round`, `floor`, `ceil`, `truncate`, `min`, `max`, `clamp`, `div`, `mod`, `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `logit`, `inv_logit`, `factorial`, `choose`, `gamma`, `log_gamma`, `beta`, `is_finite`, `PI`, `E`
- **Types and categories:** `to`, `is`, `type_of`, `vars`, `with_outcome`, `category`, `levels`, `base`
- **Collections:** `len`, `first`, `last`, `unique`, `sorted`, `reversed`, `any`, `all`, `append`, `keys`, `is_in`, `seq`, `equal`, `table`, `map`, `filter`, `reduce`
- **Missing values:** `is_missing`, `coalesce`, `n_missing`
- **Program:** `print`, `warn`, `note`, `error`, `assert`, `name_of`, `attempt`, `iterate`, `seed`, `timer`, `version`, `help`
- **Planned before 1.0, by release:** `cross` (0.12.0); `matrix`, `vector`, `transpose` (0.13.0)
- **Roadmap, by release:** `diagram` (1.2); `outer`, `apply` (1.15)

#### `time` (tier 1) · 16 in 1.0, 0 proposed, 2 on the roadmap

- **Dates:** `date`, `datetime`, `today`, `now`, `year`, `month`, `day`, `weekday`, `quarter`, `week`, `hour`, `minute`, `second`, `start_of`, `add_time`, `time_between`
- **Roadmap, by release:** `duration`, `to_timezone` (1.2)

#### `text` (tier 1) · 14 in 1.0, 0 proposed, 0 on the roadmap

- **Text:** `upper`, `lower`, `trim`, `contains`, `starts_with`, `ends_with`, `replace`, `extract`, `split`, `join`, `slice`, `pad`, `format`, `n_chars`

#### `data` (tier 1) · 68 in 1.0, 0 proposed, 12 on the roadmap

- **Frames:** `frame`, `import`, `n_rows`, `n_cols`, `variables`, `values`, `describe`, `suggest_kinds`, `head`, `tail`, `where`, `select`, `drop`, `rename`, `add`, `update`, `sort`, `distinct`, `duplicates`, `sample`, `merge`, `append`, `to_long`, `to_wide`, `aggregate`, `panel`, `drop_missing`, `label`, `recode`, `save`
- **Column functions:** `lag`, `lead`, `diff`, `running`, `row_number`, `rank`, `bin`, `standardize`, `center`, `between`, `row`, `winsorize`, `fill_missing`
- **Reducers and summaries:** `mean`, `sd`, `variance`, `median`, `iqr`, `mad`, `quantile`, `min`, `max`, `sum`, `n`, `n_distinct`, `skewness`, `kurtosis`, `summary`, `tabulate`
- **Planned before 1.0, by release:** `unnest`, `cross`, `subsets`, `expand`, `rescale` (0.12.0); `moving_average`, `growth_rate`, `index_number`, `rolling` (0.15.0)
- **Roadmap, by release:** `external` (1.1); further options of `where`, `drop_missing`, `distinct`, `merge` (1.2); `gini`, `theil`, `atkinson`, `herfindahl`, `lorenz` (1.5); `stream` (1.8)

#### `dist` (tier 1) · 22 in 1.0, 0 proposed, 0 on the roadmap

- **Distributions:** `dist.normal`, `dist.lognormal`, `dist.t`, `dist.chi2`, `dist.f`, `dist.binomial`, `dist.poisson`, `dist.negbinomial`, `dist.uniform`, `dist.exponential`, `dist.gamma`, `dist.beta`, `dist.weibull`, `dist.logistic`, `dist.hypergeometric`, `dist.tukey`, `dist.truncated`, `dist.mixture`
- **Methods on a distribution:** `pdf`, `cdf`, `quantile`, `draw`

#### `results` (tier 1) · 25 in 1.0, 0 proposed, 3 on the roadmap

- **Result interface:** `summary`, `estimates`, `std_errors`, `p_values`, `ci`, `n_obs`, `export`; on a `TestResult` alone, `statistic`, `df`, `effect_size`, `h0`, `h1`, `alternative` (open decision #94)
- **Estimator interface:** `coef`, `vcov`, `fit_measures`, `predict`, `residuals`, `fitted`, `compare`, `test`, `derive`, `margins` (0.9.0; for `reg` and `glm` in 1.0)
- **Planned before 1.0, by release:** `contrasts`, further options of `predict` (0.14.0)
- **Roadmap, by release:** further options of `export` (1.2); further options of `export` (1.28)

#### `stats` (tier 1) · 26 in 1.0, 0 proposed, 6 on the roadmap

- **Association:** `correlation`, `covariance`
- **Tests:** `t_test`, `wilcoxon_test`, `anova` (one-way and factorial, with `type:`), `posthoc`, `kruskal_test`, `variance_test`, `chi2_test`, `fisher_test`, `proportion_test`, `mcnemar_test`, `shapiro_test`, `ks_test`, `p_adjust`
- **Planned before 1.0, by release:** `power.t_test`, `power.proportion_test`, `power.anova`, `mde` (0.13.0); `spline`, `normality_test` (0.14.0); `repeated_anova`, `friedman_test`, `manova`, `hotelling_test`, `cov_test` (0.16.0)
- **Roadmap, by release:** `effect_size`, `kernel_reg` (1.2); `ci_median`, `cochran_q_test`, `sign_test` (1.5); `tost` (1.17); `levene_test`, `bartlett_test` (after 1.0)

#### `optim` (tier 1) · 0 in 1.0, 0 proposed, 11 on the roadmap

- **Roadmap, by release:** `lp`, `mip` (1.5); `minimize`, `root`, `gradient`, `hessian`, `mle`, `gmm`, `nlp` (1.15); `stochastic_program`, `robust_program` (1.22)

#### `resample` (tier 1) · 2 in 1.0, 0 proposed, 5 on the roadmap

- **Planned before 1.0, by release:** `bootstrap`, `permutation_test` (0.13.0)
- **Roadmap, by release:** `holdout`, `folds`, `training`, `testing` (1.4); `jackknife` (1.6)

#### `survey` (tier 1) · 0 in 1.0, 0 proposed, 8 on the roadmap

- **Roadmap, by release:** `survey`, `total`, `ratio`, `replicate_weights`, `design_effect`, `poststratify`, `rake`, `calibrate` (1.17)

#### `plot` (tier 1) · 42 in 1.0, 0 proposed, 88 on the roadmap

- **Grammar (section 7.6 of the Language Reference):** `plot`; marks `points`, `lines`, `step`, `bars`, `area`, `ribbon`, `text`, `tile`, `rug`, `hline`, `vline`; statistical layers `histogram`, `density`, `boxplot`, `errorbars`; `scale_x`, `scale_y`, `scale`, `coord`, `facet`, `labels`, `legend`, `theme`, `annotate`
- **Shorthands:** `histogram`, `scatter`, `line`, `bar`, `boxplot`, `density`, `qq_plot`, `heatmap`
- **Result plots:** `plot`, `coef_plot`, `residual_plot` (0.10.0; for `reg` and `glm`, zeff_open_decisions.md, #218)
- **Planned before 1.0, by release:** `ecdf`, `sample_flow` (0.13.0); `prediction_plot` (0.14.0); `scatter_matrix` (0.16.0)
- **Roadmap, by release:** `smooth`, `violin`, `aggregate`, `arrange`, `computed`, `paths`, `segments`, `rects`, `polygons`, `raster`, `brackets`, `highlight`, `callout`, `inset`, `margins`, and further options of `plot`, `errorbars`, `text`, `points`, `area`, `histogram`, `aggregate`, `boxplot`, `scale_x`, `scale`, `facet`, `legend`, `annotate`, `labels`, `theme`, `arrange`, `coef_plot` (1.2); `bins2d`, `mosaic`, `violin`, `hexbin`, `dotchart`, `dumbbell`, `likert`, and further options of `heatmap` (1.5); `slope_plot`, `comparison_plot`, and further options of `smooth` (1.6); `geometry`, and further options of `scale`, `coord`, `annotate`, `plot` (1.15); `qq`, `ridges`, `beeswarm`, `halfeye`, `raincloud`, `density2d`, `ellipse`, `curve`, and further options of `density` (1.16); `contour`, `trace_plot`, `posterior_plot`, `ppc_plot` (1.17); `dotplot`, `pointdensity`, `hull`, `magnify`, `parallel_coordinates`, `slopegraph`, `lollipop`, `bump`, `waffle`, `treemap`, `alluvial`, `upset`, `calendar`, `animate`, `surface`, and further options of `text`, `annotate`, `scale_y`, `scale`, `coord`, `facet` (1.28)

#### `datasets` (tier 1) · 2 in 1.0, 0 proposed, 0 on the roadmap

- **Datasets:** `dataset`, `datasets` (section 8.5)

#### `web` (tier 1) · 0 in 1.0, 0 proposed, 4 on the roadmap

- **Roadmap, by release:** `fetch`, `secret`, `flatten`, `rate_limit` (1.1)

#### `publish` (tier 1) · 2 in 1.0, 0 proposed, 0 on the roadmap

- **Tables and export:** `report` (in `results` until release 0.10.0; zeff_open_decisions.md, #141)
- **Citations:** `cite` (0.10.0; zeff_open_decisions.md, #135)
- **To come:** `render` and the reports written in Markdown follow after 1.0, and enter the catalogue when their release is planned

#### `regress` (tier 2) · 18 in 1.0, 0 proposed, 7 on the roadmap

- **Models:** `reg`, `ivreg`
- **Linear-model methods:** `r_squared`, `influence`, `vif`, `design`, `first_stage`, `ar_test` (the generic result methods are in `results`)
- **Formula terms:** `interact`, `event`
- **Result plots:** `influence_plot` (0.10.0; zeff_open_decisions.md, #218)
- **Planned before 1.0, by release:** `power.reg` (0.13.0); `quantile_reg`, `het_test`, `spec_test`, `binscatter` (0.14.0); `serial_test`, `event_plot` (0.15.0)
- **Roadmap, by release:** `vif_plot`, `first_stage_plot`, `ar_plot` (1.2); `partial_plot`, `component_plot` (1.6); `wild_bootstrap`, `ivreg` with `method: liml` (1.18)

#### `glm` (tier 2) · 9 in 1.0, 0 proposed, 7 on the roadmap

- **Generalized linear models:** `glm` (`family: binomial`, with the logit and probit links)
- **Methods on a binary fit:** `curve`, `confusion`, `calibration` (0.10.0; the table with the Hosmer–Lemeshow statistic, zeff_open_decisions.md, #218)
- **Planned before 1.0, by release:** `glm` with `family: poisson | negbin | gamma | quasibinomial`, `ordinal`, `multinomial`, `tobit`, `selection` (0.14.0)
- **Roadmap, by release:** `beta_reg`, `zero_inflated`, `hurdle`, `rootogram_plot` (1.7); `surv`, `survival_plot`, `zph_plot` (1.10)

#### `multilevel` (tier 2) · 2 in 1.0, 0 proposed, 5 on the roadmap

- **Planned before 1.0, by release:** `panel_reg`, `hausman` (0.15.0)
- **Roadmap, by release:** `mixed`, `growth`, `ranef_plot`, `trajectory_plot` (1.11); `dynamic_panel` (1.21)

#### `explore` (tier 2) · 9 in 1.0, 0 proposed, 3 on the roadmap

- **Planned before 1.0, by release:** `pca`, `correspondence`, `mds`, `missing_pattern`, `mcar_test`, `outliers`, `scree_plot`, `biplot`, `loadings_plot` (0.16.0)
- **Roadmap, by release:** `impute`, `missing_plot` (1.17); `embed` (1.28)

#### `series` (tier 2) · 5 in 1.0, 0 proposed, 5 on the roadmap

- **Planned before 1.0, by release:** `arima`, `ets`, `vector_ar`, `forecast`, `acf_plot` (0.15.0)
- **Roadmap, by release:** `seasonal_plot`, `lag_plot`, `irf_plot` (1.10); `state_space`, `dynamic_factor` (1.23)

#### `latent` (tier 2) · 12 in 1.0, 0 proposed, 7 on the roadmap

- **Planned before 1.0, by release:** `efa`, `kmo`, `factor_count` (0.16.0); `model`, `cfa`, `sem`, `effects`, `loadings`, `mod_indices`, `factor_scores`, `latent_growth`, `path_plot` (0.17.0)
- **Roadmap, by release:** `lca`, `pick`, `profiles`, `lpa`, `profile_plot` (1.13); `lta`, `growth_mixture` (1.26)

#### `measure` (tier 2) · 9 in 1.0, 0 proposed, 11 on the roadmap

- **Reliability:** `reliability`
- **Planned before 1.0, by release:** `item_stats`, `icc`, `kappa` (0.16.0); `composite_reliability`, `ave`, `fornell_larcker`, `htmt`, `invariance` (0.17.0)
- **Roadmap, by release:** `bland_altman`, `agreement_plot` (1.11); `polychoric` (1.12); `alignment` (1.25); `irt`, `dif`, `g_study`, `scalability`, `item_plot`, `information_plot`, `wright_map` (1.26)

#### `learn` (tier 2) · 1 in 1.0, 0 proposed, 37 on the roadmap

- **Planned before 1.0, by release:** `penalized` (0.14.0)
- **Roadmap, by release:** `tree`, `score`, `confusion_plot`, `gain_plot` (1.4); `penalty_plot` (1.6); `random_forest`, `boosting`, `svm`, `knn`, `naive_bayes`, `neural_net`, `tune`, `calibration`, `shap`, `feature_effects`, `recipe`, `impute`, `standardize`, `center`, `one_hot`, `bin`, `pca`, `winsorize`, `add`, `prepare`, `apply`, `spec.penalized`, `spec.random_forest`, `spec.boosting`, `spec.glm`, `spec.reg`, `learn`, `grid`, `best`, `calibration_plot`, `importance_plot`, `shap_plot` (1.14)

#### `groups` (tier 2) · 1 in 1.0, 0 proposed, 4 on the roadmap

- **Planned before 1.0, by release:** `cluster` (0.16.0)
- **Roadmap, by release:** `silhouette_plot`, `heatmap` (1.5); `topic_model`, `communities` (1.15)

#### `identify` (tier 3) · 7 in 1.0, 0 proposed, 1 on the roadmap

- **Causal graphs:** `dag`, `adjustment_sets`, `implied_independencies`, `instruments` (zeff_open_decisions.md, #159), `check`, `exclusion_check` (the exclusion-restriction check on an IV fit), `plot` (`g.plot()`, drawing the graph)
- **Roadmap, by release:** further options of `plot` (1.9)

#### `experiment` (tier 3) · 3 in 1.0, 0 proposed, 9 on the roadmap

- **Planned before 1.0, by release:** `randomize`, `balance`, `experiment` (0.15.0)
- **Roadmap, by release:** `factorial_design`, `fractional_design`, `response_surface`, `effects_plot`, `screening_plot`, `surface_plot`, `consort_plot` (1.17); `ri_test`, `bounds` (1.19)

#### `quasi` (tier 3) · 2 in 1.0, 0 proposed, 12 on the roadmap

- **Planned before 1.0, by release:** `did`, `pre_trends` (0.15.0)
- **Roadmap, by release:** `rdd`, `rd_bandwidth`, `density_test`, `synth`, `treatment_plot`, `bandwidth_plot`, `synth_plot` (1.9); `combine`, `did` with `method: sa | dcdh | imputation`, `honest_did`, `shift_share`, `group_time_plot` (1.19)

#### `adjust` (tier 3) · 4 in 1.0, 0 proposed, 7 on the roadmap

- **Planned before 1.0, by release:** `matching`, `weighting`, `doubly_robust`, `overlap` (0.15.0)
- **Roadmap, by release:** `overlap_plot` (1.9); `double_lasso`, `selected` (1.18); `e_value`, `sensitivity`, `rosenbaum` (1.19); `dml` (1.20)

#### `mediate` (tier 3) · 3 in 1.0, 0 proposed, 3 on the roadmap

- **Planned before 1.0, by release:** `mediate`, `moderated_mediation`, `path_plot` (0.17.0)
- **Roadmap, by release:** `mediation_sensitivity` (1.19); `front_door`, `interventional` (1.25)

#### `hetero` (tier 3) · 2 in 1.0, 0 proposed, 9 on the roadmap

- **Planned before 1.0, by release:** `simple_slopes`, `johnson_neyman` (0.14.0)
- **Roadmap, by release:** `subgroups` (1.6); `causal_forest`, `ate`, `importance`, `meta_learner`, `blp`, `gates`, `qte`, `cate_plot` (1.20)

#### `structural` (tier 3) · 0 in 1.0, 0 proposed, 9 on the roadmap

- **Roadmap, by release:** `discrete_choice` (1.7); `smm`, `indirect_inference`, `demand`, `nfxp`, `ccp`, `entry_model`, `simulate`, `welfare` (1.22)

#### `decide` (tier 3) · 0 in 1.0, 0 proposed, 8 on the roadmap

- **Roadmap, by release:** `newsvendor`, `pricing` (1.15); `policy_tree`, `ewm`, `q_learning`, `a_learning` (1.20); `robust_decision` (1.22); `bandit` (1.27)

#### `meta` (tier 3) · 0 in 1.0, 0 proposed, 16 on the roadmap

- **Roadmap, by release:** `effect_convert`, `meta`, `meta_reg`, `forest_plot`, `funnel_plot`, `egger_test`, `trim_fill`, `pet_peese`, `p_curve`, `replication_test`, `influence_plot`, `drapery_plot`, `prisma_plot` (1.17); `spec_curve` (1.19); `meta_3level`, `network_meta` (1.24)

---

---

## 12. Editing Zeff: IDE support

Zeff ships a language server (`zeff lsp`, the Language Server Protocol), a formatter and a syntax grammar, so the same editing help works in Zemp's built-in editor and in any editor that speaks LSP, such as VS Code (free extension). Zemp's editor is described in the Zemp Specification; this section fixes what the language provides to every editor. 1.0 ships completion, signature help, hover, live diagnostics, formatting, highlighting, running and folding; rows marked 1.1 follow.

| Feature | Behaviour |
| --- | --- |
| Completion | After `wages.`: every method valid for a Frame; after a name the script binds only further down, the methods of the type it is bound to at its first binding below the line (the checker still underlines the name); after a value the checker has no type for, nothing, since the underline already says why; inside a call: argument names, then for a fixed-list argument its allowed values, and for a `Var` or `Terms` argument the frame's variables with their types, taken from the cached schemas. Names are matched by their beginning first, then by the starts of their words in turn (`ft` finds `fisher_test`, `dn` finds `dist.normal`), capitals and small letters told apart. A name is not offered inside the value its own `let` binds it to; an earlier binding of the name in reach is |
| Signature help | The function's usage line and the current argument's help while typing |
| Hover | A function's help page (section 9.1), a binding's type and size, a variable's type and missing count |
| Live diagnostics | The checks of section 11 of the Language Reference run as you type, with the same codes and suggestions, before anything runs; steps checked only at run time are marked |
| Quick fixes (1.1) | One-click fixes for suggestions: misspelt names, `if` → `case`, a missing `relation:`, an instrumented variable missing from the formula, pasted lme4 terms to `re:` |
| Formatting | Each line indented as it is typed; the whole script or a selection formatted only when asked (`zeff fmt`); never on save |
| Navigation (1.1) | Go to definition and find references for bindings and project functions; document outline of bindings, functions and model blocks |
| Rename (1.1) | Rename a binding or project function across the project |
| Syntax highlighting | A tree-sitter grammar: keywords, formulas, model-block operators and bare option words each styled distinctly |
| Run | Run the current statement or chain, the selection, or the whole script; results appear in the console and object panel |
| Folding | Chains, model blocks, `case` blocks, functions and sections fold |
| Sections | A comment written as a heading on a line of its own between two statements, `// # Title`, begins a section, and `// ## Title` a subsection; a section runs to the next heading of its level or above. The sections are the document's outline, and the formatter keeps each heading as it was written |
| Snippets | Templates for common analyses (a regression table, an IV model with diagnostics, a two-period DiD, a logistic regression) |
| Inlay hints (1.1) | Optional: the type of each `let` binding and the row count of each frame after a chain step |

**Running code interactively.** A project keeps one live session per window. Running a statement runs it with every statement it reads, directly or through others, that is out of date or not yet run, in script order; a statement that is current is not run again, its result served from the session or the cache. So every result a run leaves is the result of its statement as the script stands, or is marked stale, and the script's own statements cannot put the session out of sync; only a statement typed in the console, which is not in the script, can, and Zemp then marks the session "out of sync". Because bindings never change, re-running a chain simply shadows the old result, and `zeff run` from a clean session always reproduces the script's output exactly.

**Testing.** `zeff test` runs every `assert` and each project function's examples written in its `///` help, so a project can check its own numbers on every run.

---

---

## 13. Accuracy and validation

**Numerical methods.** Sums use compensated summation and variances the two-pass algorithm; OLS is solved by QR decomposition, never by inverting X′X; distribution tails are computed directly rather than as one minus the CDF. The random-number generator gives identical draws on every platform and in the browser; from 1.1, parallel work gets its own reproducible stream per task, so results do not depend on the number of threads.

**Validation.** Every function is compared automatically, on every build, with reference software on shared test data before its release closes. One tolerance cannot fit every method, so each function belongs to an accuracy class, recorded in the `accuracy` column of zeff_functions.csv. The one exception is `external` (1.1), whose results are outside Zeff's guarantees.

| Class | Methods | Tolerance against the reference |
| --- | --- | --- |
| Exact | Data verbs, text, dates, types, collections, tables and plots | Identical output: the same rows, values, labels and layout |
| Closed form | Descriptive statistics, OLS, fixed effects, IV, classical tests | Estimates and standard errors within 1e-6 relative |
| Distribution functions | `pdf`, `cdf`, `quantile` and tail probabilities | Within 1e-12 relative |
| Iterative | Logistic and probit regression in 1.0; Poisson, Callaway–Sant'Anna DiD, CFA, SEM and mixed models after | Started from the reference's start values: estimates and standard errors within 1e-4 relative, log-likelihood or objective within 1e-6 relative |
| Stochastic | `sample` and `draw` in 1.0; bootstrap standard errors, forests, double lasso with cross-validation and latent classes after | Zeff reproduces itself exactly with the same seed, whatever the thread count; against the reference, agreement within Monte Carlo error over 50 seeds; for latent classes, the best log-likelihood across starts within 1e-4 after aligning class labels |

| Also required | Standard |
| --- | --- |
| Random draws | Identical across Windows, macOS, Linux and the browser |
| Resampling with failed draws | The same draws fail on every platform, so skipped draws do not change between machines |
| Cross-platform identity | Every build runs the suite on WebAssembly, x86-64 and ARM64 and requires bit-identical results (section 8.3) |
| Cached and fresh runs | A run from the cache and `zeff run --fresh` give identical output |
| Supported platforms | Bit-identical results are promised on WebAssembly with SIMD128, x86-64 from the baseline instruction set, SSE2 (results do not depend on SSE4, AVX2 or AVX-512 being present) and ARM64; other platforms run the same code but are best effort |

**Conformance protocol.** The validation suite is public and runs on every build. The Zeff Testing Handbook (zeff_testing.md) sets out the full testing routine: kinds of test, the routine on each change and release, how bugs are handled, and the definition of done for each function.

| Element | Rule |
| --- | --- |
| Reference versions | Each Zeff release names the exact versions of R, every R package and Stata it was checked against; a later reference version is adopted only in a new Zeff release |
| What is compared | Estimates, standard errors, test statistics, p-values, confidence limits, log-likelihoods and observation counts; predictions where a method has them |
| When references disagree | Zeff follows the definition its documentation states and records which reference matches (for example CR1 clustered errors with reghdfe's degrees of freedom); the disagreement is listed in the function's help |
| Edge-case datasets | Every method is also run on fixed datasets with missing values, zero variance, perfect separation, singleton clusters and fixed-effect groups, exact collinearity, extreme weights and empty groups; the expected result for each (a value, a warning or an error) is part of the suite |
| Reporting | Each release publishes the suite's results by function and platform |

| Package | Checked against |
| --- | --- |
| core, text, time | R base, stringr, lubridate; Stata functions |
| data | dplyr, tidyr; Stata |
| results | R `coef`, `vcov`, `confint` and `predict` on lm and glm fits; `derive` against Stata nlcom and car::deltaMethod; modelsummary and esttab output for tables |
| dist | R stats distribution functions and Boost.Math tables; truncdist for `dist.truncated` |
| stats | R stats tests and `cor`; Stata ttest, prtest, tabulate |
| plot | Scene snapshots: the same scene for the same data; statistical layers against the functions that compute them; visual checks at pane and journal sizes; text never below 8 pt in exports |
| datasets | Checksums and licence records for every file; synthetic datasets regenerated from their scripts bit for bit |
| regress | R lm and sandwich; fixest, reghdfe, ivreg2; Stata regress, ivregress |
| identify | dagitty: adjustment sets and implied independencies on its test graphs |
| glm | R glm; Stata logit, probit |
| measure | psych; Stata alpha |
| After 1.0 | quasi: did, csdid · Poisson: fixest fepois, ppmlhdfe · latent: lavaan, Stata sem · multilevel: lme4, lmerTest, Stata mixed · adjust, hetero: hdm, Stata dsregress, grf · latent classes: poLCA, Stata gsem |

**1.0 is done when** all six hold:

- Accuracy: every function matches its reference within its class's tolerance on a public benchmark suite
- Brevity: each target analysis is no longer in Zeff than in R or Stata
- Parity: every procedure gives identical results from Zemp's dialogs and from typed Zeff
- Reproducibility: re-running a project on the same data gives identical output
- Speed: a regression with two-way fixed effects on 10 million rows runs within 2× of fixest's time on one thread
- Usability: a researcher new to Zeff runs a fixed-effects panel regression or an IV model within 30 minutes

---

---

## 14. Build order and release plan

**Version numbers.** Releases are numbered major.minor.patch under semantic versioning, as Rust and Cargo number theirs. Each part promises something different:

| Part | Example | What it may change | Scripts written for an earlier version |
| --- | --- | --- | --- |
| Major (x.0.0) | 1.0.0, 2.0.0 | Anything: names, defaults, grammar, printed results; a major release ships with a migration guide, and `zeff fix --edition` rewrites what its new edition can rewrite | May break; 1.0.0 is the freeze, and only 2.0.0 may break a 1.x script |
| Minor (0.x.0, 1.x) | 0.7.0, 1.2 | Before 1.0: anything, since 0.x releases are where the language is shaped, each break listed in the release notes with the rewrite it needs. From 1.0: additions only, new functions, packages, options with defaults that keep earlier behaviour, formats and diagnostics. An addition never changes what an existing script calls or whether it runs: a bare name that a newer engine's built-in would capture is an error (Z0109), and `zeff engine use` rewrites such calls to their full form, and lists the new warning codes the newer engine raises on the project (so `--deny-warnings` never fails on an update unseen), before the pin moves (section 3.6 of the Language Reference) | Before 1.0, may break; from 1.0, run unchanged with the same results |
| Patch (third number) | 0.9.1, 1.2.1 | Fixes only: no new function, name or default; a result changes only where it was wrong, and the release notes and `zeff audit` name every result a patch changes. Patch releases begin at 0.9.0, when the launcher and the engine store arrive; before 0.9.0 a wrong-result fix ships in the next minor release | Run unchanged; a corrected result is the only difference |

Before 1.0 every release is a minor release and is written in full (0.7.0). After 1.0 a minor release is written as 1.2 and a patch as 1.2.1 in prose; pins, tags and `zeff engine` always carry three numbers (`zeff = "1.2.0"`). A version number never goes back to 0.0.x: the first release is 0.1.0. No version has been released: an earlier prototype engine (built as 0.0.1) was set aside on 17 October 2026, and the code starts afresh at 0.1.0, built on the architecture of section 8 from its first commit.

The functions of 1.0 arrive over seventeen minor releases, 0.1.0 to 0.17.0; then 1.0.0 freezes the names. The first eleven, 0.1.0 to 0.11.0, built 286 functions. Six more, 0.12.0 to 0.17.0, each of one subject, were placed before 1.0 by the owner between 28 November and 26 December 2026 (zeff_open_decisions.md, #252, #357 and #479, as #480 restated them), so that 1.0 carries the methods of a first course in statistics, of an introductory course in econometrics and of the usual courses in multivariate methods and structural equations. The bridges to R and Python, once the whole of 0.12.0 (#162), follow 1.0 at 1.1 (#479). The count of functions in 1.0 is the catalogue's when 0.17.0 closes; section 8.2 gives it as each release leaves it. Each release is named for what it is for. A function waits for everything it uses; functions written in Zeff wait for `fn` in 0.5.0 (frame `summary` runs in Rust until then). By 0.7.0, 249 of the 277 functions then planned had shipped and every release up to it lets someone run one more real analysis; the four releases after it, 0.8.0 to 0.11.0, are engine milestones, each with a hard engine piece of its own; from 0.12.0 each release is a subject, and its steps are listed in the register (#480) and in its checklist under `docs/releases/`.

**Why this scope.** The schedule is set by hard engine pieces, not by the number of functions. 1.0 has seven: the formula engine and model matrix with QR and robust and clustered SEs; fixed-effects demeaning; two-stage least squares with weak-instrument statistics; logistic and probit fitting; accurate special functions and distributions; the plot renderer; and the language server with the schema pass. Callaway–Sant'Anna DiD, PPML, the thread pool and bootstrap, SEM, mixed models, lasso and forests, WLSMV and ESEM, latent classes, streaming and lazy chains are each a project of their own, and come after 1.0, one per release. Causal graphs join 1.0 because their algorithms (cycle detection, d-separation, back-door adjustment sets) are small, exact and well documented, and checking a fitted model against a causal graph is something mainstream statistics packages do not do. Since the plan of 26 December 2026 (#480) the releases 0.12.0 to 0.17.0 bring some of these before 1.0, each in the form a textbook teaches: the thread pool and the bootstrap (0.13.0), Poisson with fixed effects and penalized regression (0.14.0), and structural equations for continuous items (0.17.0). Callaway–Sant'Anna DiD, mixed models, forests, WLSMV and ESEM, latent classes, streaming and lazy chains stay after 1.0.

| Release | Name | Functions | Engine and language work | Unlocks |
| --- | --- | --- | --- | --- |
| 0.1.0 | First engine | 10: `frame`, `import`, `n_rows`, `n_cols`, `variables`, `describe`, `mean`, `sd`, `summary`, `print` | A Cargo workspace laid out by package and tier, with `core` and the kernel crates separate and the CI rule of section 8.1, rule 1; lexer and parser for the grammar of section 3.4 of the Language Reference; the typed IR between parser and interpreter, with diagnostics as data; Arrow columns; projects with `zeff.toml`; CSV import; the function registry compiled from each package's help files, with the build check of section 9.1, so the ten functions ship with complete help pages; the command line's `zeff new`, `zeff run`, `zeff check` (names, arguments and types; the schema pass follows in 0.6.0), `zeff version` and `zeff help`; continuous integration on the four targets with the bit-identity check of the testing handbook from the first commit, and the compressed bundle size and cold-start time tracked on every build (zeff_risk_register.md, R2 and R4); reference tests against Python's exact `statistics` module, with the R scripts of the testing handbook from 0.2.0 | Descriptive statistics on a CSV |
| 0.2.0 | Data cleaning | 50: frame verbs `head` to `sort`; 27 maths functions and constants; `is_missing`, `coalesce`; reducers; `warn`, `error`; `dataset`, `datasets` and the `zeff:` data root | Expressions over columns; NA, NaN and Inf rules; list, record and mapping literals; the column-type interface with Arrow extension metadata, the opaque rule and the reserved type names (section 4.3 of the Language Reference); reducers with `by:` and `weights:`; `zeff repl` and `zeff eval` with the scratch project; `--project`, `--color`, `--ascii`, `--width`, `--quiet` and `--format json` (section 2.1) | Everyday data cleaning |
| 0.3.0 | Distributions | 26: special functions; `correlation`, `covariance`; 12 distributions with `pdf`, `cdf`, `quantile`, `draw`, plus `dist.truncated` and `dist.mixture`; `seed` | Incomplete beta and gamma, inverse CDFs, accurate tails; Philox counter-based random streams; the determinism contract in full, proved by the four-target CI that has run since 0.1.0; `zeff selftest` | Simulation and p-values |
| 0.4.0 | Regression | 29: `reg` without fixed effects; the result and estimator interfaces of `results` (17 functions, `derive` and `report` among them); `r_squared` and `influence`; `interact`; types and categories with contrasts; `label`, `recode` | The `zeff-kernels` crate (tall-skinny QR, Cholesky, fixed SIMD width); formula parser and the model-matrix rules of section 7.2 of the Language Reference, with collinearity reporting; the column metadata store and its keys (section 4.3 of the Language Reference); the estimator trait and the variance layer (classical, HC, clustered); Word and LaTeX tables | Cross-sectional regression |
| 0.5.0 | Language complete | 33: 14 collection functions (`equal` among them, open decision #5); `attempt`, `iterate`; 17 functions planned in Zeff, written in Zeff where the language of 0.5.0 expresses them (11) and in Rust otherwise (6, open decisions #68 to #71); `summary` stays in Rust until a table constructor exists (open decision #72) | `if`, `case`, `for`, `fn`, `use`, calling any function as a method; the `Failed` type | User-written functions |
| 0.6.0 | Panels | 37: joins, reshaping, `aggregate`, `panel`, `save`; panel column functions; `event`; dates and `format`; `table` (open decision #72) | Grouped computation; `fe:` demeaning in `reg`; date types; shared Arrow columns and selection vectors; the schema pass behind `zeff check`; data roots in `zeff.toml` | Panel research |
| 0.7.0 | Tests, plots and the language server | 66: `note` and `name_of` (open decision #70); `map`, `filter` and `reduce` (#79); `tabulate`; nine tests, `anova` with factorial tables, `posthoc` and `dist.tukey`; `p_adjust`; the plot grammar and its shorthands (35 functions, section 7.6 of the Language Reference); `design` on a fit (#71); 12 text functions | Language server (completion, signature help, hover, live diagnostics), tree-sitter grammar, `zeff fmt` and `zeff test`, ready for Zemp's prototype (Zemp 0.1; its alpha follows at 0.8.0); layered-grammar plot renderer with the Okabe–Ito and viridis scales, redraw to fit and journal sizes; exact Wilcoxon distribution; engine worker with progress, cancellation and memory budget; `zeff completions` | Exploratory analysis; Zemp's interface starts |
| 0.8.0 | Instrumental variables | 3: `ivreg`, `first_stage`, `ar_test` | Two-stage least squares with `instruments:`; Kleibergen–Paap, Cragg–Donald and effective F; the Anderson–Rubin test and confidence set, valid when instruments are weak; `zeff report-bug` with shrinking; `zeff explain` | IV studies |
| 0.9.0 | Binary outcomes | 5: `glm` (logistic and probit regression, zeff_open_decisions.md, #112), `margins`, `curve`, `confusion`, `timer` | The likelihood trait and shared optimiser; IRLS and Newton fitting; separation checks; robust and clustered SEs from the variance layer; marginal effects with delta-method standard errors for `reg` and `glm`; patch releases begin, with the launcher and engine split, `zeff engine`, `zeff doctor` and signed engine downloads (section 2.1); the known-issues list and `zeff audit`, which patch releases need from their first day | Binary outcomes |
| 0.10.0 | Causal graphs and validation | 16: `reliability`; `dag`, `adjustment_sets`, `implied_independencies`, `instruments`, `check`, `exclusion_check`, `g.plot`; `dist.weibull`, `dist.logistic`, `dist.hypergeometric`; `mcnemar_test`; `cite`; `residual_plot`, `influence_plot`, `calibration` (the last five by zeff_open_decisions.md, #135, #159 and #218) | `merge` gains `join: semi \| anti`; `dag { }` parser; cycle detection, d-separation and back-door adjustment sets; the engine's own layered layout for `g.plot()`, on one graph form under every diagram (#121, #190, #191); the package `publish`, with `report` moved into it (#141); the validation suite run in full for every function and published | Scale reliability; causal graphs; public validation results |
| 0.11.0 | Help and formats | 2: `version`, `help` | Help built from `///`; the reader interface (section 6.1 of the Language Reference) and, through it, Excel, OpenDocument, Parquet, Arrow, Stata, JSON, fixed-width and compressed files in `import`, and CSV, Parquet, Arrow, Stata and Excel in `save`, with opaque columns carried (section 4.3 of the Language Reference); versioned result and run-record schemas; the content-addressed result cache and the import cache, both Arrow IPC, deterministic Parquet writing and the Zeff Parquet profile (section 8.7); `zeff runs`, `zeff export replication` and `zeff verify` | Replication packages |
| 0.12.0 | Data and lists | The readers of SPSS and SAS files in `import`, SPSS in `save`, and `unnest` (zeff_open_decisions.md, #357 and #370); `values`, `cross`, `subsets`, `expand` and `rescale`; the functions for files and folders; and the options that #233 to #241, #351 and #352 give the data, list, text and date functions. A function not yet in the catalogue enters it at the step that builds it | The browser's engine built for size, with its help-like text fetched apart (#481); columns and lists printed across the line (#253); full results under every model and test (#452); reducers of an expression and tables as frames; variables chosen by pattern or type; joins on the nearest date and within a range; many files read by one `import`; several scripts run in a set order; the rules for files and folders changed from a script (#393); the Descriptive table (#352) | The everyday data work of a study; the engine for Zemp Lite 0.6 |
| 0.13.0 | Foundations, tests and resampling | `study`, `interpret`, `health_check`, `what_next` and `lineage`; `bootstrap` and `permutation_test`; `matrix`, `vector` and `transpose`; the `power.` functions and `mde`; further distributions; `sample_flow` and `ecdf`; the tests and intervals of a first course (#416, #418, #478) | The model packages in files of their own for the browser (#481); `zeff app` and the offline bundle (#366); the thread pool with reproducible streams and `--threads`; the bootstrap in the variance layer, `se: bootstrap` on every model and the wild cluster bootstrap; the eigenvalue routine; the non-central t, F and chi-squared; results that carry draws; `y ~ .` | A first course in statistics; what every later model stands on |
| 0.14.0 | Regression in full | `spline`, `quantile_reg`, `tobit`, `selection`, `ordinal`, `multinomial`, `penalized`, `gam`, `collinearity`, `het_test`, `spec_test`, `normality_test`, `simple_slopes`, `johnson_neyman`, `contrasts`, `prediction_plot` and `binscatter`; the Poisson, gamma, negative binomial and quasi-binomial families of `glm`; `predict` with standard errors and intervals | HC0, two-way clustered and Newey–West errors; feasible GLS; Poisson with fixed effects; the whole path of a penalty, chosen by cross-validation; smooth terms with their smoothing chosen from the data; Firth's method and profile-likelihood intervals | Every model of one outcome, with its errors, checks, effects and plots |
| 0.15.0 | Designs, panels and time | `experiment`, `did` for two periods, `weighting`, `doubly_robust`, `matching`, `balance`, `randomize`, `pre_trends`, `event_plot` and `overlap`; `panel_reg`, `hausman` and `system`; `arima`, `ets`, `forecast`, `vector_ar`, `garch`, `unit_root` and `cointegration`; `moving_average`, `rolling`, `growth_rate`, `index_number`, `acf_plot` and `serial_test` | Signed setup files for Zemp Desktop (#23, #38); the state-space machinery behind `arima` and `ets`; a panel or a series timed by date and hour (#467); estimates from random, stratified and cluster samples | Experiments, panels, difference-in-differences and time series |
| 0.16.0 | Measurement and multivariate methods | `pca`, `efa`, `kmo`, `factor_count`, `item_stats`, `icc`, `kappa` and `cov_test`; `cluster`, `discriminant`, `canonical`, `correspondence` and `mds`; `manova`, `repeated_anova`, `hotelling_test` and `friedman_test`; `mcar_test`, `missing_pattern`, `outliers` and `scatter_matrix`; `scree_plot`, `loadings_plot` and `biplot`; McDonald's omega in `reliability` | The rotations of factors; means and covariances by the EM method; the sums of squares and products of several outcomes; the reader test (#230) | Scales, factors and the multivariate methods |
| 0.17.0 | Structural equations, and the last look | `cfa`, `sem`, `effects`, `loadings`, `mod_indices`, `invariance`, `latent_growth`, `factor_scores`, `mediate`, `moderated_mediation`, `composite_reliability`, `ave`, `fornell_larcker`, `htmt` and `path_plot` | The `model { }` block with its checks; maximum likelihood with robust errors, and full-information likelihood for missing values; whether a model can be estimated, said before it is run (#121); the page translating R, Stata and `lavaan` to Zeff (#161); the example studies published (#433); the last change of a name (#31, #151, #434) | Structural equation models; the names ready to freeze |
| 1.0.0 | Names frozen | None | Names frozen; edition 2027 declared; public benchmark suite; documentation; the installer script, signed archives, Homebrew, winget, the container image, `zeff self update` and reproducible official builds (section 2.1). Scoop is dropped, the GitHub Action follows 1.0, and the extension interfaces and the package manifest are published with the packages of 2.0 (zeff_open_decisions.md, #370) | Public release of the language, installable from a package manager |

The rows of 0.12.0 to 0.17.0 are those of zeff_open_decisions.md, #480, which lists every step of 0.13.0 to 0.17.0; the names in them are as that entry writes them, and a name the catalogue does not yet hold is confirmed by the owner at the opening of its release. Each row is written out in full when its release is planned.

The ten functions once proposed for 1.0 were decided on 16 October 2026 (section 15): `iterate`, `event`, `posthoc` with factorial `anova` and `iv.check` (renamed `exclusion_check` on 17 October 2026) are in, and the five power functions and `survey()` form the Design release, 1.9.

**Zeff and Zemp.** Zeff 1.0.0 is the engine, the command line, the language server and the public validation suite. It does not wait for the desktop app, installers or code signing, which belong to Zemp's own release line (Zemp Specification, section 15); Zemp Lite 1.0, which needs no dialogs, ships with Zeff 1.0.0, and Zemp Studio 1.0 follows once its dialogs cover every 1.0 method. Each Zemp release records the engine versions it supports, and a Zemp fix never requires an engine release.

**After 1.0.** The plan is the owner's of 11 November 2026 (zeff_open_decisions.md, #113): twenty-nine minor releases, the basic methods first (1.1 to 1.5), then the advanced (1.6 to 1.17), then the research-grade ones (1.18 to 1.29), and within each level econometrics, then psychometrics, then machine learning, then the rest. The levels follow the curriculum map of the reference the plan was drawn from: basic is the bachelor's level, advanced the master's, research grade the doctoral level and above. Outputs are matched against R or Mplus only, so a method whose only reference implementation is in Stata waits in 1.29 until a Stata reference can be had. The first release is engine work alone, so that every method release after it is smaller and the 1.0 methods get faster at once. Each release's contents are confirmed when it is planned. The functions named are those of the catalogue (zeff_functions.csv), whose release column carries the same numbers; the plan's other methods join the catalogue as their releases are planned, each named by the rule of one function per kind of model with its variants as option words (#97). No third-party package ships before 2.0.0 (#123), which the plan does not place.

**What has since left for a release before 1.0.** The table below is the plan of 11 November 2026 with one change: a function that the owner has placed before 1.0 (zeff_open_decisions.md, #357, #479 and #480) has left the list of its row, and stands in the table above and in the catalogue under its new release. A row's description still names the whole family, of which the form a textbook teaches now comes before 1.0 and the rest stays (#480, "How far each new family comes"). The owner has also regrouped these twenty-nine releases into fifteen, 1.1 to 1.15, with 2.0 after them (#357, as #371, #479 and #480 amended it); the table and the catalogue keep the numbers of 11 November 2026 for what stays after 1.0 until the release 1.1 is planned, when both are redrawn.

| Release | Level | Domain | Contents | Functions in the catalogue | Engine work |
| --- | --- | --- | --- | --- | --- |
| 1.1 | Basic | Engine | The bridges to R and Python: an R package on CRAN and a Python wheel on PyPI, each running a script or a project and returning frames and results (zeff_open_decisions.md, #152, #162, #360, #370 and #479), with the page of the article's examples, each opening in Zemp Lite (#368); R's own files in `import` (section 6.1 of the Language Reference; #371); `render` and `zeff render` (#141, #371); data larger than memory; the command `zeff graph`, which draws a script's steps as a graph with the stale ones marked (#121). The readers of SPSS and SAS files and `unnest` came at 0.12.0, and the bootstrap with its thread pool at 0.13.0; data from APIs follow at 2.1 (#371) | `external`, `stream` | Lazy chains with projection and filter pushdown; the remaining language-server features (quick fixes, navigation, rename, inlay hints) |
| 1.2 | Basic | Econometrics | Diagnostic tests and plots, model selection, Box–Cox, LOESS, time-series basics (moving averages, exponential smoothing, AR, forecasts); the plot layers of section 7.6 of the Language Reference | `duration`, `to_timezone`, `effect_size`, `kernel_reg`, `smooth`, `violin`, `aggregate`, `arrange`, `computed`, `paths`, `segments`, `rects`, `polygons`, `raster`, `brackets`, `highlight`, `callout`, `inset`, `margins`, `vif_plot`, `first_stage_plot`, `ar_plot`, `diagram`, and further options of `plot`, `errorbars`, `text`, `points`, `area`, `histogram`, `aggregate`, `boxplot`, `scale_x`, `scale`, `facet`, `legend`, `annotate`, `labels`, `theme`, `arrange`, `coef_plot`, `export`, `where`, `drop_missing`, `distinct`, `merge` | — |
| 1.3 | Basic | Psychometrics | PCA, basic EFA, KMO and Bartlett, scale scores, item statistics | — | — |
| 1.4 | Basic | Machine learning | Train/test split, k-fold cross-validation, the regression tree, error metrics | `holdout`, `folds`, `tree`, `score`, `training`, `testing`, `confusion_plot`, `gain_plot` | The leakage checker on column lineage (section 7.5 of the Language Reference) |
| 1.5 | Basic | Other | Clustering, linear discriminant analysis, correspondence analysis, contingency plots, association rules, linear programming | `ci_median`, `lp`, `mip`, `cochran_q_test`, `sign_test`, `gini`, `theil`, `atkinson`, `herfindahl`, `lorenz`, `bins2d`, `mosaic`, `violin`, `hexbin`, `dotchart`, `dumbbell`, `likert`, `silhouette_plot`, `heatmap`, and further options of `heatmap` | — |
| 1.6 | Advanced | Econometrics | Linear models and inference: GLS, constraints, splines, moderation, ridge and lasso, PCR and PLS, bootstrap intervals | `jackknife`, `subgroups`, `slope_plot`, `comparison_plot`, `partial_plot`, `component_plot`, `penalty_plot`, and further options of `smooth` | — |
| 1.7 | Advanced | Econometrics | GLM families, counts, ordinal, multinomial, choice, Tobit, Heckman, fractional and beta models | `beta_reg`, `zero_inflated`, `hurdle`, `discrete_choice`, `rootogram_plot` | — |
| 1.8 | Advanced | Econometrics | Endogeneity, systems and panels: IV diagnostics, control functions, SUR, 3SLS, FE/RE/FD, Hausman, GEE; `stream` | `stream` | Streaming estimation by QR |
| 1.9 | Advanced | Econometrics | Causal designs: experiments, matching, weighting, 2×2 DiD, sharp and fuzzy RD, synthetic control | `rdd`, `rd_bandwidth`, `density_test`, `synth`, `treatment_plot`, `bandwidth_plot`, `synth_plot`, `overlap_plot`, and further options of `plot` | — |
| 1.10 | Advanced | Econometrics | Time series, forecasting and survival | `surv`, `survival_plot`, `zph_plot`, `seasonal_plot`, `lag_plot`, `irf_plot` | Censored-outcome likelihoods |
| 1.11 | Advanced | Econometrics | Multilevel, quantile, robust and nonparametric models; cross-sectional frontier and DEA | `mixed`, `growth`, `bland_altman`, `ranef_plot`, `trajectory_plot`, `agreement_plot` | REML and ML for linear mixed models; Satterthwaite and Kenward–Roger degrees of freedom |
| 1.12 | Advanced | Psychometrics | Full EFA, CFA, SEM, reliability and validity (omega in `reliability`), basic invariance, mediation and conditional process | `polychoric` | Polychoric correlations |
| 1.13 | Advanced | Psychometrics | PLS-SEM, LCA, LPA | `lca`, `pick`, `profiles`, `lpa`, `profile_plot` | EM with many random starts and class-label alignment |
| 1.14 | Advanced | Machine learning | The tuning workflow, forests, boosting, SVM, kernel ridge, neural networks, stacking, conformal prediction, interpretation | `random_forest`, `boosting`, `svm`, `knn`, `naive_bayes`, `neural_net`, `tune`, `calibration`, `shap`, `feature_effects`, `recipe`, `impute`, `standardize`, `center`, `one_hot`, `bin`, `pca`, `winsorize`, `add`, `prepare`, `apply`, `spec.penalized`, `spec.random_forest`, `spec.boosting`, `spec.glm`, `spec.reg`, `learn`, `grid`, `best`, `calibration_plot`, `importance_plot`, `shap_plot` | Recipes re-estimated inside every fold; forests on the thread pool |
| 1.15 | Advanced | Other | User estimators and optimisation (`mle`, `gmm`, `minimize`, automatic differentiation, matrices), text, networks, spatial description; user-defined types (section 15) | `minimize`, `root`, `gradient`, `hessian`, `mle`, `gmm`, `nlp`, `topic_model`, `communities`, `newsvendor`, `pricing`, `outer`, `apply`, `geometry`, and further options of `scale`, `coord`, `annotate`, `plot` | Forward-mode automatic differentiation on the typed IR, compiled into kernels (section 8.3) |
| 1.16 | Advanced | Other | Multivariate methods: MANOVA, Hotelling, covariance tests, CCA, QDA, MDS, MCA, conjoint, log-linear models, anomaly detection | `qq`, `ridges`, `beeswarm`, `halfeye`, `raincloud`, `density2d`, `ellipse`, `curve`, and further options of `density` | Sphericity corrections |
| 1.17 | Advanced | Other | Bayesian estimation of the built-in models and of `mle` objectives, with priors and posterior summaries; missing data, surveys, meta-analysis, design | `survey`, `total`, `ratio`, `replicate_weights`, `design_effect`, `poststratify`, `rake`, `calibrate`, `impute`, `effect_convert`, `meta`, `meta_reg`, `forest_plot`, `funnel_plot`, `egger_test`, `trim_fill`, `pet_peese`, `p_curve`, `replication_test`, `factorial_design`, `fractional_design`, `response_surface`, `tost`, `contour`, `missing_plot`, `effects_plot`, `screening_plot`, `surface_plot`, `influence_plot`, `drapery_plot`, `trace_plot`, `posterior_plot`, `ppc_plot`, `consort_plot`, `prisma_plot` | Hamiltonian Monte Carlo (NUTS) on the automatic differentiation of 1.15; non-central t and F; design generators; design-based variance exposed through `survey` |
| 1.18 | Research | Econometrics | Inference and identification: few-cluster and multiway inference, weak IV, IV-free methods, post-double-selection | `wild_bootstrap`, `ivreg` with `method: liml`, `double_lasso`, `selected` | Lasso with plug-in penalties |
| 1.19 | Research | Econometrics | Design-based inference: staggered DiD, synthetic DiD, RD variants, bunching, MTE, sensitivity | `ri_test`, `bounds`, `combine`, `did` with `method: sa \| dcdh \| imputation`, `honest_did`, `shift_share`, `e_value`, `sensitivity`, `rosenbaum`, `mediation_sensitivity`, `spec_curve`, `group_time_plot` | Callaway–Sant'Anna with doubly robust estimation and multiplier bootstrap, on the thread pool and bootstrap of 0.13.0 |
| 1.20 | Research | Econometrics | Causal machine learning and policy learning | `dml`, `causal_forest`, `ate`, `importance`, `meta_learner`, `blp`, `gates`, `qte`, `policy_tree`, `ewm`, `q_learning`, `a_learning`, `cate_plot` | Honest forests on the thread pool |
| 1.21 | Research | Econometrics | Advanced panel econometrics | `dynamic_panel` | — |
| 1.22 | Research | Econometrics | Structural econometrics and efficiency | `stochastic_program`, `robust_program`, `smm`, `indirect_inference`, `demand`, `nfxp`, `ccp`, `entry_model`, `simulate`, `welfare`, `robust_decision` | — |
| 1.23 | Research | Econometrics | Advanced time series; distributional and nonparametric econometrics | `state_space`, `dynamic_factor` | — |
| 1.24 | Research | Econometrics | Spatial and network models, advanced survival, measurement and synthesis | `meta_3level`, `network_meta` | — |
| 1.25 | Research | Psychometrics | The SEM frontier: ordinal CFA (WLSMV for ordered items), bifactor, ESEM (`efa()` blocks in `cfa` and `sem`), Bayesian and penalized SEM, alignment, latent interactions, RI-CLPM, multilevel SEM, MASEM | `alignment`, `front_door`, `interventional` | Robust weighted least squares; geomin and target rotation |
| 1.26 | Research | Psychometrics | Latent transitions, mixtures, IRT and DIF, intensive longitudinal models, network psychometrics | `lta`, `growth_mixture`, `irt`, `dif`, `g_study`, `scalability`, `item_plot`, `information_plot`, `wright_map` | — |
| 1.27 | Research | Machine learning | Nonconvex and grouped penalties, tree and kernel variants, explainable boosting, fairness, bandits | `bandit` | — |
| 1.28 | Research | Other | Bayesian and multivariate frontier: model averaging, BART, Gaussian processes, robust and high-dimensional multivariate methods, copulas, graphical models | `embed`, `dotplot`, `pointdensity`, `hull`, `magnify`, `parallel_coordinates`, `slopegraph`, `lollipop`, `bump`, `waffle`, `treemap`, `alluvial`, `upset`, `calendar`, `animate`, `surface`, and further options of `text`, `annotate`, `scale_y`, `scale`, `coord`, `facet`, `export` | — |
| 1.29 | Research | Stata only | The methods whose only reference implementation is in Stata, held until a Stata reference is available | — | — |

The releases planned before 11 November 2026 moved as follows: 1.1 stays; 1.2 went to 1.19 (its plot layers to 1.2, PPML to 1.7); 1.3 to 1.12; 1.4 to 1.8 and 1.11; 1.5 to 1.4, 1.14, 1.18 and 1.20; 1.6 to 1.12 and 1.25; 1.7 to 1.13 (`stream` to 1.8); 1.8 to 1.15; 1.9 to 1.17; 1.10 to 1.17; 1.11 to 1.15, less its third-party packages (2.0.0). User estimators come before Bayesian estimation because Hamiltonian Monte Carlo needs the gradients of automatic differentiation. Not planned: deep learning on images and text, large language models, model-free reinforcement learning, AutoML, process mining and discrete-event simulation. At the cadence below, a minor release about every three months, releases 1.2 to 1.29 take about seven years. The order within a tier (section 8.1, rule 3) still says which packages must exist first.

**Cadence and support.**

| Rule | Policy |
| --- | --- |
| Cadence before 1.0 | One minor release every six to eight weeks, which puts 1.0.0 about fifteen to twenty months after 0.1.0 |
| Cadence after 1.0 | A minor release about every three months; a patch within two weeks of any confirmed wrong-result bug (section 11.1 of the Language Reference) |
| Patches | From 0.9.0; change no name, default or result except the one fixed; a project moves to a patch only through "Update engine" |
| Breaking changes | Allowed in a minor release before 1.0 and only in a major release after it (section 14, Version numbers); a feature planned after 1.0 that would break a 1.x script waits for a major release or ships behind a new edition |
| Support | Patches are issued for the current and the previous minor release; every released engine stays downloadable indefinitely, because a replication package needs the engine it pins |
| Editions | Edition 2027 ships with 1.0.0; no new edition before 1.15 |
| Proposed functions | None remain: the ten of 1.0 were decided on 16 October 2026 (section 15) |
| Specification | This document carries a date; from 1.0.0 it also carries the engine version it describes and changes only with a minor release; the normative document for an engine version is the one dated at or before its release. It is published in two volumes, a Language Reference (sections 1.5, 3 to 7, 10, 11 and the glossary) and an Engine and Project Specification (the rest), with the section numbers shared; there is no generated source, so each volume is edited directly and the text both carry is kept identical by hand |

**Risks to this plan.** The risks to the schedule and the design (scope, bit-identity across targets, matching references on edge cases, the browser build, language tooling, dependency churn, adoption and momentum) are kept in the risk register (zeff_risk_register.md), with an early warning, a mitigation and a fallback for each; it is reviewed at every minor release, first at 0.1.0.

### 14.1 Future plan

The releases above end at 1.29. This section records what the later work needs of the engine, so that nothing built earlier closes a door, and it was written when the dated releases ended at 1.11: since the plan of 11 November 2026 (zeff_open_decisions.md, #113) most of the methods below have a release in the table above, and where the two differ the table above holds. Nothing here is normative (section 1, status); each item's design is written into this document before work starts.

**Methods, by research goal.** Each with the engine work it needs:

| Goal | Methods | Engine work or prerequisite |
| --- | --- | --- |
| Causal | Over-identification and endogeneity tests beyond Hansen's J; control-function, copula and Lewbel instruments; Conley spatial standard errors; financial event studies (market model, cumulative abnormal returns) | The variance layer's spatial kernel |
| Associational | Seemingly unrelated regression and 3SLS; multivariate outcomes and MANOVA (section 15); robust regression (M- and MM-estimators); Oaxaca–Blinder decomposition | Multivariate outcomes in the formula grammar |
| Design | Blocking and questionnaire pre-tests (factorial and fractional designs, response surfaces, repeated-measures ANOVA and equivalence tests are rows of 1.16 and 1.17) | The design methods of 1.17 |
| Descriptive and series | Survival analysis (Kaplan–Meier, Cox, parametric and competing risks); unit-root, cointegration and structural-break tests | Censored-outcome likelihoods |
| Operations and productivity | Stochastic frontier analysis; data envelopment analysis; production-function estimation (Olley–Pakes, Levinsohn–Petrin, Ackerberg–Caves–Frazer) | `optim` with automatic differentiation (1.15); linear programming (1.5) |
| Measurement | Common-method-variance checks (marker variable, unmeasured latent method factor), bifactor, higher-order and multitrait–multimethod models, longitudinal invariance, random-intercept cross-lagged and latent change-score models, all written in model blocks with the constraints of zeff_open_decisions.md, #56; multilevel latent models (multilevel CFA, two-level SEM, multilevel mediation, the latent covariate model); latent interactions (LMS, QML) and latent moderated mediation; item response models beyond `irt` (partial credit, nominal, multidimensional, bifactor, explanatory); mixtures over time (latent transition, growth mixture, factor mixture, hidden Markov); composite models (PLS-SEM, PLSc, GSCA, confirmatory composite analysis); fuzzy-set QCA (#57 and #58) | The model-block parser and its constraints (1.12); mixed models (1.11); EM (1.13); numerical integration in the likelihood |
| Bayesian | Priors in `model { }` blocks; hierarchical models; posterior predictive checks; models of the user's own in the manner of Stan and BUGS, with convergence diagnostics, LOO and WAIC (#59); Bayesian CFA with small-variance priors, approximate invariance and dynamic SEM; Gaussian processes | NUTS (1.17) on reverse-mode differentiation (#60); results that carry their draws (#61) |
| Prediction and decisions | Stacking and conformal prediction (#62); feed-forward networks and deep ensembles fitted under the determinism contract; larger networks and inference from pretrained weights through packages; Markov decision processes and off-policy evaluation beside the bandits and Q-learning of `decide` (#63) | `folds` (1.4), `learn` and `tune` (1.14); reverse-mode differentiation (#60); component packages (2.0.0, #123) on the routes of #55 |

**Data.** Built on the opaque column types, metadata keys, reader interface and source rules fixed in sections 4.3, 6.1 and 8.6: a `spatial` package (tier 1) with `Geometry` columns from GeoParquet, GeoJSON, shapefile and GeoPackage, spatial joins, distances, buffers and reprojection on pure-Rust geometry crates, weights matrices, Moran's I and spatial lag and error models, Conley errors as a dependence structure in the variance layer, and maps through `coord(map, crs:)`; readers for survey platforms (Qualtrics, SurveyCTO, ODK and KoBoToolbox) that keep question text and labels; database and survey-platform sources with `secret()` credentials; a text-analysis package over corpora read from text, Word and PDF files (tokenisation, dictionaries, topic models); XML and SDMX readers; gridded data reduced to frames; a `Network` type with centrality and network regressions; a `Period` column type for quarterly, monthly, weekly and fiscal-year panels and series; survival analysis with `surv(time, event)` on the left of `~`; multiple imputation as `List<Frame>` with pooling by Rubin's rules; a salted hashing function for pseudonymising identifiers; and media through `FileRef` columns and `external()`, never inside the engine.

**Language.** Closures, written `|x| expr` (section 4.3 of the Language Reference); `Matrix` and `Vector` with the user estimators of 1.15; variadic parameters, if the open decision of section 15 on them is taken; user-defined types belong to 1.15 (section 15); grapheme-aware text functions, locale-aware collation and time zones (section 3.8 of the Language Reference); a second edition only when these need syntax that edition 2027 cannot carry.

**Engine.** 64-bit WebAssembly, which lifts the browser's 4 GB ceiling without changing the memory budget's meaning (section 8.3, point 7); out-of-core execution for more estimators than the streaming QR of 1.8; optional GPU kernels for forests and large matrix products, admitted only if they meet the determinism contract on every supported target, otherwise kept outside the result path. Large neural networks and pretrained models follow the same rule, decided on 28 October 2026 (zeff_open_decisions.md, #55): they reach a result only through a package that meets the contract, a frozen file of weights whose hash the run records, or `external`, whose results the run record already marks as outside the guarantees.

**Ecosystem.** No package of either kind before 2.0.0 (zeff_open_decisions.md, #123); from then, the registry's validated badge grown into a public conformance record per package; wrapper packages for public data APIs built on `fetch`; datasets added to `datasets` as their licences are verified.

**Reporting and assistance.** Report documents of text and Zeff chunks that re-run from the project and export to Word, PDF and HTML (Zemp Specification, section 8) and AI assistance that writes Zeff and never results (Zemp Specification, section 12) are scheduled by the open decisions the release plan of the Zemp Specification names (section 15: #73 and #124 for the report document; #27, #28 and #39 for AI assistance); after them, a methods paragraph drafted from the run record.

**Governance.** A public change process for this document once outside contributors arrive (a proposal, a review period, a decision recorded in section 15); and the support policy above kept for every engine ever released.

---

---

## 15. Open decisions

Everything above is the current design; these items still need a decision.

**Language**

- [ ] User-defined types after 1.0: a `type` declaration (a named record plus the result interface it implements, such as `summary` and `estimates`), so a package author's `NewsvendorFit` works with `report()` and `.plot()`; extensibility without classes or inheritance, as Rust's structs and traits
- [ ] Multivariate outcomes (`[y1, y2] ~ x`) with seemingly unrelated regression and MANOVA, after 1.0
- [ ] Fixing a parameter in a model block: `x1 @ 1`, as Mplus writes it, so `*` keeps its one meaning
- [ ] Variadic parameters (`...`) in `fn`, so functions such as `coalesce` could be written in Zeff
- [ ] A structural equality function for lists, records and frames (`==` on them is an error, section 3.7 of the Language Reference)
- [ ] Locale-aware text collation and time zones after 1.0 (section 3.8 of the Language Reference fixes code-point order and zone-free DateTimes for 1.0)
- [ ] Grapheme-aware text functions (`len` and `slice` count code points in 1.0, so a combining accent counts separately)
- [x] Third-party packages (11 November 2026): none of either kind, Zeff-source or component, before 2.0.0, and with them the registry and the package commands; the release that ships them is set when 2.0.0 is planned, and a project's own functions in `functions/` are unaffected (zeff_open_decisions.md, #123)
- [ ] Where the package registry's static index and archives are hosted (a public repository host costs nothing and is the default), when 2.0.0 is planned
- [ ] Synthetic copies of a user's own data for sharing (a `synthesize` function), after 1.0
- [ ] A file holding several frames and fitted results together, for the heavy models of 1.14: a zip of Arrow files and JSON result descriptions in the versioned form of section 8.3, point 5, never a binary format of Zeff's own; in 1.0 `save` writes one frame and the result cache reproduces every fit (section 8.7); decide by 1.14 (zeff_open_decisions.md, #32)


**Build and release**

- [ ] Libraries not yet named, to confirm when the 0.1.0 workspace is set up: `arrow-rs` and `parquet` (the Apache Arrow Rust crates) for columns and files, needed from 0.1.0; `wasm-bindgen` with `wasm-pack` for the WebAssembly build; `tower-lsp` for the language server (0.7.0); each pinned exactly and upgraded one at a time (zeff_risk_register.md, R6)
- [ ] Panels and fixed effects (0.6.0) before tests and plots (0.7.0)
- [x] Swap 1.2 (difference-in-differences) and 1.3 (latent variables) if the first users are mostly in organisational behaviour: overtaken on 11 November 2026 by the plan of releases after 1.0 (zeff_open_decisions.md, #113), which orders every release by level and domain
- [ ] Bayesian estimation (1.17): which models come first, and whether priors are written in `model { }` blocks or as arguments
- [ ] Code signing for the Zemp desktop app: pay for Apple and Windows signing, or ship unsigned builds with published checksums until a free open-source signing service accepts the project. Installation is from the command line only for now (17 October 2026): the command line and the apps installed by `zeff app install` or a package manager need neither for that route, and setup files, which do, are deferred until this is decided (section 2.1; Zemp Specification, section 17; zeff_open_decisions.md, #23 and #38)
- [ ] A specification freeze while 0.1.0 to 0.3.0 are built, as the risk register's R12 recommends: the normative text changes only for bugs found while coding, and further design work is recorded as an open decision with a deadline release (zeff_open_decisions.md, #40); decide at 0.1.0
- [ ] Names: the domain for the installer, documentation and registry hosts (`zeff-lang.dev`, decided 6 November 2026; `zeff.dev` was found registered by others) and the GitHub organisation, needed before 0.9.0, when the launcher ships with the URL of its signed key list, and so well before the installer URL of 1.0.0 (zeff_open_decisions.md, #31)

**Decided on 15 and 16 October 2026**

- [x] 1.0 limited to the language, toolkit, `reg` with `fe:`, `ivreg`, `logistic`, `probit`, `reliability` and causal graphs (224 functions at the time, 256 once the plot grammar, the `datasets` package and the adopted proposals were counted; seven hard engine pieces); DiD and PPML in 1.2, CFA and SEM in 1.3, mixed models in 1.4, double lasso and forests in 1.5, WLSMV and ESEM in 1.6, latent classes and streaming in 1.7 (release numbers as revised later the same day; section 14)
- [x] Fixed effects, random effects and instruments as named arguments, `fe:`, `re:` and `instruments:`, replacing fixest- and lme4-style `|` parts; `|` never appears in a formula
- [x] Failed draws handled by `on_fail:` and `max_fail:` in resampling and by `attempt` in user loops; still no `try`/`catch`
- [x] `zeff check` works from cached file schemas; data-dependent steps are checked at run time
- [x] Apache Arrow columns shared between frames, with selection vectors and lazy chains
- [x] Read-only data roots in `zeff.toml`, with file hashes recorded on every run
- [x] Validation by accuracy class instead of one tolerance for every method
- [x] Names: case-sensitive with no case-insensitive matching, ASCII identifiers, backticks for file names that are not valid names, `names: keep | snake` at import, `core` names not rebindable while other built-in names may be shadowed with a warning, and the naming conventions of section 3.6 of the Language Reference
- [x] Engine architecture (section 8.3): one typed IR for checker, editor and runtime; estimator trait with a separate variance layer; bit-identical floating point on every platform with Zeff's own kernel crate; content-addressed incremental runs; versioned output formats and editions; sandboxed WebAssembly components for extensions; worker with cancellation and a memory budget
- [x] Memory budget: browser default the smaller of 3.5 GB and half the device's memory, adjustable per project with `memory =` in `zeff.toml`; desktop uses available memory
- [x] Adversarial audit (zeff_audit_2026-10-16.md), 16 October 2026: sampling weights default to robust errors and refuse classical ones; a kernel crate of Zeff's own replaces `faer` on result-bearing paths, with a second x86-64 CI machine; loop variables and parameters win over columns and a clash is an error; canonical row orders for every verb; a statement may not begin with an operator; `:`, `as`, `~`, `=~` and `~~` are expression operators so the grammar is context-free; `fit.check` uses the generalized adjustment criterion and graphs gain `selected` nodes; Zemp separates analysis state from view state; ambiguous dates are never guessed; `merge` refuses shared non-key columns without `suffixes:`; filtered frames release parent buffers; tall-skinny QR and 64-bit text offsets; the cache key includes called functions; IV identification rules and Hansen's J; `test` takes Bool expressions in coefficient space; column equilibration before pivoted QR; and the medium items M1 to M19
- [x] Testing handbook (zeff_testing.md): reference, truth-recovery, property, edge-case, snapshot, cross-platform, fuzz, mutation and benchmark tests; routines per change, night, week and release; bug severities S1 to S5; a definition of done for each function
- [x] Error handling and bug reports (section 11.1 of the Language Reference): explained codes, statistical warnings (W1xxx), offending rows shown, deliberate exceptions and `--deny-warnings`, internal errors (Z9xxx) with self-checks after every fit, property tests and fuzzing, `zeff report-bug` with automatic shrinking, `zeff audit` against a known-issues list, patch releases
- [x] `core` independence made checkable: a CI rule that `core` depends only on kernel crates; a display interface declared in `core` for `print`; `help` reading the engine's function registry; `to(Date)` using kernel date parsing
- [x] Performance design (section 8.3, point 10): import cache, reuse of fixed-effect work, model matrices and factorisations, fused column expressions, integer-coded categories, panel indexes, warm starts, sparse structures, pushdown in lazy chains, deterministic parallelism, benchmarks in CI
- [x] Core semantics written down (section 3.7 of the Language Reference): kinds of word, type rules, the full missing-value truth table, evaluation order and block scope, positional variable ranges, rules for `Failed` values, stability within an edition; term names for model matrices; `zeff check` reports every error; weights with `NA`, negative and zero values; supported platforms, practical browser limits and a conformance protocol; a status rule saying what is normative
- [x] After an external review (16 October 2026): record fields read as `r.name`; functions see only their parameters and other functions; a name in call position is always a function; filtered frames gather kept rows when a column is next read; fixed effects removed by accelerated alternating projections before pivoted QR, with absorbed regressors reported; `to_wide` columns cached from the last run for checking; a project lock file with shared read access to data roots; a 1.0 speed target against fixest
- [x] Audit of all documents (16 October 2026): `minimize`, `root` and `gradient` moved to 1.8 with automatic differentiation; `n_distinct` given its own entry; `reliability` gives alpha in 1.0 and omega from 1.3; `bartlett_test` renamed `sphericity_test`; streaming by QR, not normal equations; pure-Rust elementary functions and fixed SIMD width in the determinism contract; formula addition (`f + terms`) defined; mapping keys in `re:` may be terms; error locations corrected
- [x] Readability: `=` for definitions and `:` for options; `[a, b]` and `[x1..x9]` as variable lists inside frame methods, `vars()` only outside them; results read by term name (`m.coef(educ)`), never by position
- [x] Causal graphs in 1.0: `dag { }` blocks with `adjustment_sets`, `implied_independencies` and `fit.check` for bad controls
- [x] Model-matrix rules written down (section 7.2 of the Language Reference), including collinearity notes and a warning for `(a + b)^2`; `interact()` for all interactions of an order
- [x] Contrast coding in `category()`; `fit.derive()` for nonlinear combinations by the delta method; `dist.truncated` and `dist.mixture`
- [x] Philox counter-based random numbers; interoperability through Arrow and Parquet files, plus a desktop-only, opt-in `external` step from 1.1; forward-mode automatic differentiation for user objectives in 1.8
- [x] Any `List<T>` may hold `Failed` values; CSV type guesses that fail later stop the run with the row named (Z0606); ordered items before WLSMV are an error that suggests MLR
- [x] Structure review (zeff_structure_review.md, 16 October 2026), package bundle: 29 packages; `results` (tier 1) holds the result and estimator interfaces, replacing `report` and taking the generic result methods out of `regress`; `dist` split from `stats`; `identify` first in tier 3 for the causal-graph functions; `cluster` renamed `groups` and `panel` renamed `multilevel`; the order within a tier is also the build order; empty packages and goals hidden from menus until they ship; the kernel's modules listed and frozen behind a specification change; third-party packages qualified unless `use`d, with a manifest, `zeff.lock`, `zeff add` and `zeff update`, and a validated badge
- [x] Structure review, release plan: version numbers major.minor.patch from now, 0.0.1 to 0.6 relabelled 0.1.0 to 0.11.0 (superseded 17 October 2026: see the fresh start of the code below) and 1.0.0 the name freeze; releases named for what they are for; Zeff 1.0.0 decoupled from Zemp and the desktop, which have their own release line; 1.1 is engine work alone, DiD and PPML move to 1.2 and each later method release one number on, with Design in 1.9 and Bayesian estimation in 1.10; proposed functions adopted or dropped by 0.7.0; cadence and support policy in section 14
- [x] Language-specification gap review (zeff_language_spec_gaps.md, 16 October 2026): a conformance clause; literal rules and escapes; continuation tokens; associativity; a token table and notation key; eight words reserved for later use; `Nothing`; structural records, typed mappings and function types; category and date comparisons with text; indexing and conversion rules; argument and default evaluation order; modules as files; no recursion and `fn` at top level only; section 3.8 of the Language Reference on text, time, files, Arrow types, limits, positions, printing and exit codes; `today()` and `now()` recorded and replayable; a glossary. From the second, independent reading the same day: NEWLINE meaning decided by the innermost bracket and the value of a block; raw strings and the regex dialect; `1e+6`, the smallest Int and correctly rounded Float literals; a type-join rule (`List<Result>`); comparison and identity as two relations (`NA` identical to `NA` for `sort`, `distinct`, `is_in` and grouping); a conversion table and implicit Int-to-Float; columns as values and no lifting of project functions; `Word` and `Type` values; integer edge cases and Float types for `factorial` and `round`; scalar special values and the rounding mode; typed bare `NA` and `[]`; no `+` on text; namespaces `dist` and `power` as registry lookups; misuse diagnostics for other languages' tokens; `case` as a condition chain; `break` and `continue` in collecting loops; narrowing after `is(Failed)`; order-independent definitions, exact argument matching and effects allowed only in scripts; the random-number derivation; parallel-loop observables; a formal edition with `"preview"` before 1.0.0; the interpreter path for `external` kept outside the project; writes confined to the project; pragma and `///` grammar; the CSV writing rules; a category-level warning
- [x] Help contract (section 9.1, 16 October 2026): every function ships with an R-style help page (summary, generated usage, description, every argument, value, details and references for statistical methods, generated warnings and accuracy, see also, checked examples, availability); a built-in without a complete page does not build, a module function without one fails `zeff check` (Z0319), a script function needs its summary line (W0303); example data through the built-in data root `zeff:`; W1001 to W1006 numbered
- [x] Leakage handling (section 7.5 of the Language Reference, 16 October 2026), after tidymodels: splits as roles (`holdout`, `training`, `testing`, `folds` with `strata:`, `group:`, `time:`); recipes as fitted transformations in chain syntax, estimated on the analysis rows of every fold; `spec.*` model specifications and `grid`; `learn`, `tune`, `score`, `best`; the testing view scored once; a leakage checker on column lineage (W1101 to W1106); cross-fitting by default in the causal methods; all in 1.5, with `holdout` moved from `data` to `resample`
- [x] Importing packages (section 8.4, 16 October 2026): two kinds of package, Zeff-source and WebAssembly component, under one manifest and the help contract; `use pkg`, `use pkg::name` and qualified names, also in method position; one version per project; `zeff add`, `update`, `remove`, `packages`, `vendor` and `publish`; a signed static registry whose CI grants the validated badge; yanked versions kept for existing locks; components bit-identical by running as WebAssembly natively too
- [x] The `datasets` package (section 8.5): public open-access and synthetic datasets with licence, provenance, cleaning or generating scripts and help pages; the `zeff:` data root; immutable within an engine version; small ones in the engine, large ones fetched and cached; `dataset` and `datasets` in 0.2.0
- [x] Plots as a layered grammar (section 7.6 of the Language Reference): `plot` with aesthetic mappings, marks, statistical layers computed by the engine's own functions, scales, coordinates, facets, guides and one default theme; the ten plotting functions become shorthands; Okabe–Ito and viridis by default; 25 grammar functions in 0.7.0 and `smooth`, `violin`, `aggregate`, `arrange`, `computed` in 1.2
- [x] Importing data (section 6.1 of the Language Reference, 16 October 2026): one `import` for delimited, fixed-width, Excel, OpenDocument, Parquet, Arrow, Stata, JSON, SPSS, SAS, R, HTML and local database files, with shared cleaning options and a note of what each format kept; `save` mirrors it with Parquet as the lossless interchange; readers in pure Rust or permissively licensed so the browser reads the same formats
- [x] APIs (section 8.6): a `web` package with `fetch`, `secret`, `flatten` and `rate_limit`; opt-in per project; every response cached, hashed and recorded, replayed by default, `--refresh` and `--offline`; secrets never in a project; fetched data vendored into replication packages; API wrappers as ordinary packages
- [x] Decisions of 16 October 2026 (zeff_open_decisions.md, the "now" group): the specification is published as two volumes (section 14; their common source was removed on 17 October, so each volume is edited directly); `iterate` (0.5.0), `event` (0.6.0), `posthoc` with factorial `anova(type:)` and `dist.tukey` (0.7.0) and `iv.check` (0.10.0) are adopted, so 1.0 has 256 functions and nothing remains proposed; the five power functions and `survey()` form the Design release 1.9 together with `factorial_design`, `fractional_design`, `response_surface`, `repeated_anova` and `tost`, now in the catalogue; the licence is Apache 2.0
- [x] Column types for the data to come (section 4.3 of the Language Reference, 16 October 2026): one column-type interface with Arrow extension metadata, types added only by the engine; computable and opaque types, with list, record, `Bytes`, `FileRef`, `Geometry` and `Duration` columns carried from 1.0 and computed on as their packages arrive; a metadata store with fixed keys replacing labels as a special case; `Network` reserved as a value type; a reader interface behind `import`; `fetch` generalised to sources; clustering generalised to dependence structures in the variance layer; `unnest` added to the roadmap (500 functions in all)
- [x] Future-proofing sweep (17 October 2026; sections 3.3, 3.8, 4.3, 6, 7.6, 8.3): `Period` reserved with a frequency in its metadata and the meaning of a panel gap fixed by the time variable's type; `Date − Date` stays Int days when `Duration` arrives; `Matrix` and `Vector` reserved with `*` as the matrix product, `.transpose()`, `m[i, j]` and `to(Matrix)`; embeddings as fixed-size lists; closures as `|x| expr`; censored outcomes through the formula's expression left side; composite panel units additive; plots as a versioned scene exported as SVG, PDF or PNG from a renderer with embedded fonts, byte-identical on every machine
- [x] The command line and installation (zeff_cli_install.md, 16 October 2026; section 2.1): a small launcher with engines installed on demand, verified against a built-in key and kept side by side in one store shared with Zemp desktop; installer script, Homebrew, winget, Scoop, signed archives, offline bundle, container image and GitHub Action at 1.0.0, PyPI and conda after 1.0 on request; `zeff repl` as an append-only session script with `zeff eval`; `zeff selftest`, `zeff engine`, `zeff doctor`, `zeff runs`, `zeff export replication` and `zeff verify`; baseline x86-64 builds; Z0709 to Z0711
- [x] Structure review, research goals: a thirteenth goal, Design, with Mechanism and Heterogeneity shown under Causal in Zemp's menus; a tagging pass giving `reg`, `logistic`, `probit` and `predict` the `predictive` tag, `logistic` and `probit` the `causal` tag, `describe`, `head` and `tail` `descriptive`, and `sample`, `seed`, `draw`, the power functions, `survey` weighting and `randomize` the `design` tag; generic result methods tagged `general`
- [x] Storage formats (17 October 2026; section 8.7): no file format of Zeff's own; Arrow IPC for the import and result caches, memory-mapped on the desktop and LZ4-compressed in the browser, and every format but Parquet and Arrow parsed once into the cache; Parquet with fixed writer settings for everything kept, byte-identical on every target, with statistics and a page index and panels sorted by unit and time for row-group skipping; the Zeff Parquet profile for labels, categories, panel declarations and extension types; BLAKE3 for file hashes, with unchanged files keeping their last hash; memory-mapped files counted by the pages touched; a file of several frames and results left open for 1.5
- [x] Audit of all documents (zeff_audit_2026-10-17.md, 17 October 2026): all 26 reserved words allowed as argument and field names, so `type:` parses, and `match` renamed `matching`; 243 functions by 0.7.0; the x86-64 baseline is SSE2 everywhere; `smooth(method: lm)` fitted by the kernel's least squares and `smooth(fit:)` drawing any fitted model, so `plot` calls nothing above it; `g.plot()` in 1.0 at 0.10.0 (257 functions); `iv.check` renamed `exclusion_check` and rule 6 rewritten for every name with two homes; package names may match ordinary arguments but not shared ones; `records:` replaces the JSON `path:` option of `import` and `fetch`; `matrix`, `vector` and `transpose` reserved in `core` for 1.8 and `surv` placed in `glm` (505 functions in all); a `Term` type for term names; one-sided formulas, `y ~ .`, the `spec.` namespace and `Fn(…, ..)` types in the grammar; Floats print to six significant digits and `report` tables to three decimals; `cluster:` takes one variable in 1.0; `zeff explain` (0.8.0) and the names deadline (0.9.0) aligned
- [x] Semantic versioning (17 October 2026): major releases may break scripts and come with a migration guide; minor releases may break scripts only before 1.0 and add without breaking from 1.0; patches fix without adding, and name every result they change (section 14, Version numbers); the release once planned as 2.0 (third-party packages, user-defined types) adds without breaking and is therefore 1.11, and no 2.0 is planned
- [x] Second audit of 17 October 2026 (zeff_audit_2026-10-17b.md), applied the same day: the two volumes are the edited files, with no generated source; the 0.1.0 row gains the function registry with the help build-check and the first five commands; a bare name that a newer engine's built-in would capture is an error (Z0109) that `zeff engine use` rewrites before the pin moves, so additions after 1.0 never change what a script calls; the version table's patch row relabelled, `zeff fix` promised only for editions, patch releases from 0.9.0 with the known-issues list and `zeff audit`; Z0412 and Z0413 written into the Language Reference; user-defined types and AI assistance each given one release home; the business model's conflicts with the Zemp Specification recorded as open decisions (#25, #27, #28, #34 to #37 of zeff_open_decisions.md) rather than settled
- [x] Fresh start of the code (17 October 2026): the prototype engine built as 0.0.1 is set aside and no version counts as released; 0.1.0 is rebuilt from scratch with the ten functions under their final names, on the tiered Cargo workspace, the typed IR, diagnostics as data and Arrow columns from the first commit, so later releases add functions rather than rework foundations; the specifications are unchanged
- [x] Source files per function (17 October 2026; section 9.1, Files): help is always one file per function; Rust code is grouped by family into modules of its package crate, so functions that share helpers share a module; Zeff code is one `.zeff` file per function in `functions/`, with private helpers and a small family read together allowed to share it; the registry build matches help to functions by name and fails on a function without a help file or a help file without a function
- [x] Names kept (17 October 2026): Zeff for the language and Zemp for the application, rather than alternatives considered the same day; trademark and domain checks remain open decisions (#31, #37 of zeff_open_decisions.md)
- [x] Zemp Studio (1 November 2026): the full edition of Zemp is named Zemp Studio, beside Zemp Lite; Zemp alone stays the name of the application and the product line (Zemp Specification, section 2); `zeff app install studio` and the `zemp-studio` package names follow
- [x] Eight functions brought into 1.0 (7 November 2026; zeff_open_decisions.md, #88), after a study of 135 R packages against the catalogue: `ar_test` at 0.8.0; `margins` (for `reg`, `logistic` and `probit`), `roc` and `confusion` at 0.9.0; `dist.weibull`, `dist.logistic`, `dist.hypergeometric` and `mcnemar_test` at 0.10.0, where `merge` also gains `join: semi | anti`; 1.0 is 267 functions, with 266 on the roadmap and 533 in all
- [x] Risk register (17 October 2026): zeff_risk_register.md, twelve risks with early warnings, mitigations and fallbacks, reviewed at every minor release (section 14)
- [x] `.gitignore` from `zeff new` (17 October 2026; section 2): caches, run records, the project lock file and session script, Zemp's view state and `data/` left out by default, for the Git panel of Zemp and Zemp Lite (Zemp Specification, section 5)
- [x] Installation from the command line only, for now (17 October 2026; section 2.1): the launcher from the installer script, a package manager, an archive or the offline bundle, and the desktop apps, Zemp Lite and Zemp, from `zeff app install lite | zemp` or a package manager, each verified against the launcher's built-in key; setup files for Zeff and the apps deferred to the code-signing decision (zeff_open_decisions.md, #23 and #38)
- [x] Third audit of 17 October 2026 (zeff_audit_2026-10-17c.md), applied the same day: the four-target identity check and bundle tracking in the 0.1.0 row, as the risk register's R2 and R4 assume; `zeff app` and the offline bundle placed at 0.11.0 with Zemp's desktop beta; eighteen packages, not fifteen, empty in 1.0; the project lock file and session script added to `zeff new`'s `.gitignore`; a printed form for column values (section 3.8 of the Language Reference) and the help examples aligned with the printing rules; Zemp Lite web placed on Zemp web's origin; cross-references settled on each document's current file name; the open-decisions register brought up to date (#23, #33, #38 to #40)

---
