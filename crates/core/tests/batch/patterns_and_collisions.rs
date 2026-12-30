//! Pattern validation, op parsing, mixdown chaining, collision, and case-sensitivity tests.

use super::*;

#[test]
fn name_patterns() {
    let p = Path::new("/x/take 3.flac");
    assert_eq!(output_name("{name}", p, 0).unwrap(), "take 3.wav");
    assert_eq!(output_name("{name}_norm_{n}", p, 4).unwrap(), "take 3_norm_5.wav");
    for bad in ["", "../x", "a/b", "a\\b", ".hidden"] {
        assert!(output_name(bad, p, 0).is_err(), "{bad:?}");
    }
}

#[test]
fn ops_parse() {
    assert_eq!(Op::parse("normalize peak=-1").unwrap(), Op::NormalizePeak { target_db: -1.0 });
    assert_eq!(Op::parse("gain db=3").unwrap(), Op::Gain { db: 3.0 });
    assert_eq!(Op::parse("mono").unwrap(), Op::ToMono);
    assert!(Op::parse("normalize peak=3").is_err());
    assert!(Op::parse("normalize").is_err());
    assert!(Op::parse("echo").is_err());
}

#[test]
fn mono_then_gain_mixes_down() {
    let t = TempDir::new("mono");
    let (inp, out, sessions) = (t.0.join("in"), t.0.join("out"), t.0.join("sessions"));
    std::fs::create_dir_all(&inp).unwrap();
    let a = write_wav(&inp, "a.wav", &[vec![0.5; 3000], vec![-0.1; 3000]]);
    let mut job = Job::new(out.clone());
    job.inputs = vec![a];
    job.ops = vec![Op::ToMono, Op::Gain { db: 0.0 }];
    let opts = OpenOptions { sessions_root: Some(sessions.clone()), ..OpenOptions::default() };
    let o = run(&job, &opts, &AtomicBool::new(false), &mut |_| {});
    assert!(matches!(&o[0], Outcome::Ok { .. }), "{o:?}");
    let r = read_back(&out.join("a.wav"), &sessions);
    assert_eq!(r.len(), 1);
    assert!(r[0].iter().all(|x| (x - 0.2).abs() < 1e-6));
}

#[test]
fn an_output_never_lands_on_a_queued_input_or_another_rows_output() {
    let t = TempDir::new("queued");
    let (inp, sessions) = (t.0.join("in"), t.0.join("sessions"));
    std::fs::create_dir_all(&inp).unwrap();
    let a = write_wav(&inp, "a.wav", &[sine(2_000, 0.2, 440.0)]);
    // Row 1's output (pattern {name}_x) is row 2's input, which is not read yet.
    let queued = write_wav(&inp, "a_x.wav", &[sine(3_000, 0.3, 220.0)]);
    let original = std::fs::read(&queued).unwrap();
    let opts = OpenOptions { sessions_root: Some(sessions), ..OpenOptions::default() };

    let mut job = Job::new(inp.clone());
    job.inputs = vec![a.clone(), queued.clone()];
    job.ops = vec![Op::Gain { db: -6.0 }];
    job.pattern = "{name}_x".to_string();
    job.overwrite = true;
    let o = run(&job, &opts, &AtomicBool::new(false), &mut |_| {});
    match &o[0] {
        Outcome::Failed { reason } => assert!(reason.contains("input of row 2"), "{reason}"),
        o => panic!("row 1 would replace row 2's input, got {o:?}"),
    }
    assert!(matches!(&o[1], Outcome::Ok { .. }), "{o:?}");
    assert_eq!(std::fs::read(&queued).unwrap(), original);

    // Two rows, one output name: the second is refused once the first has made the file, but a
    // first row that fails reserves nothing.
    let bad = t.0.join("a.wav");
    std::fs::write(&bad, b"not a wav file").unwrap();
    let mut job = Job::new(t.0.join("out"));
    job.inputs = vec![bad, a.clone(), a];
    job.overwrite = true;
    let o = run(&job, &opts, &AtomicBool::new(false), &mut |_| {});
    assert!(matches!(&o[0], Outcome::Failed { .. }), "{o:?}");
    assert!(matches!(&o[1], Outcome::Ok { .. }), "nothing was made by row 1: {o:?}");
    match &o[2] {
        Outcome::Failed { reason } => assert!(reason.contains("row 2 already makes"), "{reason}"),
        o => panic!("row 3 collides with row 2, got {o:?}"),
    }
}

