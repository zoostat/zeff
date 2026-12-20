//! The room a project's cache takes on disk (Engine and Project Specification, section 8.3,
//! point 7; open decision #422): the copies of the import cache and the entries and tables
//! of the result cache are counted together against one limit, and where they pass it, those
//! no run has used for the longest time are removed first.
//!
//! What a run used, it used last: nothing the run at hand took from the cache or put there
//! is removed, so a project whose one script needs more than the limit keeps what that
//! script needs and runs as fast the next time. The cache then stands over its limit by what
//! one run uses, and by no more.
//!
//! "Used" is counted in runs and not by the clock, which a run may not have. Looking after
//! the cache must cost a run next to nothing, however much the cache holds, so a run does
//! not count the cache: it writes the list of what it used (`.zeff/cache/uses/<run>.json`)
//! and adds what it put there to a running total (`.zeff/cache/room.json`). Only when that
//! total passes the limit, and at every [`EVERY`]th run, is the cache counted file by file.
//! If it is then over its limit it is brought down to nine tenths of it, so that room is
//! not made again at the very next run, and the lists of uses are written as one.
//!
//! These are working files like the cache they describe: they can be removed at any time,
//! and nothing rests on them but when and in which order room is made. A cache that
//! something other than a run filled is over its limit until the next count finds it.

use crate::fs::FileSystem;
use crate::hashes::{ensure_folder, whole};
use crate::schemas::{Fields, Json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use zeff_diagnostics::json_string;

/// The room a project's cache may take where its `zeff.toml` does not say: 10 GB.
pub const ROOM: u64 = 10_000_000_000;

/// The most items a cache holds, whatever their size: results of a few bytes each would
/// else be kept in their hundreds of thousands before they filled the room, and a folder of
/// that many files is slow to count and to open.
pub const ITEMS: u64 = 50_000;

/// The cache is counted file by file at every run whose number this divides, whether or not
/// the running total has passed the limit, so that the total never strays for long.
pub const EVERY: u64 = 64;

/// The room the cache of a project may take: `cache = "<size>"` under `[project]` in its
/// `zeff.toml`, and [`ROOM`] without it.
pub fn room_of(manifest: &crate::manifest::Manifest) -> u64 {
    manifest
        .cache
        .as_deref()
        .and_then(crate::budget::parse_size)
        .unwrap_or(ROOM)
}

/// The folder of the cache, under the project; the file of the running total; and the
/// folder of the lists of uses.
const CACHE: &str = ".zeff/cache";
pub const ROOM_FILE: &str = ".zeff/cache/room.json";
pub const USES_FOLDER: &str = ".zeff/cache/uses";

/// The folders of the cache whose files are counted and removed, from the cache's folder: an
/// item is a name in one of them without its ending, and its files are the Arrow file and
/// the small file of that name, or for an entry of the result cache the one file.
const FOLDERS: [&str; 3] = ["imports", "results", "results/tables"];

/// The endings of an item's files, the small file first: it is removed first, so that an
/// Arrow file is never left beside a small file that describes another.
const ENDINGS: [&str; 2] = [".json", ".arrow"];

/// What the cache holds, as the running total has it: the number of the last run that
/// looked after the cache, and the bytes and the items, which are never less than what was
/// there when a run last wrote them unless something else removed files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Room {
    run: u64,
    bytes: u64,
    items: u64,
}

/// The limits a cache is held to.
#[derive(Debug, Clone, Copy)]
struct Limits {
    bytes: u64,
    items: u64,
}

/// What a run did with the cache: the items it took from it or put into it, and among them
/// those it put, each as `imports/<name>`, `results/<key>` or `results/tables/<hash>`.
#[derive(Debug, Default)]
pub struct Used {
    pub used: BTreeSet<String>,
    pub put: BTreeSet<String>,
}

/// The name of an item of the import cache or of the result cache, from the name of one of
/// its files in `folder`.
fn item_of(folder: &str, file: &str) -> Option<String> {
    ENDINGS
        .iter()
        .find_map(|ending| file.strip_suffix(ending))
        .filter(|stem| !stem.is_empty())
        .map(|stem| format!("{folder}/{stem}"))
}

