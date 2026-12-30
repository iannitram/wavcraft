//! Rate-mismatch refusal and same-rate acceptance test cases for W64, CAF, and AU files.

use super::{DOC_RATE, FILE_RATE, FRAMES, TempDir, append, au, caf, mismatch, store_in, w64, write};

#[test]
fn a_w64_file_with_a_different_rate_is_refused_with_rate_mismatch() {
    let t = TempDir::new("w64");
    let store = store_in(&t.0);
    let (r, _) = append(&write(&t.0, "a.w64", &w64(FILE_RATE)), &store);
    assert_eq!(r.unwrap_err(), mismatch());
}

#[test]
fn a_caf_file_with_a_different_rate_is_refused_with_rate_mismatch() {
    let t = TempDir::new("caf");
    let store = store_in(&t.0);
    let (r, _) = append(&write(&t.0, "a.caf", &caf(FILE_RATE)), &store);
    assert_eq!(r.unwrap_err(), mismatch());
}

#[test]
fn an_au_file_with_a_different_rate_is_refused_with_rate_mismatch() {
    let t = TempDir::new("au");
    let store = store_in(&t.0);
    let (r, _) = append(&write(&t.0, "a.au", &au(FILE_RATE)), &store);
    assert_eq!(r.unwrap_err(), mismatch());
}

#[test]
fn a_refused_w64_caf_or_au_file_writes_no_block_to_the_store() {
    let t = TempDir::new("noblocks");
    let store = store_in(&t.0);
    for (name, bytes) in [("a.w64", w64(FILE_RATE)), ("a.caf", caf(FILE_RATE)), ("a.au", au(FILE_RATE))] {
        let (_, wrote) = append(&write(&t.0, name, &bytes), &store);
        assert!(!wrote, "{name}: the store took a block id before the rate was refused");
    }
}

#[test]
fn w64_caf_and_au_files_at_the_documents_rate_still_open_into_the_store() {
    let t = TempDir::new("same");
    let store = store_in(&t.0);
    for (name, bytes) in [("a.w64", w64(DOC_RATE)), ("a.caf", caf(DOC_RATE)), ("a.au", au(DOC_RATE))] {
        let (r, _) = append(&write(&t.0, name, &bytes), &store);
        let state = r.unwrap_or_else(|e| panic!("{name}: {e:?}"));
        assert_eq!(state.len_frames(), FRAMES as u64, "{name}");
        assert!(state.store().same_store(&store), "{name}");
    }
}
