//! The readers' file of a build (Engine and Project Specification, section 2.1, the
//! WebAssembly row; risk R4; release 0.11.0, step 19b).
//!
//! The engine built for the browser leaves the heavy readers of `import` out, and they are a
//! second WebAssembly file of the same build (the crate `zeff-readers`), which the host
//! fetches the first time a file of such a format is imported. This module names that file,
//! finishes it from the module the compiler wrote, and checks a file a host gives before the
//! host starts it. What the engine and the file say to each other is in
//! `zeff_columns::readers`.
//!
//! The file is named with the engine's version and with a digest of the mark of its readers,
//! so that two builds whose readers differ never share a name. It carries two marks, each in
//! a section of its own that a WebAssembly file may hold beside its code. The first is the
//! mark of its build, which the compiler put there. The second, added here at the file's very
//! end, is the BLAKE3 hash of every byte before it, so that a file cut short or changed on
//! its way is refused, and never started.
//!
//! The file is sent without two sections the compiler writes for tools and no browser reads:
//! the list of its internal names, which serves a debugger and was a seventh of the file, and
//! the note of the compilers that made it (open decision #481, point 1; release 0.12.0, step
//! 2). They are left out here, where the file is finished, so that every host that finishes
//! the file sends the same, however the module was built.

use zeff_columns::readers::{self, Host};

/// The section that holds the mark of the build: 32 hexadecimal digits.
const MARK_SECTION: &str = "zeff_readers_mark";

/// The section that ends the file: the BLAKE3 hash of the bytes before it, 64 digits.
const WHOLE_SECTION: &str = "zeff_readers_whole";

/// The sections a tool reads and no browser does, which the finished file is without.
const LEFT_OUT: [&str; 2] = ["name", "producers"];

/// A WebAssembly file begins with these eight bytes: its mark and its version.
const BEGINS: [u8; 8] = [0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];

/// The digest of this engine's readers: the first sixteen digits of their mark.
pub fn digest() -> String {
    readers::MARK[..16].to_string()
}

/// The name of the readers' file of this build, `zeff-readers-<version>-<digest>.wasm`: what
/// a build writes the file as, and what a build that keeps its readers apart asks for.
pub fn name() -> String {
    format!("zeff-readers-{}-{}.wasm", crate::VERSION, digest())
}

/// Whether the engine is still without its readers: never in a build that has them inside,
/// and not once the readers' file has been given.
pub fn waiting() -> bool {
    readers::waiting()
}

/// Why a file is not the readers' file of this engine, in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refused {
    /// The engine has its readers inside.
    Inside,
    /// The bytes are not a WebAssembly file, or one without the mark of a build.
    NotReaders,
    /// The file breaks off inside one of its parts, or lacks its last one.
    CutShort,
    /// The file's bytes are not those its last part vouches for.
    Damaged,
    /// The file is the readers' file of another build.
    AnotherBuild,
}

impl std::fmt::Display for Refused {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Refused::Inside => "this engine has its readers inside and takes no readers' file",
            Refused::NotReaders => "this is not a readers' file of Zeff",
            Refused::CutShort => "the readers' file is cut short",
            Refused::Damaged => {
                "the readers' file is damaged: its bytes are not those the build wrote"
            }
            Refused::AnotherBuild => {
                "the readers' file is of another build of Zeff: its readers are not those of this engine"
            }
        })
    }
}

/// A count as WebAssembly writes it: seven bits to a byte, the low ones first.
fn count_at(file: &[u8], at: &mut usize) -> Option<usize> {
    let mut value: u64 = 0;
    for shift in (0..35).step_by(7) {
        let byte = *file.get(*at)?;
        *at += 1;
        value |= u64::from(byte & 0x7f) << shift;
        if byte & 0x80 == 0 {
            return usize::try_from(value).ok();
        }
    }
    None
}

fn write_count(out: &mut Vec<u8>, mut value: usize) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// A named section of a WebAssembly file: where it begins in the file, and what it holds.
struct Named<'a> {
    begins: usize,
    name: &'a [u8],
    /// Where what it holds begins in the file.
    holds_at: usize,
    holds: &'a [u8],
}

