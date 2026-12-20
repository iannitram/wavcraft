use super::super::editor::{Editor, RepeatDialog};
use crate::doc::history::History;
use crate::doc::{Channel, DocState, SourceFormat};
use crate::rack::RackConfig;
use crate::store::{Store, StoreOptions};

fn with_empty_editor(label: &str, check: impl FnOnce(&mut Editor)) {
    let dir = std::env::temp_dir().join(format!("wavcraft-editor-fx-{}-{label}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create temp dir");
    let store = Store::create_with(&dir, StoreOptions::default()).expect("create store");
    let doc = DocState::new(store, vec![Channel::new()], 48_000, SourceFormat::synthetic(48_000, 1)).expect("create doc");
    let mut editor = Editor::new(History::new(doc, u64::MAX));
    check(&mut editor);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn set_param_accepts_valid_db_values() {
    with_empty_editor("param-ok", |editor| {
        assert!(editor.set_param("amplify.db", -6.0).is_ok());
        assert!(editor.set_param("normalize.db", -1.0).is_ok());
        assert_eq!(editor.params.amplify_db, -6.0);
        assert_eq!(editor.params.normalize_db, -1.0);
    });
}

#[test]
fn set_param_rejects_non_finite_out_of_range_and_unknown() {
    with_empty_editor("param-err", |editor| {
        assert!(editor.set_param("amplify.db", f32::NAN).is_err());
        assert!(editor.set_param("normalize.db", -200.0).is_err());
        assert!(editor.set_param("unknown.param", 0.0).is_err());
    });
}

#[test]
fn repeat_and_dialog_report_nothing_when_empty() {
    with_empty_editor("repeat-empty", |editor| {
        assert_eq!(editor.repeat_dialog(&(0..0)), RepeatDialog::Unavailable);
        let outcome = editor.repeat(0..0).expect("repeat should succeed");
        assert!(!outcome.doc_changed);
        assert!(outcome.message.is_some());
    });
}

#[test]
fn run_rack_on_empty_document_is_noop() {
    with_empty_editor("rack-empty", |editor| {
        let outcome = editor.run_rack(&RackConfig::default(), 0..0).expect("rack should succeed");
        assert!(!outcome.doc_changed);
        assert_eq!(outcome.selection, 0..0);
    });
}
