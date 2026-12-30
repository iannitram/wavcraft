//! Fade In, Fade Out, and effect parameter validation tests.

use super::*;

#[test]
fn fades_follow_their_curves_over_the_selection() {
    let t = TempDir::new("fade");
    let ones = vec![vec![1.0f32; LEN]];
    let (a, b) = (10_000u64, 110_000u64);
    let n = (b - a) as f32;

    let mut e = editor(&t.0.join("li"), &ones);
    run(&mut e, "effect.fadeIn.linear", a..b);
    let c = &now(&e)[0];
    assert_eq!(c[a as usize - 1], 1.0);
    assert_eq!(c[a as usize], 0.0);
    assert!(close(c[(a + 50_000) as usize], 0.5));
    assert!(close(c[(b - 1) as usize], 1.0 - 1.0 / n));
    assert_eq!(c[b as usize], 1.0);
    assert_eq!(e.history.undo_label(), Some("Fade In (Linear)"));

    let mut e = editor(&t.0.join("ci"), &ones);
    run(&mut e, "effect.fadeIn.cosine", a..b);
    let c = &now(&e)[0];
    assert_eq!(c[a as usize], 0.0);
    assert!(close(c[(a + 50_000) as usize], 0.5));
    // Gentler than linear near the start.
    assert!(c[(a + 10_000) as usize] < 0.1, "a raised cosine starts slower than the 0.1 a line gives");
    assert_eq!(e.history.undo_label(), Some("Fade In (Raised Cosine)"));

    let mut e = editor(&t.0.join("lo"), &ones);
    run(&mut e, "effect.fadeOut.linear", a..b);
    let c = &now(&e)[0];
    assert_eq!(c[a as usize], (n - 1.0) / n);
    assert_eq!(c[(b - 1) as usize], 0.0);
    assert_eq!(c[b as usize], 1.0);
    assert_eq!(e.history.undo_label(), Some("Fade Out (Linear)"));

    let mut e = editor(&t.0.join("co"), &ones);
    run(&mut e, "effect.fadeOut.cosine", a..b);
    let c = &now(&e)[0];
    assert_eq!(c[(b - 1) as usize], 0.0);
    assert!((c[(a + 50_000) as usize] - 0.5).abs() < 1e-4);
    assert_eq!(e.history.undo_label(), Some("Fade Out (Raised Cosine)"));
}

#[test]
fn params_are_checked() {
    let t = TempDir::new("params");
    let mut e = editor(&t.0, &ramps());
    assert!(e.set_param("amplify.db", f32::NAN).is_err());
    assert!(e.set_param("amplify.db", 500.0).is_err());
    assert!(e.set_param("normalize.db", 30.0).is_err());
    assert!(e.set_param("volume", 1.0).is_err());
    assert!(e.set_param("normalize.db", -3.0).is_ok());
}
