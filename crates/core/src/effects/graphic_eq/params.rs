use crate::effects::ParamDesc;

/// 10 bands, one octave apart.
pub const CENTRES_10: [f64; 10] = [31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// 20 bands, half an octave apart, at the centres Audition's 20-band dialog labels (<31 to >22k).
pub const CENTRES_20: [f64; 20] = [
    31.0, 44.0, 63.0, 88.0, 125.0, 180.0, 250.0, 355.0, 500.0, 710.0, 1000.0, 1400.0, 2000.0, 2800.0, 4000.0, 5600.0, 8000.0, 11300.0, 16000.0,
    22000.0,
];
/// 30 bands, a third of an octave apart, at the centres Audition's 30-band dialog labels (<31 to >25k).
pub const CENTRES_30: [f64; 30] = [
    31.0, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0, 315.0, 400.0, 500.0, 630.0, 800.0, 1000.0, 1250.0, 1600.0, 2000.0, 2500.0,
    3200.0, 4000.0, 5000.0, 6300.0, 8000.0, 10000.0, 12500.0, 16000.0, 20000.0, 25000.0,
];
/// Filter Q per layout. Chosen so neighbouring bands overlap: a little under the Q whose
/// bandwidth equals the band spacing.
pub const Q_10: f64 = 1.2;
pub const Q_20: f64 = 2.4;
pub const Q_30: f64 = 3.6;

/// Highest band centre used, as a share of the sample rate.
pub(super) const MAX_CENTRE: f64 = 0.45;
/// The 20- and 30-band layouts' top slider is a treble shelf from about this frequency (owner
/// ruling, 2026-12-14), so it is heard at 44.1 and 48 kHz although Audition labels it >22k/>25k.
pub const SHELF_HZ: f64 = 16000.0;

macro_rules! gains {
    ($($id:literal $label:literal),*) => {
        &[$(ParamDesc::db($id, $label, -60.0, 60.0, 0.0)),*]
    };
}

/// Index of the master gain, and of Audition's Range (the sliders' span in the dialog).
pub const RANGE: usize = 31;
pub const MASTER: usize = 32;

pub(super) static PARAMS: [ParamDesc; 33] = {
    const G: &[ParamDesc] = gains!(
        "g01_db" "Band 1", "g02_db" "Band 2", "g03_db" "Band 3", "g04_db" "Band 4", "g05_db" "Band 5", "g06_db" "Band 6",
        "g07_db" "Band 7", "g08_db" "Band 8", "g09_db" "Band 9", "g10_db" "Band 10", "g11_db" "Band 11", "g12_db" "Band 12",
        "g13_db" "Band 13", "g14_db" "Band 14", "g15_db" "Band 15", "g16_db" "Band 16", "g17_db" "Band 17", "g18_db" "Band 18",
        "g19_db" "Band 19", "g20_db" "Band 20", "g21_db" "Band 21", "g22_db" "Band 22", "g23_db" "Band 23", "g24_db" "Band 24",
        "g25_db" "Band 25", "g26_db" "Band 26", "g27_db" "Band 27", "g28_db" "Band 28", "g29_db" "Band 29", "g30_db" "Band 30"
    );
    // The master stays last, as before Range was added.
    let mut p = [ParamDesc::db("master_db", "Gain", -50.0, 50.0, 0.0); 33];
    p[0] = ParamDesc::choice("bands", "Bands", &["10", "20", "30"], 0);
    p[RANGE] = ParamDesc::db("range_db", "Range", 12.0, 120.0, 48.0);
    let mut i = 0;
    while i < 30 {
        p[i + 1] = G[i];
        i += 1;
    }
    p
};
