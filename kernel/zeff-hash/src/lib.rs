//! Content hashing (Engine and Project Specification, section 8.3, point 10, and section 8.7,
//! "Hashing"): every input file, cached copy, output file and fetched response is hashed with
//! BLAKE3, and the hash is stored with the algorithm's name, so a record stays readable if the
//! algorithm ever changes. Until the run record exists (0.11.0) the hash of an imported file is
//! kept in the `source` metadata of its columns.

use blake3::hazmat::{
    ChainingValue, HasherExt, Mode, merge_subtrees_non_root, merge_subtrees_root,
};

/// The algorithm's name, as stored beside every hash.
pub const ALGORITHM: &str = "blake3";

/// A block: 1,024 of BLAKE3's chunks of 1,024 bytes, which is a whole subtree of its tree
/// wherever a multiple of the block's length begins it. The blocks of a long input are
/// hashed apart, on every core where there are several, and their values joined as the tree
/// joins them, so that the hash is the one BLAKE3 gives of the bytes in one piece.
const BLOCK: usize = 1 << 20;

/// The fewest whole blocks at hand for which the work is shared among the cores. Below it
/// the time to start the threads is no smaller than the time saved.
const SHARED_FROM: usize = 8;

/// The BLAKE3 hash of `bytes` as 64 lowercase hexadecimal digits.
pub fn hash_hex(bytes: &[u8]) -> String {
    if bytes.len() <= BLOCK {
        return blake3::hash(bytes).to_hex().to_string();
    }
    let mut hasher = Hasher::new();
    hasher.update(bytes);
    hasher.finish_hex()
}

/// The cores the blocks of a long input are shared among: every core of the machine, and one
/// where a program has no threads, as in a browser. The hash does not depend on it.
fn cores() -> usize {
    #[cfg(not(target_family = "wasm"))]
    {
        static CORES: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
        *CORES.get_or_init(|| std::thread::available_parallelism().map_or(1, |n| n.get()))
    }
    #[cfg(target_family = "wasm")]
    {
        1
    }
}

/// The value of the subtree that the block numbered `index` is: `bytes` are the block, or
/// the last bytes of the input where they are fewer.
fn value_of_block(index: u64, bytes: &[u8]) -> ChainingValue {
    let mut hasher = blake3::Hasher::new();
    hasher.set_input_offset(index * BLOCK as u64);
    hasher.update(bytes);
    hasher.finalize_non_root()
}

/// The values of the whole blocks of `bytes`, the first of which is numbered `first`, in
/// their order. On `cores` cores each takes the next block not yet taken, so that a slow
/// core holds back none of the others.
fn values_of_blocks(first: u64, bytes: &[u8], cores: usize) -> Vec<ChainingValue> {
    let count = bytes.len() / BLOCK;
    let block = |k: usize| value_of_block(first + k as u64, &bytes[k * BLOCK..(k + 1) * BLOCK]);
    if cores < 2 || count < SHARED_FROM {
        return (0..count).map(block).collect();
    }
    values_shared(count, cores, &block)
}

/// A program with no threads hashes its blocks in turn, and holds none of the code that
/// shares them out.
#[cfg(target_family = "wasm")]
fn values_shared(
    count: usize,
    _cores: usize,
    block: &(dyn Fn(usize) -> ChainingValue + Sync),
) -> Vec<ChainingValue> {
    (0..count).map(block).collect()
}