/// The named sections of a WebAssembly file, in its order, and whether the last section of
/// the file is one of them.
fn named_sections(file: &[u8]) -> Result<(Vec<Named<'_>>, bool), Refused> {
    if !file.starts_with(&BEGINS) {
        return Err(Refused::NotReaders);
    }
    let mut at = BEGINS.len();
    let mut named = Vec::new();
    let mut last_is_named = false;
    while at < file.len() {
        let begins = at;
        let id = file[at];
        at += 1;
        let length = count_at(file, &mut at).ok_or(Refused::CutShort)?;
        let end = at
            .checked_add(length)
            .filter(|end| *end <= file.len())
            .ok_or(Refused::CutShort)?;
        last_is_named = id == 0;
        if id == 0 {
            let mut inside = at;
            let name_length = count_at(&file[..end], &mut inside).ok_or(Refused::CutShort)?;
            let name_end = inside
                .checked_add(name_length)
                .filter(|name_end| *name_end <= end)
                .ok_or(Refused::CutShort)?;
            named.push(Named {
                begins,
                name: &file[inside..name_end],
                holds_at: name_end,
                holds: &file[name_end..end],
            });
        }
        at = end;
    }
    Ok((named, last_is_named))
}

/// A named section, as the bytes a WebAssembly file holds it in.
fn section(name: &str, holds: &[u8]) -> Vec<u8> {
    let mut inside = Vec::new();
    write_count(&mut inside, name.len());
    inside.extend_from_slice(name.as_bytes());
    inside.extend_from_slice(holds);
    let mut section = vec![0u8];
    write_count(&mut section, inside.len());
    section.extend_from_slice(&inside);
    section
}

/// Whether a file is the readers' file of this engine, whole.
pub fn check(file: &[u8]) -> Result<(), Refused> {
    let (named, last_is_named) = named_sections(file)?;
    let mark = named
        .iter()
        .find(|section| section.name == MARK_SECTION.as_bytes())
        .ok_or(Refused::NotReaders)?;
    if mark.holds != readers::MARK.as_bytes() {
        return Err(Refused::AnotherBuild);
    }
    let whole = named
        .last()
        .filter(|section| last_is_named && section.name == WHOLE_SECTION.as_bytes())
        .ok_or(Refused::CutShort)?;
    if whole.holds != zeff_hash::hash_hex(&file[..whole.begins]).as_bytes() {
        return Err(Refused::Damaged);
    }
    Ok(())
}

/// The readers' file of this build, from the module the compiler wrote for it: the module,
/// which must carry this build's mark, with the section that vouches for its bytes at its
/// end. `mark` is the mark to hold it to, which is this build's own but in a test.
fn finished(module: &[u8], mark: &str) -> Result<Vec<u8>, Refused> {
    let (named, _) = named_sections(module)?;
    let held = named
        .iter()
        .find(|section| section.name == MARK_SECTION.as_bytes())
        .ok_or(Refused::NotReaders)?;
    if held.holds != mark.as_bytes() {
        return Err(Refused::AnotherBuild);
    }
    if named
        .iter()
        .any(|section| section.name == WHOLE_SECTION.as_bytes())
    {
        return Err(Refused::Damaged);
    }
    // The module without the sections that only a tool reads.
    let mut file = Vec::with_capacity(module.len());
    let mut kept_from = 0;
    for section in &named {
        if LEFT_OUT.iter().any(|name| section.name == name.as_bytes()) {
            file.extend_from_slice(&module[kept_from..section.begins]);
            kept_from = section.holds_at + section.holds.len();
        }
    }
    file.extend_from_slice(&module[kept_from..]);
    let whole = section(WHOLE_SECTION, zeff_hash::hash_hex(&file).as_bytes());
    file.extend_from_slice(&whole);
    Ok(file)
}

/// The readers' file of this build, from the module the compiler wrote for it (the crate
/// `zeff-readers`, built for WebAssembly from the same sources).
pub fn file(module: &[u8]) -> Result<Vec<u8>, Refused> {
    finished(module, readers::MARK)
}

/// The same module as the readers' file of another build: its mark is another, and its last
/// section vouches for the bytes as they then are. It is what a host that kept the file of an
/// older engine would give, and the tests of the browser's build give it to be refused.
pub fn file_of_another_build(module: &[u8]) -> Result<Vec<u8>, Refused> {
    let (named, _) = named_sections(module)?;
    let held = named
        .iter()
        .find(|section| section.name == MARK_SECTION.as_bytes())
        .ok_or(Refused::NotReaders)?;
    let (at, length) = (held.holds_at, held.holds.len());
    if length == 0 {
        return Err(Refused::NotReaders);
    }
    let mut other = module.to_vec();
    other[at] = if other[at] == b'0' { b'1' } else { b'0' };
    let mark = String::from_utf8_lossy(&other[at..at + length]).into_owned();
    finished(&other, &mark)
}

/// Take the readers' file. It is taken whole or refused, with the reason in plain words: an
/// engine that has its readers inside, bytes that are no readers' file, a file cut short or
/// damaged, or the file of another build. `host` is the way to the file once the host has
/// started it, which the engine asks from then on.
pub fn supply(file: &[u8], host: Host) -> Result<(), Refused> {
    if !cfg!(feature = "readers-apart") {
        return Err(Refused::Inside);
    }
    check(file)?;
    readers::connect(Some(host));
    Ok(())
}