/// The bytes the files of an item take.
fn size_of(fs: &dyn FileSystem, cache: &Path, item: &str) -> u64 {
    ENDINGS
        .iter()
        .filter_map(|ending| fs.metadata(&cache.join(format!("{item}{ending}"))).ok())
        .fold(0, |sum, info| sum.saturating_add(info.size))
}

fn uses_file(root: &Path, run: u64) -> PathBuf {
    root.join(USES_FOLDER).join(format!("{run}.json"))
}

/// Look after the cache of the project at `root` at the end of a run: note what the run
/// used, and where the cache takes more than `limit` bytes, remove the items used longest
/// ago, never one the run used, until it fits or none is left to remove. The items removed,
/// in the order removed. Whatever fails is passed over: the cache is never needed for a
/// right answer, and a file that could not be removed is counted again by a later run.
pub fn tidy(fs: &dyn FileSystem, root: &Path, run: &Used, limit: u64) -> Vec<String> {
    let limits = Limits {
        bytes: limit,
        items: ITEMS,
    };
    tidy_within(fs, root, run, limits)
}

fn tidy_within(fs: &dyn FileSystem, root: &Path, of_run: &Used, limits: Limits) -> Vec<String> {
    let cache = root.join(CACHE);
    let known = fs
        .read_to_string(&root.join(ROOM_FILE))
        .ok()
        .and_then(|text| parse_room(&text));
    let fits = |room: &Room| room.bytes <= limits.bytes && room.items <= limits.items;
    if of_run.used.is_empty() {
        // A run that used nothing leaves a project without a cache as it is, and a cache
        // that had room as it was.
        let nothing_to_do = match &known {
            Some(room) => fits(room),
            None => !fs.is_dir(&cache),
        };
        if nothing_to_do {
            return Vec::new();
        }
    }
    // The number of this run: one more than the last, which the lists of uses tell where
    // the total is lost, so that what was used before stays older than what is used now.
    let run = match &known {
        Some(room) => room.run,
        None => fs
            .list(&root.join(USES_FOLDER))
            .unwrap_or_default()
            .iter()
            .filter_map(|name| name.strip_suffix(".json")?.parse::<u64>().ok())
            .max()
            .unwrap_or(0),
    }
    .saturating_add(1);
    if !of_run.used.is_empty() && ensure_folder(fs, root, USES_FOLDER).is_ok() {
        let uses = of_run.used.iter().map(|item| (item.clone(), run)).collect();
        let _ = fs.replace(&uses_file(root, run), write_uses(&uses).as_bytes());
    }
    // The running total: what was there, and what this run put there. An item written over
    // is counted twice, which brings the next count forward and does no other harm.
    let total = known.map(|room| Room {
        run,
        bytes: of_run.put.iter().fold(room.bytes, |sum, item| {
            sum.saturating_add(size_of(fs, &cache, item))
        }),
        items: room.items.saturating_add(of_run.put.len() as u64),
    });
    let (room, removed) = match total {
        Some(room) if fits(&room) && run % EVERY != 0 => (room, Vec::new()),
        _ => count(fs, root, run, &of_run.used, limits),
    };
    if ensure_folder(fs, root, CACHE).is_ok() {
        let _ = fs.replace(&root.join(ROOM_FILE), write_room(&room).as_bytes());
    }
    removed
}

