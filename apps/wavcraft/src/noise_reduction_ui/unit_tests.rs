use wavcraft_core::effects::{NoiseReduction, Params, threshold_curve_db};
use wavcraft_core::noise::NoisePrint;

use super::graph::graph_data;
use super::select_entire_file;

#[test]
fn g2_dialog_has_graph_and_select_entire_file() {
    let print = NoisePrint { sample_rate: 48_000, density: vec![vec![0.001_f32; 2049]], frames: 10 };
    let mut params = Params::defaults(&NoiseReduction);
    let data = graph_data(Some(&print), &params).expect("graph");
    assert_eq!(data.print_db.len(), 2049);
    assert_eq!(data.threshold_db.len(), 2049);
    assert_eq!(data.threshold_db, threshold_curve_db(&print, 0, &params));
    let margin = 20.0 * 3.5_f64.log10();
    for (t, p) in data.threshold_db.iter().zip(&data.print_db) {
        assert!((t - p - margin).abs() < 0.01);
    }
    assert!((data.print_db[10] - -28.1).abs() < 0.1);

    params[5] = 0.0;
    let small = graph_data(Some(&print), &params).expect("graph");
    assert_eq!((small.print_db.len(), small.threshold_db.len()), (257, 257));
    params[5] = 5.0;
    let big = graph_data(Some(&print), &params).expect("graph");
    assert_eq!((big.print_db.len(), big.threshold_db.len()), (8193, 8193));

    assert!(graph_data(None, &params).is_none());
    let empty = NoisePrint { sample_rate: 48_000, density: Vec::new(), frames: 0 };
    assert!(graph_data(Some(&empty), &params).is_none());

    let all = select_entire_file(48_000);
    assert_eq!((all.start(), all.end(), all.len()), (0, 48_000, 48_000));
    assert!(select_entire_file(0).is_empty());
}
