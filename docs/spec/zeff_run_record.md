# The Zeff run record, version 1

This page says what Zeff keeps of every run of a script: what ran, on which engine, when, what it read and wrote, what it said, and each statement with its time. It is for anyone who reads a record in another tool, and for the commands of Zeff that read records: `zeff audit`, `zeff runs`, `zeff export replication` and `zeff verify`.

The page is published with Zeff 0.11.0. It belongs to the Engine and Project Specification, section 2 ("Recorded runs"), section 2.1 ("Running") and section 8.3, point 5: "Everything that leaves the engine has a versioned schema".

## 1. The rule of the record

Every `zeff run` writes one record, whether the script ran to its end, stopped at an error or was refused by the check. A run that an interface asks of the engine in a browser writes one too, in the project the interface holds. `zeff check`, `zeff eval`, `zeff test` and the console write none.

- The record is one JSON object in UTF-8, written with two spaces a level and a line break at the end.
- It lies in the project, in a folder of its own that carries the run's name: `.zeff/runs/<id>/run.json`.
- The name is the day and the time the run began by the machine's clock, `2026-12-19T14-03-22`. A second run that began within the same second is `2026-12-19T14-03-22-2`, a third `-3`. A run on a machine with no clock is `undated`, then `undated-2`.
- The last line a run writes on standard error names the record: `run recorded: .zeff/runs/2026-12-19T14-03-22`. Under `--format json` nothing is written on standard error, and the output's member `record` holds the same path. Where a file of a data root was not the file the last run read (W0701), the line names it after the record, and the output as JSON lists it under `changed` (section 8).
- A project that cannot be written still runs. The record is then left out, and so is the line.

The record stays in the project and is sent nowhere. The `.gitignore` that `zeff new` writes leaves `.zeff/runs/` out of a repository.

Every member of this page is always written. A member that has nothing to hold is `null`, `false` or an empty list, as its row says. The members of section 12 are kept for commands that come later and are empty until then, so that the form need not change when those commands come.

The version is the member `zeff_run`. A member may be added to version 1, and a reader passes by a member it does not know. No member of version 1 is removed or changes its meaning. The version changes only with an edition of the language.

Until Zeff 1.0 the language is in its preview edition, and so is this record: a release may change it, and its notes then say what changed.

## 2. The record's members