/// Count the cache file by file, make room where it is over its limits, and write the lists
/// of uses as one. What the cache then holds, and the items removed in the order removed.
fn count(
    fs: &dyn FileSystem,
    root: &Path,
    run: u64,
    used: &BTreeSet<String>,
    limits: Limits,
) -> (Room, Vec<String>) {
    let cache = root.join(CACHE);
    // Every item on disk with its size, the files of one item added up.
    let mut sizes: BTreeMap<String, u64> = BTreeMap::new();
    for folder in FOLDERS {
        let path = cache.join(folder);
        for name in fs.list(&path).unwrap_or_default() {
            let Some(item) = item_of(folder, &name) else {
                continue;
            };
            let file = path.join(&name);
            if !fs.is_file(&file) {
                continue;
            }
            let size = fs.metadata(&file).map_or(0, |info| info.size);
            let sum = sizes.entry(item).or_insert(0);
            *sum = sum.saturating_add(size);
        }
    }
    // The last use of each item: the latest that any list tells of. An item no list knows
    // was used before every run a list knows of.
    let lists_folder = root.join(USES_FOLDER);
    let lists = fs.list(&lists_folder).unwrap_or_default();
    let mut last: BTreeMap<String, u64> = BTreeMap::new();
    for name in &lists {
        let uses = fs
            .read_to_string(&lists_folder.join(name))
            .ok()
            .and_then(|text| parse_uses(&text))
            .unwrap_or_default();
        for (item, at) in uses {
            let latest = last.entry(item).or_insert(0);
            *latest = (*latest).max(at);
        }
    }
    for item in used {
        last.insert(item.clone(), run);
    }
    let mut bytes = sizes
        .values()
        .fold(0u64, |sum, size| sum.saturating_add(*size));
    let mut items = sizes.len() as u64;
    let mut removed = Vec::new();
    if bytes > limits.bytes || items > limits.items {
        // Down to nine tenths, the least recently used first, and among those of one run
        // the first by name, so that two machines with the same cache remove the same.
        let enough = Limits {
            bytes: limits.bytes - limits.bytes / 10,
            items: limits.items - limits.items / 10,
        };
        let mut order: Vec<(u64, &String)> = sizes
            .keys()
            .filter(|item| !used.contains(*item))
            .map(|item| (last.get(item).copied().unwrap_or(0), item))
            .collect();
        order.sort();
        for (_, item) in order {
            if bytes <= enough.bytes && items <= enough.items {
                break;
            }
            let mut gone = true;
            for ending in ENDINGS {
                let file = cache.join(format!("{item}{ending}"));
                if fs.is_file(&file) && fs.remove_file(&file).is_err() {
                    gone = false;
                }
            }
            if gone {
                bytes = bytes.saturating_sub(sizes[item]);
                items -= 1;
                removed.push(item.clone());
            }
        }
    }
    // One list in place of all: each item that is left and was ever known to be used.
    let went: BTreeSet<&String> = removed.iter().collect();
    last.retain(|item, _| sizes.contains_key(item) && !went.contains(item));
    let one = format!("{run}.json");
    let written = last.is_empty()
        || (ensure_folder(fs, root, USES_FOLDER).is_ok()
            && fs
                .replace(&uses_file(root, run), write_uses(&last).as_bytes())
                .is_ok());
    if written {
        for name in lists.iter().filter(|name| **name != one) {
            let _ = fs.remove_file(&lists_folder.join(name));
        }
    }
    (Room { run, bytes, items }, removed)
}

fn write_room(room: &Room) -> String {
    format!(
        "{{\"version\": 1, \"run\": {}, \"bytes\": {}, \"items\": {}}}\n",
        room.run, room.bytes, room.items
    )
}

/// A count a working file holds: a whole number that is not negative.
fn count_in(value: Option<&Json>) -> Option<u64> {
    u64::try_from(whole(value?)?).ok()
}

fn parse_room(text: &str) -> Option<Room> {
    let value = Json::parse(text)?;
    let object = value.object()?;
    if whole(object.field("version")?)? != 1 {
        return None;
    }
    Some(Room {
        run: count_in(object.field("run"))?,
        bytes: count_in(object.field("bytes"))?,
        items: count_in(object.field("items"))?,
    })
}

fn write_uses(uses: &BTreeMap<String, u64>) -> String {
    let mut out = String::from("{\n  \"version\": 1,\n  \"used\": [");
    for (i, (item, run)) in uses.iter().enumerate() {
        out.push_str(if i == 0 { "\n" } else { ",\n" });
        out.push_str(&format!(
            "    {{\"item\": {}, \"run\": {run}}}",
            json_string(item)
        ));
    }
    out.push_str(if uses.is_empty() {
        "]\n}\n"
    } else {
        "\n  ]\n}\n"
    });
    out
}

