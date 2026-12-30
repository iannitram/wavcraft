//! Effect parameters (f14, B006/A154): the parameter description, parsing `key=value` settings,
//! the Gain example effect, and Repeat Last Command carrying an effect's settings.

// Tests may unwrap and panic: a failing test is the report (AGENTS.md).
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::io;
use std::path::{Path, PathBuf};

use wavcraft_core::actions::{ActionId, Editor, Repeat, by_name};
use wavcraft_core::doc::edit::Crossfades;
use wavcraft_core::doc::history::History;
use wavcraft_core::doc::{Channel, DocState, Piece, SourceFormat};
use wavcraft_core::effects::{self, Effect, ParamDesc, ParamKind};
use wavcraft_core::store::{BLOCK_FRAMES, Store, StoreOptions};

#[path = "effect_params/execution.rs"]
mod execution;

const RATE: u32 = 48_000;

struct TempDir(PathBuf);

impl TempDir {
    /// Creates a fresh temporary directory scoped to this process and `name`.
    fn new(name: &str) -> TempDir {
        let dir = std::env::temp_dir().join(format!("wavcraft-effparams-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }
}

impl Drop for TempDir {
    /// Removes the temporary directory on drop.
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Builds an `Editor` backed by a store in `dir` containing `data` with crossfades disabled.
fn editor(dir: &Path, data: &[Vec<f32>]) -> Editor {
    let s = Store::create_with(dir, StoreOptions { cache_bytes: 64 << 20, ..StoreOptions::default() }).unwrap();
    let chans = data.iter().map(|c| Channel::from_pieces(c.chunks(BLOCK_FRAMES).map(|b| Piece::whole(s.append(b).unwrap()).unwrap()))).collect();
    let doc = DocState::new(s, chans, RATE, SourceFormat::synthetic(RATE, data.len() as u16)).unwrap();
    let mut e = Editor::new(History::new(doc, u64::MAX));
    e.crossfades = Crossfades::NONE;
    e
}

/// Reads all mono samples from `e`'s current document state.
fn mono(e: &Editor) -> Vec<f32> {
    let doc = e.history.current();
    let mut v = vec![f32::NAN; doc.len_frames() as usize];
    assert_eq!(doc.read(0, 0, &mut v).unwrap(), v.len());
    v
}

/// A test effect with one parameter of every kind.
struct Everything;

impl Effect for Everything {
    /// Returns the effect identifier.
    fn id(&self) -> &'static str {
        "everything"
    }
    /// Returns the effect display name.
    fn name(&self) -> &'static str {
        "Everything"
    }
    /// Returns one parameter descriptor of each kind.
    fn parameters(&self) -> &'static [ParamDesc] {
        const P: &[ParamDesc] = &[
            ParamDesc::db("level", "Level", -40.0, 10.0, -3.0),
            ParamDesc::percent("mix", "Mix", 0.0, 100.0, 50.0),
            ParamDesc::time("delay", "Delay", 0.0, 500.0, 20.0, "ms"),
            ParamDesc::choice("shape", "Shape", &["Sine", "Square", "Saw"], 1),
        ];
        P
    }
    /// Passes input samples through unchanged.
    fn process(&self, _p: &[f64], _f: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> io::Result<()> {
        for (i, o) in input.iter().zip(output.iter_mut()) {
            o.copy_from_slice(i);
        }
        Ok(())
    }
}

/// Looks up the registered action index for `effect.gain`.
fn gain_index() -> u16 {
    match by_name("effect.gain").expect("gain is registered").id {
        ActionId::Effect(i) => i,
        other => panic!("{other:?}"),
    }
}

#[test]
fn defaults_come_from_the_description() {
    assert_eq!(effects::Params::defaults(&Everything), vec![-3.0, 50.0, 20.0, 1.0]);
    assert_eq!(Everything.parameters()[0].kind, ParamKind::Db);
    assert_eq!(Everything.parameters()[3].kind, ParamKind::Choice);
}

#[test]
fn key_value_settings_parse_over_the_defaults() {
    let p = effects::parse_params(&Everything, "level=-6 delay=100ms shape=Saw").unwrap();
    assert_eq!(p, vec![-6.0, 50.0, 100.0, 2.0], "unset keys keep the default; a choice by name; a unit suffix is allowed");
    let p = effects::parse_params(&Everything, "mix=25% level=2dB shape=0").unwrap();
    assert_eq!(p, vec![2.0, 25.0, 20.0, 0.0], "a choice by index");
    assert_eq!(effects::parse_params(&Everything, "").unwrap(), effects::Params::defaults(&Everything));
}

#[test]
fn bad_settings_say_what_is_wrong() {
    let e = effects::parse_params(&Everything, "volume=3").unwrap_err();
    assert!(e.contains("volume") && e.contains("level"), "{e}");
    let e = effects::parse_params(&Everything, "level=40").unwrap_err();
    assert!(e.contains("level") && e.contains("-40") && e.contains("10"), "{e}");
    assert!(effects::parse_params(&Everything, "level=loud").is_err());
    assert!(effects::parse_params(&Everything, "level").is_err(), "needs key=value");
    assert!(effects::parse_params(&Everything, "shape=Triangle").is_err());
    assert!(effects::parse_params(&Everything, "shape=3").is_err());
    assert!(effects::parse_params(&Everything, "level=NaN").is_err());
    assert!(effects::validate(&Everything, &[0.0]).is_err(), "wrong count");
    assert!(effects::validate(&Everything, &effects::Params::defaults(&Everything)).is_ok());
}

#[test]
fn invert_has_no_parameters() {
    let inv = effects::find("invert").unwrap();
    assert!(inv.parameters().is_empty());
    assert_eq!(effects::parse_params(inv, "").unwrap(), Vec::<f64>::new());
    assert!(effects::parse_params(inv, "x=1").is_err());
}
