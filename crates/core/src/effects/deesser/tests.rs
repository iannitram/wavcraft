use super::{DeEsser, NO_RACK_MULTIBAND};

const PARAMS_MULTIBAND: [f64; 4] = [6000.0, -30.0, 10.0, 0.0];

#[test]
fn multiband_without_the_plugin_is_refused_in_the_rack() {
    let refused = DeEsser::stream_with(&PARAMS_MULTIBAND, 1, 48_000, |_| None);
    assert_eq!(refused.err().as_deref(), Some(NO_RACK_MULTIBAND));
}