/// The values of `count` blocks, each given by `block`, worked out on `cores` cores.
#[cfg(not(target_family = "wasm"))]
fn values_shared(
    count: usize,
    cores: usize,
    block: &(dyn Fn(usize) -> ChainingValue + Sync),
) -> Vec<ChainingValue> {
    // Each worker, and this thread with them, takes the next block not yet taken.
    let next = std::sync::atomic::AtomicUsize::new(0);
    let work = || {
        let mut done = Vec::new();
        loop {
            let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if k >= count {
                return done;
            }
            done.push((k, block(k)));
        }
    };
    let mut values: Vec<Option<ChainingValue>> = vec![None; count];
    std::thread::scope(|scope| {
        // A thread the machine will not start is done without.
        let workers: Vec<_> = (1..cores.min(count))
            .filter_map(|_| std::thread::Builder::new().spawn_scoped(scope, work).ok())
            .collect();
        for (k, value) in work() {
            values[k] = Some(value);
        }
        for worker in workers {
            for (k, value) in worker.join().unwrap_or_default() {
                values[k] = Some(value);
            }
        }
    });
    // A block a worker took and did not finish is done here, so that the hash is right
    // whatever became of a thread.
    values
        .into_iter()
        .enumerate()
        .map(|(k, value)| value.unwrap_or_else(|| block(k)))
        .collect()
}

/// A hash taken as the bytes pass, for a file that is written or read in parts and never
/// held whole: the same hash as [`hash_hex`] of all the bytes, however they are divided.
/// Bytes given many blocks at a time are hashed on every core.
pub struct Hasher {
    /// The values of the subtrees finished so far, as BLAKE3's tree stacks them: one for
    /// each 1 in the binary form of `blocks`, the largest subtree first.
    stack: Vec<ChainingValue>,
    /// The whole blocks finished.
    blocks: u64,
    /// The bytes given that are in no finished block: at most one block of them, and at
    /// least one byte once anything was given, since the last block of an input is hashed
    /// as its end and not as a block among others.
    pending: Vec<u8>,
    cores: usize,
}

impl Default for Hasher {
    fn default() -> Hasher {
        Hasher::new()
    }
}

impl Hasher {
    pub fn new() -> Hasher {
        Hasher::on(cores())
    }

    /// A hasher that shares its blocks among `cores` cores, whatever the machine has.
    fn on(cores: usize) -> Hasher {
        Hasher {
            stack: Vec::new(),
            blocks: 0,
            pending: Vec::new(),
            cores,
        }
    }

    /// Stack the value of the next whole block, joining the subtrees it completes.
    fn push(&mut self, mut value: ChainingValue) {
        self.blocks += 1;
        let mut count = self.blocks;
        while count & 1 == 0 {
            let left = self.stack.pop().expect("a subtree for each 1 of the count");
            value = merge_subtrees_non_root(&left, &value, Mode::Hash);
            count >>= 1;
        }
        self.stack.push(value);
    }

    /// The next bytes.
    pub fn update(&mut self, mut bytes: &[u8]) {
        if !self.pending.is_empty() || bytes.len() <= BLOCK {
            let room = BLOCK - self.pending.len();
            let (head, rest) = bytes.split_at(room.min(bytes.len()));
            self.pending.extend_from_slice(head);
            bytes = rest;
            if bytes.is_empty() {
                return;
            }
            // More follows the block that is pending, so it is a block among others.
            let value = value_of_block(self.blocks, &self.pending);
            self.pending.clear();
            self.push(value);
        }
        // Every whole block but the last byte's own, which may be the end of the input.
        let whole = (bytes.len() - 1) / BLOCK * BLOCK;
        let (blocks, rest) = bytes.split_at(whole);
        for value in values_of_blocks(self.blocks, blocks, self.cores) {
            self.push(value);
        }
        self.pending.extend_from_slice(rest);
    }

    /// The hash of every byte given, as 64 lowercase hexadecimal digits.
    pub fn finish_hex(&self) -> String {
        let Some((first, above)) = self.stack.split_first() else {
            return blake3::hash(&self.pending).to_hex().to_string();
        };
        let mut value = value_of_block(self.blocks, &self.pending);
        for left in above.iter().rev() {
            value = merge_subtrees_non_root(left, &value, Mode::Hash);
        }
        merge_subtrees_root(first, &value, Mode::Hash)
            .to_hex()
            .to_string()
    }
}

