use super::dirty_blocks;
use super::oracle::{FFT_LENS, Lcg, RANDOM_CASES, SEED, check};

#[test]
fn same_length_edit_dirties_few_blocks() {
    assert_eq!(dirty_blocks(2048, 100000, 500, 500, 200000), 6..7);
}

#[test]
fn length_change_dirties_everything_after() {
    assert_eq!(dirty_blocks(2048, 50000, 0, 1000, 200000), 3..12);
}

#[test]
fn empty_edit_is_clean() {
    assert_eq!(dirty_blocks(2048, 70000, 0, 0, 200000), 0..0);
}

#[test]
fn edit_at_start_dirties_first_block_only() {
    assert_eq!(dirty_blocks(2048, 0, 10, 10, 200000), 0..1);
}

#[test]
fn small_fft_has_finer_blocks() {
    assert_eq!(dirty_blocks(64, 1000, 40, 40, 5000), 1..3);
}

#[test]
fn empty_audio_has_no_blocks() {
    assert_eq!(dirty_blocks(2048, 100, 10, 10, 0), 0..0);
    assert_eq!(dirty_blocks(2048, 10, 10, 10, 100), 0..0);
}

#[test]
fn tail_deletion_dirties_blocks_reaching_the_cut() {
    assert_eq!(dirty_blocks(2048, 190000, 1000, 0, 196000), 11..12);
}

#[test]
fn tail_deletion_past_last_whole_block_is_clean() {
    assert_eq!(dirty_blocks(2048, 199000, 1000, 0, 199000), 0..0);
}

/// Runs `RANDOM_CASES` (20,000) cases drawn from the fixed seed `SEED`: `fft_len` from a
/// list of 12 sizes, `frames_after` up to about 3,000,000, `start` up to past the end, and
/// edits of 0 or 1..=200,000 frames. At least a quarter are same-length edits, and some
/// have no edit at all.
#[test]
fn closed_form_matches_the_brute_force_on_random_cases() {
    let mut rng = Lcg(SEED);
    let (mut same_length, mut no_edit) = (0usize, 0usize);
    for _ in 0..RANDOM_CASES {
        let fft_len = FFT_LENS[rng.below(FFT_LENS.len() as u64) as usize];
        let frames_after = rng.below(3_000_001) as usize;
        let start = rng.below((frames_after + 10_001) as u64) as usize;
        let (removed, inserted) = match rng.below(8) {
            0 => (0, 0),
            1..=3 => {
                let n = rng.edit_len();
                (n, n)
            }
            4 => (0, rng.edit_len()),
            5 => (rng.edit_len(), 0),
            _ => (rng.edit_len(), rng.edit_len()),
        };
        same_length += usize::from(removed == inserted);
        no_edit += usize::from(removed == 0 && inserted == 0);
        check(fft_len, start, removed, inserted, frames_after);
    }
    assert!(same_length >= RANDOM_CASES / 4, "only {same_length} same-length cases");
    assert!(no_edit > 0, "no case without an edit");
}

/// Hand-picked edges, each compared with the brute force: `fft_len` 1 and 2 (hop 1), empty
/// and one-block documents, `frames_after` just below, at and above block boundaries,
/// `start` at 0, at a block's first and last frame, and past the end.
#[test]
fn closed_form_matches_the_brute_force_on_edge_cases() {
    for fft_len in [1, 2, 3, 16, 255, 256, 2048, 32768] {
        let hop = (fft_len / 2).max(1);
        let block = 16 * hop;

        let mut frames = vec![0, 1, 2, hop * 14, hop * 29, hop * 30];
        for k in [1, 2, 3, 7] {
            for d in [-2i64, -1, 0, 1] {
                frames.push((block as i64 * k + d).max(0) as usize);
            }
        }

        let mut edits = vec![(0, 0), (0, 1), (1, 0), (1, 1), (5, 5), (5, 7), (7, 5), (1, block), (block, block)];
        edits.push((block, 0));

        for frames_after in frames {
            let mut starts = vec![0, 1, frames_after, frames_after + 1, frames_after + 10_000];
            for b in 0..=8 {
                let base = block * b;
                starts.extend([base.saturating_sub(hop / 2), base.saturating_sub(1), base, base + block - 1]);
            }
            for &start in &starts {
                for &(removed, inserted) in &edits {
                    check(fft_len, start, removed, inserted, frames_after);
                }
            }
        }
    }
}

/// Maximum length: 3 hours at 192 kHz = 2,073,600,000 frames. The brute force loops over
/// every block, so this runs only a handful of calls.
#[test]
fn closed_form_matches_the_brute_force_at_three_hours_of_192khz() {
    const THREE_HOURS_AT_192K: usize = 3 * 60 * 60 * 192_000;
    check(1, 0, 1000, 1000, THREE_HOURS_AT_192K);
    check(1, 1_000_000_000, 0, 5, THREE_HOURS_AT_192K);
    check(1, THREE_HOURS_AT_192K + 10, 3, 0, THREE_HOURS_AT_192K);
    check(32768, 0, 0, 1, THREE_HOURS_AT_192K);
    check(32768, 1_000_000_000, 4096, 4096, THREE_HOURS_AT_192K);
}