#[test]
fn a_detour_through_a_folder_that_is_not_made_yet_hides_nothing() {
    let t = TempDir::new("detour");
    let (inp, sessions) = (t.0.join("in"), t.0.join("sessions"));
    std::fs::create_dir_all(&inp).unwrap();
    let a = write_wav(&inp, "a.wav", &[sine(2_000, 0.2, 440.0)]);
    let queued = write_wav(&inp, "a_x.wav", &[sine(3_000, 0.3, 220.0)]);
    let original = std::fs::read(&queued).unwrap();
    let opts = OpenOptions { sessions_root: Some(sessions), ..OpenOptions::default() };
    let detour = t.0.join("nope").join("..").join("in");

    let mut job = Job::new(detour.clone());
    job.inputs = vec![a.clone(), queued.clone()];
    job.pattern = "{name}_x".to_string();
    job.overwrite = true;
    let o = run(&job, &opts, &AtomicBool::new(false), &mut |_| {});
    match &o[0] {
        Outcome::Failed { reason } => assert!(reason.contains("input of row 2"), "{reason}"),
        o => panic!("row 1 would replace row 2's input, got {o:?}"),
    }
    assert_eq!(std::fs::read(&queued).unwrap(), original);

    // With overwrite off, a file that is there is not replaced through such a path either.
    let _ = std::fs::remove_dir_all(t.0.join("nope"));
    let mut job = Job::new(detour);
    job.inputs = vec![a];
    job.pattern = "{name}_x".to_string();
    let o = run(&job, &opts, &AtomicBool::new(false), &mut |_| {});
    assert!(matches!(&o[0], Outcome::Failed { reason } if reason.contains("already exists")), "{o:?}");
    assert_eq!(std::fs::read(&queued).unwrap(), original);
}

/// Linux file systems tell `x.wav` from `X.wav`.
#[cfg(target_os = "linux")]
#[test]
fn names_that_differ_in_case_are_two_files_on_linux() {
    let t = TempDir::new("case");
    let (inp, other, sessions) = (t.0.join("in"), t.0.join("other"), t.0.join("sessions"));
    std::fs::create_dir_all(&inp).unwrap();
    std::fs::create_dir_all(&other).unwrap();
    let a = write_wav(&inp, "a.wav", &[sine(2_000, 0.2, 440.0)]);
    let queued = write_wav(&inp, "a_X.wav", &[sine(3_000, 0.3, 220.0)]);
    let opts = OpenOptions { sessions_root: Some(sessions), ..OpenOptions::default() };
    let mut job = Job::new(inp.clone());
    job.inputs = vec![a, queued];
    job.pattern = "{name}_x".to_string();
    let o = run(&job, &opts, &AtomicBool::new(false), &mut |_| {});
    assert!(o.iter().all(|o| matches!(o, Outcome::Ok { .. })), "{o:?}");

    let mut job = Job::new(t.0.join("out"));
    job.inputs = vec![write_wav(&inp, "take.wav", &[sine(500, 0.2, 440.0)]), write_wav(&other, "Take.wav", &[sine(500, 0.2, 440.0)])];
    let o = run(&job, &opts, &AtomicBool::new(false), &mut |_| {});
    assert!(o.iter().all(|o| matches!(o, Outcome::Ok { .. })), "{o:?}");
}