*Members of the record.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `zeff_run` | number | The version of this form: 1 |
| `id` | text | The run's name, which is its folder's |
| `engine` | object | What the engine says of itself (section 3) |
| `script` | text | The script, by its path from the project folder: `scripts/main.zeff` |
| `script_hash` | text | The hash of the script's text as it was run (section 8) |
| `on` | text or null | The day the run began, `2026-12-19`; null on a machine with no clock |
| `at` | text or null | The time of day it began, `14:03:22`; null with `on` |
| `duration_us` | number or null | How long the run took, in microseconds (section 13) |
| `exit_code` | number | How the run ended: 0, 1 for an error of the script, 2 for an internal error, 3 for a warning that `--deny-warnings` refused |
| `asked` | list of numbers or null | For a partial run, the statements it was asked to run, by their `index` (section 10); null for a run of the whole script |
| `options` | object | How the run was asked for (section 4) |
| `seeds` | list | The seed in force, from the statement that set it (section 5) |
| `clock` | list | Each reading of the clock by the script (section 5) |
| `messages` | list | Every error, warning and note the run printed (section 6) |
| `silenced` | list | Every warning a pragma silenced, with its reason (section 7) |
| `read` | list | Every file the run read (section 8) |
| `wrote` | list | Every file the run wrote (section 8) |
| `changes` | list | Every change the script made to a file or a folder of the project (section 8) |
| `order` | list of text | Only in the record of a project that lists its scripts in their order: the scripts as `run` of `zeff.toml` listed them when the run was made, each by its path from the project folder (open decision #395). A project that lists none has no such member |
| `calls` | list | Every distinct call of a built-in function (section 9) |
| `cites` | list | What those calls rest on, for a bibliography: the datasets named and the options a reference is tied to (section 9) |
| `statements` | list | Each statement of the script (section 10) |
| `fits` | list | Each fitted model the script bound, with what was done with it (section 11) |
| `previous` | null | Kept for later (section 12) |
| `plan` | null | Kept for later (section 12) |
| `declared` | list, empty | Kept for later (section 12) |
| `signature` | null | Kept for later (section 12) |
| `git` | null | Kept for later (section 12) |
| `stand_ins` | list, empty | Kept for later (section 12) |
| `anonymous` | false | Kept for later (section 12) |
| `certificates` | list, empty | Kept for later (section 12) |
| `external` | list, empty | Kept for later (section 12) |
| `fetched` | list, empty | Kept for later (section 12) |
| `peak_memory_bytes` | number or null | The most memory the program that made the run held at one moment, in bytes; null where the program does not count it (section 13) |

## 3. The engine

What `zeff version --verbose` prints of the build that ran the script.

*Members of `engine`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `version` | text | The engine's version: `0.11.0` |
| `build` | text | `official` for a build of the release workflow, `source` for any other |
| `target` | text or null | The machine it was built for, as the archives name it: `macos-arm64`. `web` for the engine that runs in a browser |
| `commit` | text or null | The commit of the sources, twelve characters |
| `toolchain` | text or null | The compiler, as it names itself |
| `launcher` | text or null | The version of the launcher that started the engine; null for an engine run on its own |

A host that does not know one of the last four writes null.

## 4. The options

Only the options that bear on what a run gives.

*Members of `options`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `width` | number | The page width frames and tables were printed at |
| `deny_warnings` | true or false | Whether `--deny-warnings` was given |
| `memory` | number or null | The memory budget in bytes that `--memory` gave; null where the option was not given |

## 5. Seeds and the clock

`seeds` holds the seed in force, at the statement from which it was: the statement that calls `seed(n)` or, in a script that sets none, the first statement that drew random numbers, for which the engine chose one. A script sets its seed once, so the list has one item, or none for a script that neither sets a seed nor draws.

*Members of `seeds`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `statement` | number | The statement, by its `index` (section 10) |
| `seed` | number | The seed in force from that statement on |
| `chosen` | true or false | True where the engine chose it, false where the script gave it |

`clock` has one item for each call of `today()` or `now()` (W0703), in the order made.

*Members of `clock`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `statement` | number | The statement that read the clock |
| `function` | text | `today` or `now` |
| `value` | text | What it gave, as it is printed: `2026-12-19` for `today`, `2026-12-19T14:03:22.123456` for `now` |

## 6. Messages

Every error, warning and note the run printed, in the order printed: first those of the check, before any statement ran, then each statement's. Among a statement's are the notes the engine raised on the steps inside a project function, which the run did not print (Language Reference, section 10.2): each names its function in `inside`. A warning printed once for many cases is one item, as it was printed. A warning that `--deny-warnings` refused is here as the error it was made.

*Members of `messages`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `statement` | number or null | The statement that raised it; null for a message of the check |
| `file` | text or null | For a message of the check, the file it points at; null for a statement's message |
| `line` | number or null | The line it points at: for a statement's message, the line the statement begins on |
| `code` | text or null | The code, `W1001`; null for a note that has none |
| `severity` | text | `error`, `warning` or `note` |
| `message` | text | The message's own sentence, without its code, its place and its advice |
| `inside` | text or null | For a note of a step inside a project function, the function: the note is kept here and was not printed. Null for a message that was printed |

A message is kept in full. One that quotes rows of the data, as an error of the data does, holds those values (Language Reference, section 11.1).

The record that a replication package carries can differ here. Where the package leaves data out and was made with `--messages codes`, the record of each run on that data holds `left out of the package` as the `message` of every message a statement raised, of every item of `silenced` and of every message of a loop's pass, and null for `start`, for the `value` of each pass and for its `state` (section 10). Every other member is the run's. The project's own record is not changed.

## 7. Silenced warnings

Each warning that a pragma `// zeff: allow(CODE) reason` silenced, in the order raised. None of them is among `messages`.

*Members of `silenced`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `code` | text | The warning's code |
| `file` | text | The file the pragma stands in |
| `line` | number | The line of the statement the pragma stands on |
| `reason` | text | The reason the pragma gives |
| `message` | text | The warning as it would have been printed |

## 8. Files and hashes

Every hash of a record is written with its algorithm's name: `blake3:` and the 64 hexadecimal digits of the BLAKE3 hash of the bytes (Engine and Project Specification, section 8.7, "Hashing").

`read` lists every file the run read, once each, in the order first read: the files of the project, then the files of data roots. A dataset shipped with Zeff is no file of the project and is not listed: the engine's version fixes it.

*Members of `read`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `path` | text | A file of the project by its path from the project folder, `data/wages.csv`; a file of a data root by the path a script writes, `lfs:wages.parquet` |
| `hash` | text | The hash of the file's bytes as they were when the run first read it |
| `bytes` | number | The file's size in bytes |
| `root` | text or null | The data root's name, for a file of one; null for a file of the project |
| `from_copy` | true or false | True where an `import` took the frame from its copy in the import cache and did not parse the file. The hash is then the one kept with the copy, which holds while the file's size and times are unchanged |
| `written_by` | object or null | The run that wrote the file, as said below. Null for a file that no recorded run wrote: data that is given |
| `changed` | true or false | True for a file of a data root that was not the file the last run read (W0701), which the run's closing line names too. False for every file of the project |

*Members of `read.written_by`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `run` | text | The run's name, which is the `id` of its record: the latest earlier run recorded as having written the file, or this run itself where it wrote the file before reading it. A run recorded by release 0.9.0 or 0.10.0 is named by its file without the ending, `20261122-140322` |
| `script` | text | That run's script |

A script that reads a file another script writes rests on that script's run. `written_by` names it, so that a reader of the records can put the scripts of a project in the order their files ask for.

`wrote` lists every file the run wrote, once each, in the order first written.

*Members of `wrote`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `path` | text | The file, by its path from the project folder: `output/table.csv` |
| `hash` | text | The hash of the bytes the run last wrote to it |
| `bytes` | number | Their count |

`changes` lists every change the script made to the files and folders of the project by moving, copying or removing a file or a folder or by making a folder (open decision #393), in the order made. A folder that is moved, copied or removed has a line of its own and one for each file it held, and a folder's path ends with `/`. A folder that is asked for has its line whether or not it was there. A file that is moved away or removed is no longer among `wrote`, which lists the files the run left, and the source of a move or a copy is among `read`. The member is written from release 0.12.0: a record made before has none, and is read as a record with no change.

*Members of `changes`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `what` | text | `move`, `copy`, `remove` or `make_folder` |
| `path` | text | The file or folder moved, copied, removed or made, by its path from the project folder. A file copied from a data root, or from the files that ship with Zeff, by the path a script writes |
| `to` | text or null | Where a move or a copy put it. Null for a removal and for a folder made |
| `before` | text or null | The hash of the file the change took away: the file removed, or the file that a move or a copy replaced. Null where no file was taken away, and for a folder |
| `after` | text or null | The hash of the file that a move or a copy put at `to`. Null for a removal and for a folder |
| `earlier` | true or false | True where what the change took away or met was there before the run began and was not of the run's making: the file removed, the file replaced, the folder removed, or a folder asked for that was there already |

A script that clears away what its last run left, and then writes it again, does at its second run what it had no need to do at its first. Two runs are therefore compared by their changes as a run from nothing would make them: a removal whose `earlier` is true is left out, and any other line whose `earlier` is true is compared without its `before`. `zeff runs diff` and `zeff verify` compare in this way, and `zeff runs show` gives every line as it is.

## 9. Calls

Every distinct call of a built-in function in the script and in the functions of the project it reaches, each pair of a function and the options written kept once, in the order of the names. The calls are read from the checked script and not traced as it runs: a call in a branch that was not taken is among them. `zeff audit` reads this list against the known wrong results.

*Members of `calls`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `function` | text | The function's name: `reg` |
| `package` | text | Its package: `regress` |
| `options` | list of text | The options written at the call, by name, in the order of the names |

`calls` does not say which dataset a script asked for, or that its `se:` was `robust`, and a bibliography needs both: the help page of `reg` ties one work to robust standard errors and others to `cluster` and `fe`. `cites` holds them, read from the checked script in the same way, for `zeff cite` (Engine and Project Specification, section 2.1). It has one item for each dataset named, and one for each function called with an option its page ties a work to; a function used without such an option is in `calls` alone. An option left at a default that a work is tied to is among them, and so is one whose word only the run could know.

*Members of `cites`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `function` | text | The function's name: `reg`; `dataset` for a dataset |
| `package` | text | Its package |
| `dataset` | text or null | The dataset named, `wages`; null for any other function |
| `options` | list of text | The options used, as the help page writes them: `fe`, `se: robust` |

## 10. Statements

One item for each statement of the script, in order, whether it ran or not. A statement is a `let`, a `print`, an expression on a line of its own, or a loop with everything inside it.

*Members of `statements`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `index` | number | Its place among the statements, from 1 |
| `line` | number | The line it begins on |
| `end_line` | number | The line it ends on |
| `ran` | true or false | Whether the run reached it. A run that stops leaves the statements after it not run, and a partial run those it left out (below) |
| `failed` | true or false | Whether the run stopped at it |
| `name` | text or null | The name a `let` binds |
| `type` | text or null | The type of its result, as `type_of` names it: `Frame`, `RegFit`, `Float`. Null for a statement that gives no value or did not run |
| `rows` | number or null | The rows of a frame or a printed table |
| `columns` | number or null | The variables of a frame, the columns of a table |
| `length` | number or null | The length of a column or a list, the fields of a record |
| `n` | number or null | The observations a fit or a test used |
| `began` | text or null | When it began, `2026-12-19T14:03:22.123456` (section 13) |
| `duration_us` | number or null | How long it took, in microseconds (section 13) |
| `cached` | true or false | Whether its result came from the result cache and was not computed. Its `began` and `duration_us` are then those of reading the result back |
| `result` | text or null | The hash of the statement's result, as said below. Null for a statement that has none |
| `printed` | text or null | The hash of what it printed on standard output; null where it printed nothing |
| `key` | text or null | The statement's identity: the hash its result is kept under in the result cache (Engine and Project Specification, section 8.3, point 4), as said below. Null for a statement that did not run, for one that reads a value with no identity, and in a run that takes no keys |
| `reads` | list of numbers | The earlier statements whose bindings it reads, by their `index` |
| `calls` | list | The built-in functions called inside it, as in section 9 |
| `functions` | list of text | The functions of the project it calls or names |
| `drew` | true or false | Whether it drew from the run's stream of random numbers |
| `loops` | list | Each loop it ran, with its passes, as said below; empty for a statement that ran none, and for one whose result came from the cache, which ran nothing |

The result of a statement is the value a `let` binds or an expression gives. A statement that gives nothing and prints, as `print(fit)` does, has for its result the value it printed, and where it printed several, the list of them in the order printed. Its hash is the hash of a result of the Zeff result schema (`zeff_result_schema.md`, section 1), which is taken of the value's public files and names no machine and no engine: the same script on the same data gives the same hash wherever it runs. That holds for a frame read from an Arrow or a Parquet file that `save` wrote, though the file names the engine that wrote it and its own hash changes with the engine: the frame knows such a file by its path alone (open decision #475).

- A statement that gives nothing and prints nothing has no result: a file saved, a seed set, an `assert`. Nor has a statement that failed or did not run, or a value nested deeper than the schema holds.
- A frame or a fit that a `let` binds is printed under its name, and the name is part of the value. `let v = w` is then another result than `w`, with the same table.
- `printed` is the hash of the text, at the width of the run. `result` is the hash of the value, to the last bit of every number.
- `key` is the hash of what the statement is and what it was given: its text, the text of each function of the project it reaches, the values it reads, and the engine, the edition, the script and the page width of the run. Nothing of where the statement stands is in it, so a statement that moved down the script has the key it had. Two statements with one key in two runs were asked the same question, whatever they answered; `result` says whether they answered alike. A build from source names itself in the key, so its keys are not those of another build.
- The hash costs the run little. A frame is hashed once however many statements give it, and a frame that `import` took from its copy in the import cache has the hash the copy was written under and is not read. Taking it changes nothing the run does or is refused: a frame is looked at and left as it was, and the memory budget counts nothing for it.

*Members of `statements.calls`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `function` | text | As in section 9 |
| `package` | text | As in section 9 |
| `options` | list of text | As in section 9 |

### Loops and their passes

A loop that a statement runs keeps each of its passes, as the loop inspector shows them (C23 of open decision #175, as #383 leaves it; #76): a `for` written in the statement, `[for ...]` among them, and a call of `iterate`. A loop inside a pass of another, or inside a function of the project, is part of that pass or of that call and has no item of its own. Each pass is kept with its time. Its messages are counted once each, so a note printed once for all the passes, as section 6 keeps it, is here at every pass that raised it.

However many passes a loop makes, at most 300 are kept: every pass of a loop of 200 or fewer. A longer loop keeps its first 100 passes, its last 100, and up to 100 of those between that failed, raised a warning or an error, or in which a step or the value kept no rows, the first of them met. `omitted` counts the passes left out, so that a reader can say how many there were.

*Members of `statements.loops`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `kind` | text | `for`, for a loop or a list made by `[for ...]`; `iterate` |
| `line` | number | The line it is written on: of the loop variable of a `for`, of the call of `iterate` |
| `variable` | text or null | The loop variable of a `for`; null for `iterate` |
| `start` | list or null | For `iterate`, the state it began from, field by field, as each pass's `state` holds it; null for a `for` |
| `passes` | number | The passes it made |
| `omitted` | number | The passes not kept, as said above: 0 for a loop kept whole |
| `kept` | list | The passes kept, in order |

*Members of `statements.loops.start`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `name` | text | The field's name |
| `value` | number, true or false, text or null | A number, `true` or `false` as itself, `NA` as null, and any other value in a few words, as `value` of a pass says it |

*Members of `statements.loops.kept`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `pass` | number | Its number, from 1 |
| `value` | text or null | What the loop variable held, in a few words, as an error's chain says it: a number or a logical value as it is, a text in quotes and cut at 24 characters, a variable by its name, a frame by its rows and variables, anything else by its type. Null for `iterate` |
| `steps` | list | Each `let` of the loop's body that ran in the pass, in order, with what it bound |
| `type` | text or null | For a pass of `[for ...]`, the type of the value it gave to the list; null otherwise |
| `rows` | number or null | The rows of that value, as a statement's `rows` |
| `columns` | number or null | Its columns, as a statement's `columns` |
| `length` | number or null | Its length, as a statement's `length` |
| `state` | list or null | For `iterate`, the state the pass returned, field by field, as `start`; null for a `for` |
| `done` | true, false or null | For `iterate`, what `done` gave on the pass; null for a `for` |
| `ended` | text | How it ended: `next` for a pass that ran to its end, `continue`, `break`, `return`, or `failed` for a pass that stopped the run with an error |
| `messages` | list | Every error, warning and note it raised, in order; a failed pass ends with its error |
| `duration_us` | number or null | How long it took, in microseconds (section 13) |

*Members of `statements.loops.kept.steps`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `line` | number | The line of the `let` |
| `name` | text | The name it binds |
| `type` | text | The type of what it bound |
| `rows` | number or null | Its rows, as a statement's `rows` |
| `columns` | number or null | Its columns, as a statement's `columns` |
| `length` | number or null | Its length, as a statement's `length` |

*Members of `statements.loops.kept.state`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `name` | text | The field's name |
| `value` | number, true or false, text or null | As in `start` |

*Members of `statements.loops.kept.messages`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `file` | null | Kept null: a pass is of the script |
| `line` | number or null | The line of the script it points at; null for a message that points at none |
| `code` | text or null | As in section 6 |
| `severity` | text | As in section 6 |
| `message` | text | As in section 6 |
| `inside` | text or null | As in section 6 |

### Partial runs

An interface may run some statements of a script and not the rest: **Run to here**, or the statements a change has put out of date (C12 of #175). Such a run runs the statements asked for with every statement they need, in the script's order: the statements whose bindings they read, and theirs; a statement that sets the seed before them; and, where any of these draws random numbers, every statement before the last of them that draws, with what it needs. The stream of random numbers is keyed by the place of a drawing statement among those that draw (Engine and Project Specification, section 8.3, point 3), so each statement of a partial run draws the numbers a run of the whole script gives it. The record's `asked` lists the statements asked for; every statement of the script has its item, and one the run left out has `ran` false and nothing else of a run.

## 11. Fits

One item for each fitted model that a `let` bound: a result whose type ends in `Fit`. `applied` lists what the script then did with it: every built-in function called inside a later statement that reads the binding. Whether a fit has had a given check is read from here.

*Members of `fits`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `statement` | number | The statement that bound it |
| `name` | text | The name it was bound to |
| `type` | text | `RegFit`, `GlmFit` or `IvFit` |
| `applied` | list | The calls of the later statements that read it |

*Members of `fits.applied`.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `statement` | number | The later statement |
| `function` | text | As in section 9 |
| `package` | text | As in section 9 |
| `options` | list of text | As in section 9 |

A function applied to something made from the fit in an earlier statement, as a test of residuals bound by a `let` of their own, is found through `reads`.

## 12. Members kept for later commands

These are written by every run and are empty. A later release fills them without a change of version.

| Member | Empty as | Kept for |
| --- | --- | --- |
| `previous` | null | The hash of the record before this one, so that a record taken out of a history leaves a gap |
| `plan` | null | The stamp of a plan made before the data were read |
| `declared` | empty list | The checksums an author declares for the sources |
| `signature` | null | The author's signature of the record, with the public key |
| `git` | null | The Git commit the project was at, and whether it had changes not committed |
| `stand_ins` | empty list | Stand-in data supplied for a data root that may not be shared |
| `anonymous` | false | Whether what names the author was left out for review |
| `certificates` | empty list | Statements signed by someone who verified the run on data that may not be shared |
| `external` | empty list | The external steps the run made, which no rerun verifies |
| `fetched` | empty list | The responses fetched from outside, each with its hash |

## 13. Times and memory

`on`, `at`, `duration_us`, each statement's `began` and `duration_us`, and the `duration_us` of each pass of a loop are read from the machine's clock: local time with no zone, as a `DateTime` of the language has none. On a machine with no clock they are null and the run is `undated`.

They are facts of one run on one machine and differ at every run. No hash holds them, and nothing compares them: two runs that differ only in their times are the same run.

`peak_memory_bytes` is a fact of the same kind. The `zeff` program counts the memory it takes and gives back, and the member holds the most it held at one moment from its start to the end of the run: the engine's own tables, the script's data and the working memory of its statements. A file the engine maps into memory, as the import cache's copy of a data file is, is not counted, since the system can let its pages go, so the figure is below what the system reports for the program. It is null in a record made where nothing counts, as in the browser. `zeff runs show` prints it, the first page of a replication package gives the largest of its runs, and `zeff runs diff` and `zeff verify` leave it out.

## 14. Records of releases 0.9.0 and 0.10.0

Those releases kept a smaller, provisional record for `zeff audit`: one file `.zeff/runs/<day>-<time>.toml` with `format = 0`, the engine, the day, the script, the exit code, the calls and, from 0.11.0's own development builds, the files read and written. No run writes that form any longer. It is still read: `zeff audit` reads the records of both forms in the order of the runs, and a run that finds a file written or read by an earlier run names that run from a record of either form.

## 15. What a reader may rely on

- One record for every run, under a name that sorts in the order of the runs.
- Every member of sections 2 to 11 present, with the type its row gives; but `changes`, which a record made before release 0.12.0 does not have, and `order`, which only the record of a project that lists its scripts has.
- A hash that names its algorithm, and that is the same for the same bytes on every machine.
- `messages`, `silenced`, `read`, `wrote`, `changes` as a run from nothing would make them (section 8), `calls`, `cites` and `statements` without their times the same for two runs of the same script on the same files, engine and options, whatever the machine, where the script sets its seed if it draws and does not read the clock.
- Nothing of the data beyond what a message quotes and what a loop's passes keep (section 10): what a loop variable held, in a few words, and the fields of `iterate`'s state. No other value of a result, and no row of a frame. A record in a replication package made with `--messages codes` holds neither of the two (section 6).

## 16. The data manifest

A record says what one run read. The data manifest says it of the project: one file, `.zeff/data.json`, which lists every file the project's scripts read. A repository carries it where it leaves the data out, as the `.gitignore` of `zeff new` does, so that a copy made from the repository says which files it needs and checks each one that is supplied (Engine and Project Specification, section 2, "Data manifest").

Every run that keeps its record brings the manifest up to date from it:

- Each file of the record's `read` that the run had not itself written is listed as the run found it, with the run's script among its readers.
- A run that ended with exit code 0 read every file its script reads, so its script is taken from the readers of every other file. A run that failed may have stopped before a read, and takes nothing away.
- A reader whose script is no longer in the project is taken away, and a file left with no reader is no longer listed.

The manifest holds no time and no name of a run, and its files are in the order of their paths. Runs that read the same files therefore leave it as it was, byte for byte, and in a repository it changes only when the data or the scripts that read them change. A project whose runs have read no file has no manifest. A repository whose own `.gitignore` leaves all of `.zeff/` out does not carry the manifest: the lines that `zeff new` writes leave out the folders of `.zeff/` one by one, and not this file. A manifest that cannot be read, or that is of another version, is passed over and written anew by the next run.

*What the manifest holds.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `zeff_data` | number | The version of the manifest's form: 1 |
| `files` | list | The files, as below |

*What each of `files` holds.*

| Member | Holds | Meaning |
| --- | --- | --- |
| `path` | text | The file as a record's `read` names it: a file of the project by its path from the project folder, a file of a data root by the path a script writes |
| `hash` | text | The hash of the file's bytes as the latest run that read it found them, written as a record writes a hash |
| `bytes` | number | The file's size in bytes |
| `root` | text or null | The data root's name, for a file of one; null for a file of the project |
| `written_by` | text or null | The script of the latest recorded run that wrote the file: the file is made by running that script. Null for a file that is given |
| `read_by` | list of text | The scripts whose latest runs read the file, in order |

`zeff check` compares the project with its manifest and changes nothing: a file listed that is not there is named with its size and its readers, and with the script that writes it where one does (W0707); a file that is there and whose hash is not the one listed is named with the first digits of both hashes (W0708); and a script that reads a file which another script writes is named with that script, by `written_by` and `read_by` (W0710). A run that does not find a file the manifest lists says what the manifest knows of it (Z0715).

The manifest is in preview with the record until Zeff 1.0.

## 17. The run's output

Beside its record a run keeps what its statements printed and said: `.zeff/runs/<id>/output.json`. An interface shows it when a project is opened, each statement with when it ran, without running the script.

The record names no value of a result (section 15). The output is what the statements printed, so it holds values, and it is a file of its own for that reason: a reader of records never opens it, and a project that shares its records need not share its outputs.

The file is the engine's own working file, as the caches are. Its form is not part of this page and may change at any release. It is asked of the engine: an interface asks the worker for the last output of a script, and is given each statement as the outcome of a run gives it, with the run it is from and when it began. A statement that a partial run left out is given from the run before it, as long as that run was of the same text of the script.

The engine also says, of the script as it is written now and without a run, whether what the last output shows of each statement is still the result of the code above it (open decision #175, C3). A statement's result stands while its key is the key the last output has for it (section 10), every file it read holds the bytes it read, and, where it drew random numbers, the statements above it that set the seed or draw are those that were there, each standing. Of a statement that does not stand the engine gives each reason: the statement is new or edited; a name in it has come to stand for something else; a function of the project it reaches has changed; it reads the binding of a statement above that does not stand; a file it read has changed; the seed, or its place among the draws; the engine, the edition or the way the run is asked for; or it did not run. A statement below a changed one has no key until a run gives it one: it is marked with the binding it reads, and a run settles whether its value came out as it was. Too many marked is safe; too few is not.

Whether a run would read a result from the result cache is another fact, told beside the first. A statement quicker than the cache keeps stands and is not kept; a statement put back as it was written two runs ago does not stand, since the last output is of another statement, and may be kept.
