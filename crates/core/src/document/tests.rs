use super::level::{CHUNK, FANOUT};
use super::peaks::PEAK_MIN_SPAN;
use super::*;
use crate::doc::edit::{self, ChannelMask, Crossfades};
use soundcraft_audio_io::{BitDepth, EncodeOptions};

const NONE: Crossfades = Crossfades::NONE;

fn ramp(frames: usize, channels: usize) -> AudioBuffer {
    AudioBuffer {
        sample_rate: 48_000,
        channels: (0..channels).map(|c| (0..frames).map(|i| (i as f32 / frames as f32) * if c == 0 { 1.0 } else { -1.0 }).collect()).collect(),
    }
}

#[test]
fn a_wav_opens_with_its_format_and_one_overview_per_channel() {
    let buf = ramp(48_000, 2);
    let bytes =
        soundcraft_audio_io::encode(&buf, &EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Float32, ..EncodeOptions::default() })
            .unwrap();
    let doc = Document::from_bytes(Path::new("take 1.wav"), &bytes).unwrap();
    assert_eq!((doc.frames(), doc.sample_rate(), doc.channels()), (48_000, 48_000, 2));
    assert_eq!(doc.info.sample_format, SampleFormat::Float32);
    assert_eq!(doc.peaks.len(), 2);
    assert_eq!(doc.name(), "take 1.wav");
    assert!((doc.duration_secs() - 1.0).abs() < 1e-9);
    assert_eq!(doc.audio_buffer().unwrap(), buf, "a float WAV round trip is exact");
}

/// The chunked peaks answer exactly as audio-io's whole-slice ones, over a length that is not a
/// multiple of a block or a chunk, so the last chunk is short.
#[test]
fn chunked_peaks_equal_the_in_memory_peaks() {
    let frames = BLOCK_FRAMES * 2 + 12_345;
    let doc = Document::from_buffer(ramp(frames, 2)).unwrap();
    let audio = doc.audio_buffer().unwrap();
    for ch in 0..2 {
        let whole = WavePeaks::from_samples(&audio.channels[ch]);
        let mine = &doc.peaks[ch];
        assert_eq!(mine.len_samples(), whole.len_samples());
        for &(a, b) in &[(0, frames), (0, 32), (31, 33), (1_000, 99_999), (BLOCK_FRAMES - 5, BLOCK_FRAMES + 5), (frames - 7, frames)] {
            assert_eq!(mine.minmax(a, b), whole.minmax(a, b), "channel {ch} range {a}..{b}");
        }
        assert_eq!(mine.columns(0.0, frames as f64, 777), whole.columns(0.0, frames as f64, 777));
    }
}

/// The document holds no whole-channel copy: its peaks are a small fraction of the samples.
#[test]
fn the_document_keeps_only_peaks_not_the_samples() {
    let doc = Document::from_buffer(ramp(1_000_000, 1)).unwrap();
    assert!(doc.peaks[0].bytes() < 1_000_000 * 4 / 8, "{} bytes of peaks", doc.peaks[0].bytes());
}