/// Be without the readers' file again, as where a host could not start the file it gave.
pub fn forget() {
    readers::connect(None);
}

/// Whether a file of the project is one the readers' file reads, while the engine is still
/// without it. A host that is told so fetches the readers' file before a script asks for the
/// file. `path` is the file's path in the project and `bytes` what it holds.
pub fn wanted(path: &str, bytes: &[u8]) -> bool {
    waiting() && read_apart(path, bytes)
}

/// Whether `import` reads the file at `path` of a project through the readers' file, where
/// the build has one: a file of a format whose reader travels there, and not one of the two
/// folders the engine keeps for itself. No script imports from those folders, and the Arrow
/// files in them are the engine's own copies of frames, which the engine's own file reads in
/// every build (release 0.12.0, step 11). A project put back from its files gives the engine
/// many of them, and none is a reason to fetch the readers.
fn read_apart(path: &str, bytes: &[u8]) -> bool {
    let first = path
        .split(['/', '\\'])
        .find(|part| !part.is_empty() && *part != ".");
    if first.is_some_and(|part| crate::paths::engines_folder(part).is_some()) {
        return false;
    }
    zeff_data::reader::choose(path, None, bytes).is_ok_and(|chosen| chosen.reader.apart())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The smallest WebAssembly file that carries a mark: no code, and the named sections a
    /// compiler writes, the mark among them.
    fn module(mark: &str) -> Vec<u8> {
        let mut module = BEGINS.to_vec();
        // A section of another kind first, as a real file has them: a type section of nothing.
        module.extend_from_slice(&[1, 1, 0]);
        module.extend_from_slice(&section("target_features", b"some features"));
        module.extend_from_slice(&section("name", b"some names"));
        module.extend_from_slice(&section(MARK_SECTION, mark.as_bytes()));
        module.extend_from_slice(&section("producers", b"some compilers"));
        module
    }

    #[test]
    fn the_finished_file_is_without_the_names_and_the_compilers_note() {
        let module = module(readers::MARK);
        let file = file(&module).unwrap();
        assert_eq!(check(&file), Ok(()));
        let (named, last_is_named) = named_sections(&file).unwrap();
        let names: Vec<&[u8]> = named.iter().map(|section| section.name).collect();
        assert_eq!(
            names,
            [
                b"target_features".as_slice(),
                MARK_SECTION.as_bytes(),
                WHOLE_SECTION.as_bytes()
            ]
        );
        assert!(last_is_named);
        // Every other byte is the module's, in its order.
        let mut expected = BEGINS.to_vec();
        expected.extend_from_slice(&[1, 1, 0]);
        expected.extend_from_slice(&section("target_features", b"some features"));
        expected.extend_from_slice(&section(MARK_SECTION, readers::MARK.as_bytes()));
        assert_eq!(file[..expected.len()], expected[..]);
        assert_eq!(
            file.len(),
            expected.len() + section(WHOLE_SECTION, &[b'0'; 64]).len()
        );
        // A module that has neither is finished with every byte of its own.
        let mut plain = BEGINS.to_vec();
        plain.extend_from_slice(&section(MARK_SECTION, readers::MARK.as_bytes()));
        let finished = super::file(&plain).unwrap();
        assert_eq!(finished[..plain.len()], plain[..]);
        assert_eq!(check(&finished), Ok(()));
        // A section whose name only begins like one of the two is kept.
        let mut near = BEGINS.to_vec();
        near.extend_from_slice(&section("names", b"kept"));
        near.extend_from_slice(&section(MARK_SECTION, readers::MARK.as_bytes()));
        let finished = super::file(&near).unwrap();
        assert_eq!(finished[..near.len()], near[..]);
    }

    #[test]
    fn the_file_is_named_with_the_version_and_sixteen_digits_of_the_mark() {
        assert_eq!(readers::MARK.len(), 32);
        assert!(readers::MARK.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_eq!(
            name(),
            format!(
                "zeff-readers-{}-{}.wasm",
                crate::VERSION,
                &readers::MARK[..16]
            )
        );
    }

    #[test]
    fn a_file_is_taken_whole_or_refused_for_what_it_is() {
        let module = module(readers::MARK);
        let file = file(&module).unwrap();
        assert_eq!(check(&file), Ok(()));
        // The module as the compiler wrote it has not its last section yet.
        assert_eq!(check(&module), Err(Refused::CutShort));
        // Finished twice, it would vouch for itself twice.
        assert_eq!(super::file(&file), Err(Refused::Damaged));

        // Not a WebAssembly file, and one that is not the readers'.
        assert_eq!(check(b""), Err(Refused::NotReaders));
        assert_eq!(check(&[1, 2, 3]), Err(Refused::NotReaders));
        assert_eq!(check(b"PAR1 and more"), Err(Refused::NotReaders));
        assert_eq!(check(&BEGINS), Err(Refused::NotReaders));
        let mut plain = BEGINS.to_vec();
        plain.extend_from_slice(&section("name", b"x"));
        assert_eq!(check(&plain), Err(Refused::NotReaders));
        assert_eq!(super::file(&plain), Err(Refused::NotReaders));

        // Cut anywhere, it is refused, and by its mark alone it is never taken.
        for length in 0..file.len() {
            let refused = check(&file[..length]).unwrap_err();
            assert!(
                matches!(refused, Refused::CutShort | Refused::NotReaders),
                "cut to {length}: {refused:?}"
            );
        }
        // One byte changed anywhere, it is refused.
        for at in 0..file.len() {
            let mut changed = file.clone();
            changed[at] ^= 1;
            assert!(check(&changed).is_err(), "byte {at} changed");
        }
        // A byte of the code changed is a damaged file, and a mark changed another build.
        let mut changed = file.clone();
        changed[BEGINS.len() + 8] ^= 1;
        assert_eq!(check(&changed), Err(Refused::Damaged));

        // The file of another build: whole, and not this engine's.
        let other = file_of_another_build(&module).unwrap();
        assert_eq!(check(&other), Err(Refused::AnotherBuild));
        assert_eq!(other.len(), file.len());
        assert_eq!(
            super::file(&module_of_another_mark(&module)),
            Err(Refused::AnotherBuild)
        );
    }

    #[test]
    fn a_build_with_its_readers_inside_takes_no_file_and_never_waits() {
        if cfg!(feature = "readers-apart") {
            return;
        }
        assert!(!waiting());
        let file = file(&module(readers::MARK)).unwrap();
        fn none(_: &[u8], _: &[u8]) -> readers::Crossing {
            readers::Crossing::NoRoom
        }
        assert_eq!(supply(&file, none), Err(Refused::Inside));
        assert!(!wanted("data/w.parquet", b"PAR1"));
    }

    #[test]
    fn the_files_the_readers_read_are_told_from_the_engines_own() {
        let arrow = b"ARROW1\0\0";
        for (path, bytes, theirs) in [
            ("data/w.parquet", &b"PAR1"[..], true),
            ("data/w.arrow", arrow, true),
            // By its first bytes, whatever it is called, and by its name, whatever it holds.
            ("data/w.bin", arrow, true),
            ("data/stream.arrow", b"", true),
            ("output/own.arrow", arrow, true),
            ("./data/w.arrow", arrow, true),
            ("data/book.xlsx", b"PK\x03\x04", true),
            ("data/w.csv", b"x\n1\n", false),
            // The engine's own copies, and what Zemp keeps, in any case of the folder's name.
            (
                ".zeff/cache/imports/95bf187aaa4421343b71a96bb909f12d.arrow",
                arrow,
                false,
            ),
            (".zeff/cache/results/0a/t.arrow", arrow, false),
            ("./.zeff/cache/imports/a.arrow", arrow, false),
            (".ZEFF/cache/imports/a.arrow", arrow, false),
            (".zemp/views/a.parquet", b"PAR1", false),
            // A folder that only begins like the engine's is the project's own.
            (".zeffs/a.arrow", arrow, true),
            ("data/.zeff/a.arrow", arrow, true),
        ] {
            assert_eq!(read_apart(path, bytes), theirs, "{path}");
            assert_eq!(
                wanted(path, bytes),
                theirs && cfg!(feature = "readers-apart"),
                "{path}"
            );
        }
    }

    #[test]
    fn counts_are_written_and_read_as_webassembly_has_them() {
        for value in [0usize, 1, 127, 128, 300, 16_383, 16_384, 6_527_959] {
            let mut written = Vec::new();
            write_count(&mut written, value);
            let mut at = 0;
            assert_eq!(count_at(&written, &mut at), Some(value));
            assert_eq!(at, written.len());
        }
        assert_eq!(count_at(&[0x80], &mut 0), None);
        assert_eq!(
            count_at(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01], &mut 0),
            None
        );
    }

    /// The module with one digit of its mark changed and nothing added, for the test of refusals.
    fn module_of_another_mark(module: &[u8]) -> Vec<u8> {
        let at = module
            .windows(readers::MARK.len())
            .position(|window| window == readers::MARK.as_bytes())
            .expect("the module holds the mark");
        let mut other = module.to_vec();
        other[at] = if other[at] == b'0' { b'1' } else { b'0' };
        other
    }
}