fn parse_uses(text: &str) -> Option<BTreeMap<String, u64>> {
    let value = Json::parse(text)?;
    let object = value.object()?;
    if whole(object.field("version")?)? != 1 {
        return None;
    }
    let mut uses = BTreeMap::new();
    for item in object.field("used")?.array()? {
        let fields = item.object()?;
        uses.insert(
            fields.field("item")?.string()?.to_string(),
            count_in(fields.field("run"))?,
        );
    }
    Some(uses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fs::MemoryFileSystem;

    const ROOT: &str = "/p";

    /// A cache with a copy of 100 bytes, two tables of 300 and 200, and an entry of 50.
    fn a_cache() -> MemoryFileSystem {
        let fs = MemoryFileSystem::new();
        fs.add_file("/p/.zeff/cache/imports/aa.arrow", vec![0; 90]);
        fs.add_file("/p/.zeff/cache/imports/aa.json", vec![0; 10]);
        fs.add_file("/p/.zeff/cache/results/kk.json", vec![0; 50]);
        fs.add_file("/p/.zeff/cache/results/tables/t1.arrow", vec![0; 290]);
        fs.add_file("/p/.zeff/cache/results/tables/t1.json", vec![0; 10]);
        fs.add_file("/p/.zeff/cache/results/tables/t2.arrow", vec![0; 190]);
        fs.add_file("/p/.zeff/cache/results/tables/t2.json", vec![0; 10]);
        fs
    }

    /// A run that took `items` from the cache and put none there.
    fn took(items: &[&str]) -> Used {
        Used {
            used: items.iter().map(|item| item.to_string()).collect(),
            put: BTreeSet::new(),
        }
    }

    fn tidied(fs: &MemoryFileSystem, run: &Used, bytes: u64) -> Vec<String> {
        tidy(fs, Path::new(ROOT), run, bytes)
    }

    fn names(fs: &MemoryFileSystem, folder: &str) -> Vec<String> {
        let mut names = fs
            .list(Path::new(&format!("/p/.zeff/cache/{folder}")))
            .unwrap_or_default();
        names.retain(|name| name.contains('.'));
        names.sort();
        names
    }

    fn room(fs: &MemoryFileSystem) -> Option<Room> {
        parse_room(
            &fs.read_to_string(Path::new("/p/.zeff/cache/room.json"))
                .ok()?,
        )
    }

    fn uses(fs: &MemoryFileSystem, run: u64) -> Option<BTreeMap<String, u64>> {
        parse_uses(&fs.read_to_string(&uses_file(Path::new(ROOT), run)).ok()?)
    }

    #[test]
    fn a_cache_within_its_limit_is_left_and_each_run_writes_what_it_used() {
        let fs = a_cache();
        // The first run finds no total, and counts: 650 bytes in four items.
        assert!(tidied(&fs, &took(&["imports/aa"]), 650).is_empty());
        let counted = Room {
            run: 1,
            bytes: 650,
            items: 4,
        };
        assert_eq!(room(&fs), Some(counted));
        assert_eq!(
            uses(&fs, 1),
            Some(BTreeMap::from([("imports/aa".to_string(), 1)]))
        );
        // The second writes its own list and adds what it put, 60 bytes in one item, to
        // the total without counting anything.
        fs.add_file("/p/.zeff/cache/results/new.json", vec![0; 60]);
        fs.add_file("/p/.zeff/cache/results/unseen.json", vec![0; 5]);
        let second = Used {
            used: ["results/new", "results/tables/t1"]
                .map(str::to_string)
                .into(),
            put: ["results/new".to_string()].into(),
        };
        assert!(tidied(&fs, &second, 1000).is_empty());
        assert_eq!(
            room(&fs),
            Some(Room {
                run: 2,
                bytes: 710,
                items: 5
            })
        );
        assert_eq!(names(&fs, "uses"), ["1.json", "2.json"]);
        assert_eq!(uses(&fs, 2).map(|uses| uses.len()), Some(2));
        // A run that used nothing, of a cache that has room, writes nothing.
        assert!(tidied(&fs, &took(&[]), 1000).is_empty());
        assert_eq!(room(&fs).map(|room| room.run), Some(2));
        // What is written reads back as it was, and a file of another version is no file.
        assert_eq!(parse_room(&write_room(&counted)), Some(counted));
        assert_eq!(
            parse_room("{\"version\": 2, \"run\": 1, \"bytes\": 1, \"items\": 1}"),
            None
        );
        assert_eq!(
            parse_room("{\"version\": 1, \"run\": -1, \"bytes\": 1, \"items\": 1}"),
            None
        );
        assert_eq!(parse_uses("{\"version\": 2, \"used\": []}"), None);
        assert_eq!(
            parse_uses(&write_uses(&BTreeMap::new())),
            Some(BTreeMap::new())
        );
    }

    #[test]
    fn the_least_recently_used_go_first_down_to_nine_tenths_of_the_limit() {
        let fs = a_cache();
        // Three runs: the first used everything but the entry, the second one table, the
        // third the copy.
        tidied(
            &fs,
            &took(&["imports/aa", "results/tables/t1", "results/tables/t2"]),
            10_000,
        );
        tidied(&fs, &took(&["results/tables/t2"]), 10_000);
        tidied(&fs, &took(&["imports/aa"]), 10_000);
        assert_eq!(names(&fs, "uses"), ["1.json", "2.json", "3.json"]);
        // 650 bytes are held. A limit of 650 is kept, and nothing goes.
        assert!(tidied(&fs, &took(&[]), 650).is_empty());
        // Under 649 the cache is brought to 585 or less: the entry no run used goes, which
        // leaves 600, and then the table of the first run, which leaves 300.
        assert_eq!(
            tidied(&fs, &took(&[]), 649),
            ["results/kk", "results/tables/t1"]
        );
        assert!(names(&fs, "results").is_empty());
        assert_eq!(names(&fs, "results/tables"), ["t2.arrow", "t2.json"]);
        assert_eq!(
            room(&fs),
            Some(Room {
                run: 4,
                bytes: 300,
                items: 2
            })
        );
        // The lists of uses are one, of what is left, each with its last use.
        assert_eq!(names(&fs, "uses"), ["4.json"]);
        assert_eq!(
            uses(&fs, 4),
            Some(BTreeMap::from([
                ("imports/aa".to_string(), 3),
                ("results/tables/t2".to_string(), 2)
            ]))
        );
        // Under 200 the table of the second run goes, and the copy, used last, stays.
        assert_eq!(tidied(&fs, &took(&[]), 200), ["results/tables/t2"]);
        assert_eq!(names(&fs, "imports"), ["aa.arrow", "aa.json"]);
        assert_eq!(uses(&fs, 5).map(|uses| uses.len()), Some(1));
    }

    #[test]
    fn what_the_run_used_is_never_removed_and_equal_uses_go_by_name() {
        let fs = a_cache();
        // Everything is as old as everything else: the order is that of the names.
        let removed = tidied(&fs, &took(&["results/tables/t1"]), 0);
        assert_eq!(removed, ["imports/aa", "results/kk", "results/tables/t2"]);
        // The table the run used stands, though the cache is over its limit, and the next
        // run that uses nothing counts again and finds nothing more to remove but it.
        assert_eq!(names(&fs, "results/tables"), ["t1.arrow", "t1.json"]);
        assert_eq!(
            room(&fs).map(|room| (room.bytes, room.items)),
            Some((300, 1))
        );
        assert_eq!(tidied(&fs, &took(&[]), 0), ["results/tables/t1"]);
        assert_eq!(room(&fs).map(|room| (room.bytes, room.items)), Some((0, 0)));
        assert!(names(&fs, "uses").is_empty());
    }

    #[test]
    fn files_that_are_no_item_are_neither_counted_nor_removed() {
        let fs = a_cache();
        fs.add_file("/p/.zeff/cache/hashes.json", vec![0; 1000]);
        fs.add_file("/p/.zeff/cache/imports/aa.arrow.77.part", vec![0; 1000]);
        fs.add_file("/p/.zeff/cache/imports/.json", vec![0; 1000]);
        // 650 bytes of items: within 650, so nothing goes.
        assert!(tidied(&fs, &took(&["imports/aa"]), 650).is_empty());
        assert_eq!(
            room(&fs).map(|room| (room.bytes, room.items)),
            Some((650, 4))
        );
        assert_eq!(tidied(&fs, &took(&[]), 0).len(), 4);
        assert!(fs.is_file(Path::new("/p/.zeff/cache/hashes.json")));
        assert!(fs.is_file(Path::new("/p/.zeff/cache/imports/aa.arrow.77.part")));
        assert!(fs.is_file(Path::new("/p/.zeff/cache/imports/.json")));
        // A project with no cache at all is left as it is by a run that used nothing.
        let empty = MemoryFileSystem::new();
        empty.add_dir("/q");
        assert!(tidy(&empty, Path::new("/q"), &took(&[]), 0).is_empty());
        assert!(!empty.is_dir(Path::new("/q/.zeff")));
    }

    #[test]
    fn what_was_put_behind_the_total_is_found_at_the_next_count() {
        let fs = a_cache();
        assert!(tidied(&fs, &took(&["imports/aa"]), 1000).is_empty());
        // 600 bytes that no run tells of: the total still says 650.
        fs.add_file("/p/.zeff/cache/results/tables/big.arrow", vec![0; 600]);
        let mut removed = Vec::new();
        for run in 2..=EVERY {
            assert!(removed.is_empty(), "nothing goes before run {run}");
            assert_eq!(room(&fs).map(|room| room.bytes), Some(650));
            removed = tidied(&fs, &took(&["imports/aa"]), 1000);
        }
        // The count of that run finds 1,250 bytes, and brings them to 900 or less.
        assert_eq!(room(&fs).map(|room| room.run), Some(EVERY));
        assert_eq!(removed, ["results/kk", "results/tables/big"]);
        assert_eq!(room(&fs).map(|room| room.bytes), Some(600));
        assert_eq!(names(&fs, "uses"), [format!("{EVERY}.json")]);
        // A total that cannot be read is no total, and the cache is counted.
        fs.add_file("/p/.zeff/cache/room.json", "{");
        assert!(tidied(&fs, &took(&[]), 1000).is_empty());
        assert_eq!(
            room(&fs).map(|room| (room.run, room.bytes)),
            Some((EVERY + 1, 600))
        );
        assert_eq!(names(&fs, "uses"), [format!("{}.json", EVERY + 1)]);
    }

    #[test]
    fn a_cache_of_too_many_items_loses_the_oldest_whatever_their_size() {
        let fs = a_cache();
        let few = |items| Limits {
            bytes: 10_000,
            items,
        };
        let root = Path::new(ROOT);
        assert!(tidy_within(&fs, root, &took(&["results/tables/t2"]), few(4)).is_empty());
        // Ten more entries, put by one run: fourteen items against a limit of ten. The
        // run's own stay, and the rest go, the oldest first.
        let mut second = Used::default();
        for i in 0..10 {
            fs.add_file(format!("/p/.zeff/cache/results/n{i}.json"), vec![0; 1]);
            second.used.insert(format!("results/n{i}"));
            second.put.insert(format!("results/n{i}"));
        }
        assert_eq!(
            tidy_within(&fs, root, &second, few(10)),
            [
                "imports/aa",
                "results/kk",
                "results/tables/t1",
                "results/tables/t2"
            ]
        );
        assert_eq!(room(&fs).map(|room| room.items), Some(10));
        // Ten items against a limit of ten are within it: a count removes none of them.
        fs.remove_file(Path::new("/p/.zeff/cache/room.json"))
            .unwrap();
        assert!(tidy_within(&fs, root, &took(&[]), few(10)).is_empty());
        assert_eq!(room(&fs).map(|room| room.items), Some(10));
        // Two more that no run tells of, found by a count: twelve against ten are brought
        // to nine, the three oldest going, which are those no list of uses knows.
        fs.add_file("/p/.zeff/cache/results/a1.json", vec![0; 1]);
        fs.add_file("/p/.zeff/cache/results/a2.json", vec![0; 1]);
        fs.remove_file(Path::new("/p/.zeff/cache/room.json"))
            .unwrap();
        assert_eq!(
            tidy_within(&fs, root, &took(&[]), few(10)),
            ["results/a1", "results/a2", "results/n0"]
        );
        assert_eq!(room(&fs).map(|room| room.items), Some(9));
    }
}
