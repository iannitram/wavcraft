use super::*;
use wavcraft_core::vst3::{self, Found};

#[test]
fn a_release_rack_lists_no_plugin() {
    vst3::set_found(vec![Found { id: "vst3:00FF".into(), name: "Demo".into(), vendor: String::new(), path: "/p".into() }]);
    let (release, debug) = (slot_plugins(true), slot_plugins(false));
    vst3::set_found(Vec::new());
    assert!(release.is_empty(), "{release:?}");
    assert_eq!(debug, ["vst3:Demo"]);
}

#[test]
fn a_release_rack_lists_no_dehummer_or_dereverb() {
    let release: Vec<&str> = slot_effects(true).iter().map(|e| e.name()).collect();
    assert!(release.contains(&"Dynamics") && !release.contains(&"DeHummer") && !release.contains(&"DeReverb"), "{release:?}");
    assert!(!release.contains(&"Noise Reduction") && !release.contains(&"Normalize"), "{release:?}");
    assert!(!release.contains(&"Hard Limiter"), "{release:?}");
    // Every effect that can stream; a release build drops exactly the streaming ones that are
    // out of v1 (the count grows as effects gain a rack stream).
    let debug = slot_effects(false);
    assert!(debug.len() >= 10);
    let gated = debug.iter().filter(|e| effects::OUT_OF_V1.contains(&e.id())).count();
    assert_eq!(slot_effects(true).len(), debug.len() - gated);
}