/// The hash with its algorithm's name, `blake3:<64 hex digits>`, as the run record will store it.
pub fn labelled(bytes: &[u8]) -> String {
    format!("{ALGORITHM}:{}", hash_hex(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_vectors_of_the_blake3_specification() {
        // The empty input and the one-byte input of the official test vectors.
        assert_eq!(
            hash_hex(b""),
            "af1349b9f5f9a1a6a0404dea36dcc9499bcb25c9adc112b7cc9a93cae41f3262"
        );
        assert_eq!(
            hash_hex(&[0u8]),
            "2d3adedff11b61f14c886e35afa036736dcd87a74d27b5c1510225d0f592e213"
        );
        assert_eq!(labelled(b"").len(), "blake3:".len() + 64);
        assert!(labelled(b"abc").starts_with("blake3:"));
        assert_ne!(hash_hex(b"abc"), hash_hex(b"abd"));
    }

    #[test]
    fn a_hash_taken_in_parts_is_the_hash_of_the_whole() {
        // Longer than one block of the algorithm, and cut at every kind of place.
        let bytes: Vec<u8> = (0..200_000u32).map(|i| (i * 31 % 251) as u8).collect();
        for parts in [1usize, 2, 3, 1_000, 1_024, 65_536, 199_999] {
            let mut hasher = Hasher::new();
            for part in bytes.chunks(parts) {
                hasher.update(part);
            }
            assert_eq!(hasher.finish_hex(), hash_hex(&bytes), "parts of {parts}");
        }
        assert_eq!(Hasher::new().finish_hex(), hash_hex(b""));
    }

    /// Bytes that repeat at no length that matters here.
    fn bytes_of(length: usize) -> Vec<u8> {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        (0..length)
            .map(|_| {
                state = state
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                (state >> 56) as u8
            })
            .collect()
    }

    #[test]
    fn a_long_input_hashed_in_blocks_has_the_hash_of_the_library() {
        // Every length about the block and its multiples, on one core and on several, whole
        // and in parts that fall at, before and after the ends of blocks.
        let longest = 11 * BLOCK + 7;
        let bytes = bytes_of(longest);
        let mut lengths = vec![0, 1, 1_023, 1_024, 1_025, longest];
        for blocks in [1usize, 2, 3, 4, 7, 8, 9, 10] {
            for about in [-1_025i64, -1_024, -1, 0, 1, 1_024, 1_025] {
                lengths.push(((blocks * BLOCK) as i64 + about) as usize);
            }
        }
        for length in lengths {
            let bytes = &bytes[..length.min(longest)];
            let expected = blake3::hash(bytes).to_hex().to_string();
            assert_eq!(hash_hex(bytes), expected, "{length} bytes, whole");
            for cores in [1usize, 3] {
                let mut hasher = Hasher::on(cores);
                hasher.update(bytes);
                assert_eq!(
                    hasher.finish_hex(),
                    expected,
                    "{length} bytes, {cores} cores"
                );
                for parts in [BLOCK - 1, BLOCK, BLOCK + 1, 9 * BLOCK + 5, 700_001] {
                    let mut hasher = Hasher::on(cores);
                    for part in bytes.chunks(parts) {
                        hasher.update(part);
                    }
                    assert_eq!(
                        hasher.finish_hex(),
                        expected,
                        "{length} bytes in parts of {parts}, {cores} cores"
                    );
                }
            }
        }
    }

    #[test]
    fn an_empty_part_changes_nothing() {
        let bytes = bytes_of(3 * BLOCK);
        let mut hasher = Hasher::new();
        hasher.update(&[]);
        hasher.update(&bytes[..BLOCK]);
        hasher.update(&[]);
        hasher.update(&bytes[BLOCK..]);
        hasher.update(&[]);
        assert_eq!(
            hasher.finish_hex(),
            blake3::hash(&bytes).to_hex().to_string()
        );
    }
}