#[test]
fn a_second_open_loads_the_peaks_from_the_cache_and_a_changed_file_does_not() {
    let dir = std::env::temp_dir().join(format!("wavcraft-doc-peaks-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let wav = |frames: usize| {
        soundcraft_audio_io::encode(
            &ramp(frames, 2),
            &EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Int16, ..EncodeOptions::default() },
        )
        .unwrap()
    };
    let file = dir.join("take.wav");
    std::fs::write(&file, wav(96_000)).unwrap();
    let opts = OpenOptions { sessions_root: Some(dir.join("sessions")), peak_cache: Some(dir.join("peaks")), ..OpenOptions::default() };
    let open = |opts: &OpenOptions| Document::open_in(&file, opts, &mut |_| {}, &AtomicBool::new(false)).unwrap();
    let first = open(&opts);
    assert_eq!(first.peak_report.result, "miss");
    let second = open(&opts);
    assert_eq!(second.peak_report.result, "hit");
    assert_eq!(second.peaks, first.peaks, "the cached overview is the computed one");
    assert_eq!(second.waveform_columns(0, 0.0, 96_000.0, 200), first.waveform_columns(0, 0.0, 96_000.0, 200));
    // The audio itself still comes through the store.
    assert_eq!(second.audio_buffer().unwrap(), first.audio_buffer().unwrap());
    // A different file at the same path: stale, computed again, then a hit again.
    std::fs::write(&file, wav(120_000)).unwrap();
    assert_eq!(open(&opts).peak_report.result, "stale");
    assert_eq!(open(&opts).peak_report.result, "hit");
    // With no cache folder, nothing is read or written.
    let off = OpenOptions { peak_cache: None, ..opts.clone() };
    assert_eq!(open(&off).peak_report.result, "off");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn properties_list_the_file_and_what_it_carries() {
    let dir = std::env::temp_dir().join(format!("wavcraft-doc-props-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let bwf = soundcraft_audio_io::BwfInfo { description: "scene 4".into(), originator: "kit".into(), time_reference: 480, ..Default::default() };
    let bytes = soundcraft_audio_io::encode(
        &ramp(96_000, 2),
        &EncodeOptions { format: FileFormat::Wav, bit_depth: BitDepth::Int24, bwf: Some(bwf), ..EncodeOptions::default() },
    )
    .unwrap();
    let file = dir.join("props.wav");
    std::fs::write(&file, &bytes).unwrap();
    let doc =
        Document::open_in(&file, &OpenOptions { sessions_root: Some(dir.join("s")), ..OpenOptions::default() }, &mut |_| {}, &AtomicBool::new(false))
            .unwrap();
    let rows = doc.properties();
    let get = |k: &str| rows.iter().find(|r| r.0 == k).map(|r| r.1.clone()).unwrap_or_default();
    assert_eq!(get("Path"), file.display().to_string());
    assert_eq!(get("Format"), "WAV");
    assert_eq!(get("Sample rate"), "48000 Hz");
    assert_eq!(get("Channels"), "2");
    assert_eq!(get("Bit depth"), "24-bit integer");
    assert!(get("Duration").starts_with("0:02.000") && get("Duration").contains("96000 frames"), "{}", get("Duration"));
    assert!(get("Size").ends_with(&format!("({} bytes)", bytes.len())), "{}", get("Size"));
    // Broadcast Wave fields show only when the reader found them.
    if doc.info.bwf.is_some() {
        assert_eq!(get("BWF description"), "scene 4");
    }
    // In-memory audio has no path or size.
    let mem = Document::from_buffer(ramp(480, 1)).unwrap().properties();
    assert_eq!(mem[0], ("Path", "(not saved)".to_string()));
    assert_eq!(mem[6].1, "(no file)");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn junk_and_empty_audio_are_errors_not_panics() {
    assert!(matches!(Document::from_bytes(Path::new("x.wav"), b"not audio at all"), Err(OpenError::Decode(_))));
    assert_eq!(Document::from_buffer(AudioBuffer::new(48_000, 2, 0)).unwrap_err(), OpenError::Empty);
    assert_eq!(Document::from_buffer(AudioBuffer::new(0, 1, 100)).unwrap_err(), OpenError::Empty);
    assert!(matches!(Document::open(Path::new("definitely/not/here.wav")), Err(OpenError::Io(_))));
}

#[test]
fn waveform_columns_follow_the_audio_at_every_zoom() {
    let doc = Document::from_buffer(ramp(480_000, 2)).unwrap();
    // Zoomed out: 1000 columns over the whole file; the ramp rises on channel 0, falls on 1.
    let out = doc.waveform_columns(0, 0.0, 480_000.0, 1000);
    assert_eq!(out.len(), 1000);
    assert!(out[0].1 < 0.01 && out[999].1 > 0.99, "{:?} {:?}", out[0], out[999]);
    assert!(doc.waveform_columns(1, 0.0, 480_000.0, 1000)[999].0 < -0.99);
    // Zoomed in to one sample per column: each column is exactly its sample.
    let near = doc.waveform_columns(0, 240_000.0, 240_010.0, 10);
    for (i, (lo, hi)) in near.iter().enumerate() {
        let want = (240_000 + i) as f32 / 480_000.0;
        assert_eq!((*lo, *hi), (want, want), "column {i}");
    }
    // Outside the file, a missing channel and broken ranges are silence, never a panic.
    assert_eq!(doc.waveform_columns(0, 480_000.0, 480_100.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(0, -100.0, -1.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(9, 0.0, 100.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(0, f64::NAN, 100.0, 4), vec![(0.0, 0.0); 4]);
    assert_eq!(doc.waveform_columns(0, 100.0, 50.0, 4), vec![(0.0, 0.0); 4]);
    assert!(doc.waveform_columns(0, 0.0, 100.0, 0).is_empty());
}

/// Two channels of a sine, noise and sparse spikes, so single samples and sharp peaks matter.
fn spiky(frames: usize) -> AudioBuffer {
    let mut seed = 0x2545_f491u32;
    let mut channels: Vec<Vec<f32>> = (0..2).map(|_| Vec::with_capacity(frames)).collect();
    for (c, out) in channels.iter_mut().enumerate() {
        for i in 0..frames {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
            let sine = 0.5 * (i as f32 * 0.002 * (c + 1) as f32).sin();
            let spike = if i % 99_991 == 1_234 * (c + 1) {
                0.99
            } else if i % 65_521 == 7 {
                -0.97
            } else {
                0.0
            };
            out.push((sine + 0.3 * noise + spike).clamp(-1.0, 1.0));
        }
    }
    AudioBuffer { sample_rate: 48_000, channels }
}

/// (min, max) of a slice, `(0, 0)` when empty: the same answer as a column of silence.
fn range_of(s: &[f32]) -> (f32, f32) {
    if s.is_empty() {
        return (0.0, 0.0);
    }
    s.iter().fold((f32::INFINITY, f32::NEG_INFINITY), |m, &v| (m.0.min(v), m.1.max(v)))
}

/// The frames column `c` of a view `[start, start + per_col * cols)` covers, as
/// `waveform_columns` takes them: `floor(a)..ceil(b)`, clamped to the data. `None` outside it.
fn column_frames(len: usize, start: f64, per_col: f64, c: usize) -> Option<std::ops::Range<usize>> {
    let a = start + per_col * c as f64;
    let b = a + per_col;
    if b <= 0.0 || a >= len as f64 {
        return None;
    }
    let first = a.max(0.0).floor() as usize;
    let last = (b.ceil() as usize).clamp(first + 1, len);
    Some(first..last)
}

/// Every column of a view matches the samples: exactly where it is drawn from the store (a
/// column narrower than `PEAK_MIN_SPAN`), and otherwise containing the column's own range and
/// within one block of it on each side.
fn assert_columns_match(doc: &Document, samples: &[f32], ch: usize, start: usize, spp: usize, cols: usize) {
    let per_col = spp as f64;
    let out = doc.waveform_columns(ch, start as f64, (start + spp * cols) as f64, cols);
    assert_eq!(out.len(), cols);
    let from_store = per_col < PEAK_MIN_SPAN;
    for (c, &got) in out.iter().enumerate() {
        let own = column_frames(samples.len(), start as f64, per_col, c);
        let exact = own.clone().map_or((0.0, 0.0), |r| range_of(&samples[r]));
        let ctx = format!("channel {ch}, start {start}, {spp} samples a column, column {c}");
        if from_store {
            assert_eq!(got, exact, "{ctx}: read from the store, so exact");
            continue;
        }
        assert!(got.0 <= exact.0 && got.1 >= exact.1, "{ctx}: {got:?} does not contain the exact {exact:?}");
        if let Some(r) = own {
            let wide = r.start.saturating_sub(PEAK_BLOCK)..(r.end + PEAK_BLOCK).min(samples.len());
            let outer = range_of(&samples[wide]);
            assert!(got.0 >= outer.0 && got.1 <= outer.1, "{ctx}: {got:?} is wider than one block around {exact:?} (outer {outer:?})");
        }
    }
}

/// Zoomed detail at any zoom, at offsets in the middle and the last tenth of a file longer than
/// the second-coarsest level's blocks, matches the samples: exactly from the store, within one
/// overview block otherwise.
#[test]
fn zoomed_columns_match_the_samples_at_every_zoom_and_offset() {
    const FRAMES: usize = 4_500_000;
    let audio = spiky(FRAMES);
    let doc = Document::from_buffer(audio.clone()).unwrap();
    // The file is longer than the span of the second-coarsest level's blocks.
    let levels = doc.peaks[0].to_parts().1.len();
    assert!(FRAMES > PEAK_BLOCK * FANOUT.pow(levels.saturating_sub(2) as u32), "{levels} levels");
    // Offsets: 2,000,003 (middle, not block-aligned), 4,100,011 (last tenth, not aligned).
    for (ch, samples) in audio.channels.iter().enumerate().take(2) {
        for &spp in &[1usize, 7, 64, 300, 2_048, 50_000] {
            for &start in &[2_000_003usize, 4_100_011] {
                let cols = ((FRAMES - start) / spp).min(1_000);
                assert_columns_match(&doc, samples, ch, start, spp, cols);
            }
        }
        // The whole file in 1,000 columns, from the start.
        assert_columns_match(&doc, samples, ch, 0, FRAMES / 1_000, 1_000);
    }
}

/// The overview of a 3 h stereo 48 kHz file, by the arithmetic of its levels, is under 64 MB.
#[test]
fn a_three_hour_stereo_overview_fits_in_64_mb() {
    let frames = 3 * 3600 * 48_000usize;
    let level0 = frames.div_ceil(PEAK_BLOCK);
    // Level 0 plus the coarser levels, a third more with FANOUT 4, per channel, 8 bytes each.
    let per_channel = level0 * std::mem::size_of::<(f32, f32)>() * FANOUT / (FANOUT - 1);
    let total = 2 * per_channel;
    assert!(total <= 64_000_000, "{total} bytes");
}

/// After a small edit in the middle of a long file, the overview chunks wholly before the edit
/// are the same allocations as before: an edit allocates only the chunks it changes.
#[test]
fn an_edit_in_the_middle_shares_the_overview_chunks_before_it() {
    const FRAMES: usize = 4_500_000;
    let doc = Document::from_buffer(spiky(FRAMES)).unwrap();
    let at = 3_000_000u64;
    let edited = edit::delete(&doc.state, at..at + 500, ChannelMask::ALL, NONE).unwrap();
    let next = doc.after_step(edited.state).unwrap();
    // A chunk of level 0 covers CHUNK * PEAK_BLOCK frames, so the chunks before frame `at` are 0 and 1.
    let before = at as usize / (CHUNK * PEAK_BLOCK);
    assert_eq!(before, 2);
    for ch in 0..2 {
        let (old, new) = (&doc.peaks[ch].levels[0], &next.peaks[ch].levels[0]);
        assert!(new.chunks.len() > before, "channel {ch}: {} chunks", new.chunks.len());
        for k in 0..before {
            assert!(Arc::ptr_eq(&old.chunks[k], &new.chunks[k]), "channel {ch}, chunk {k} was copied");
        }
        assert_eq!(next.peaks[ch], WavePeaks::build(&next.state, ch).unwrap(), "channel {ch}");
    }
}

/// Each edited overview equals a full build of the new state: inserts, deletes and same-length
/// replaces, at the start, at the end and either side of a chunk boundary, one after another.
#[test]
fn edited_overviews_equal_full_builds_at_the_ends_and_chunk_boundaries() {
    const FRAMES: usize = 2_600_003;
    let boundary = (CHUNK * PEAK_BLOCK) as u64;
    fn gain(_: u64, input: &[&[f32]], output: &mut [&mut [f32]]) -> std::io::Result<()> {
        for (source, dest) in input.iter().zip(output.iter_mut()) {
            for (s, d) in source.iter().zip(dest.iter_mut()) {
                *d = *s * 0.37;
            }
        }
        Ok(())
    }
    type Step = (&'static str, Box<dyn Fn(&DocState) -> edit::Edit>);
    let steps: Vec<Step> = vec![
        ("delete at the start", Box::new(|s: &DocState| edit::delete(s, 10..300, ChannelMask::ALL, NONE).unwrap())),
        (
            "delete at the end",
            Box::new(|s: &DocState| {
                let n = s.len_frames();
                edit::delete(s, n - 300..n, ChannelMask::ALL, NONE).unwrap()
            }),
        ),
        (
            "delete across a chunk boundary",
            Box::new(move |s: &DocState| edit::delete(s, boundary - 40..boundary + 60, ChannelMask::ALL, NONE).unwrap()),
        ),
        ("insert on a chunk boundary", Box::new(move |s: &DocState| edit::insert_silence(s, boundary, 777, NONE).unwrap())),
        (
            "insert at the end",
            Box::new(|s: &DocState| {
                let n = s.len_frames();
                edit::insert_silence(s, n, 5_000, NONE).unwrap()
            }),
        ),
        (
            "replace across a chunk boundary, same length",
            Box::new(move |s: &DocState| {
                edit::replace_range(s, boundary - 500..boundary + 500, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), gain).unwrap()
            }),
        ),
        (
            "replace at the start, same length",
            Box::new(|s: &DocState| edit::replace_range(s, 0..1_000, ChannelMask::only(1), "Gain", NONE, &AtomicBool::new(false), gain).unwrap()),
        ),
        (
            "replace at the end, same length",
            Box::new(|s: &DocState| {
                let n = s.len_frames();
                edit::replace_range(s, n - 1_000..n, ChannelMask::ALL, "Gain", NONE, &AtomicBool::new(false), gain).unwrap()
            }),
        ),
    ];
    let mut doc = Document::from_buffer(spiky(FRAMES)).unwrap();
    for (what, make) in &steps {
        let edited = make(&doc.state);
        doc = doc.after_step(edited.state).unwrap();
        for ch in 0..doc.channels() {
            assert_eq!(doc.peaks[ch], WavePeaks::build(&doc.state, ch).unwrap(), "{what}, channel {ch}");
        }
    }
}
