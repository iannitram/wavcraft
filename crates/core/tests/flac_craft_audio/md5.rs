//! Hand-written RFC 1321 MD5 helper and FLAC STREAMINFO signature tests.

use wavcraft_core::save::{SampleType, SaveFormat, quantize, save};
use wavcraft_core::store::BLOCK_FRAMES;

use super::{TempDir, doc_from, samples};

/// The plain little-endian PCM the FLAC MD5 covers: interleaved, `bits / 8` bytes a sample.
fn pcm_bytes(data: &[Vec<f32>], bits: u32) -> Vec<u8> {
    let bytes = (bits / 8) as usize;
    let frames = data.first().map_or(0, Vec::len);
    let mut out = Vec::with_capacity(frames * data.len() * bytes);
    for i in 0..frames {
        for ch in data {
            let le = quantize(ch[i], bits).to_le_bytes();
            out.extend_from_slice(&le[..bytes]);
        }
    }
    out
}

/// Formats a byte slice as lowercase hexadecimal text.
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// MD5 (RFC 1321), hand-written so the test needs no dev-dependency.
fn md5(data: &[u8]) -> [u8; 16] {
    #[rustfmt::skip]
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22,
        5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20, 5, 9, 14, 20,
        4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23,
        6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    #[rustfmt::skip]
    const K: [u32; 64] = [
        0xd76a_a478, 0xe8c7_b756, 0x2420_70db, 0xc1bd_ceee,
        0xf57c_0faf, 0x4787_c62a, 0xa830_4613, 0xfd46_9501,
        0x6980_98d8, 0x8b44_f7af, 0xffff_5bb1, 0x895c_d7be,
        0x6b90_1122, 0xfd98_7193, 0xa679_438e, 0x49b4_0821,
        0xf61e_2562, 0xc040_b340, 0x265e_5a51, 0xe9b6_c7aa,
        0xd62f_105d, 0x0244_1453, 0xd8a1_e681, 0xe7d3_fbc8,
        0x21e1_cde6, 0xc337_07d6, 0xf4d5_0d87, 0x455a_14ed,
        0xa9e3_e905, 0xfcef_a3f8, 0x676f_02d9, 0x8d2a_4c8a,
        0xfffa_3942, 0x8771_f681, 0x6d9d_6122, 0xfde5_380c,
        0xa4be_ea44, 0x4bde_cfa9, 0xf6bb_4b60, 0xbebf_bc70,
        0x289b_7ec6, 0xeaa1_27fa, 0xd4ef_3085, 0x0488_1d05,
        0xd9d4_d039, 0xe6db_99e5, 0x1fa2_7cf8, 0xc4ac_5665,
        0xf429_2244, 0x432a_ff97, 0xab94_23a7, 0xfc93_a039,
        0x655b_59c3, 0x8f0c_cc92, 0xffef_f47d, 0x8584_5dd1,
        0x6fa8_7e4f, 0xfe2c_e6e0, 0xa301_4314, 0x4e08_11a1,
        0xf753_7e82, 0xbd3a_f235, 0x2ad7_d2bb, 0xeb86_d391,
    ];

    let mut msg = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let (mut a0, mut b0, mut c0, mut d0) = (0x6745_2301u32, 0xefcd_ab89u32, 0x98ba_dcfeu32, 0x1032_5476u32);
    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = if i < 16 {
                ((b & c) | (!b & d), i)
            } else if i < 32 {
                ((d & b) | (!d & c), (5 * i + 1) % 16)
            } else if i < 48 {
                (b ^ c ^ d, (3 * i + 5) % 16)
            } else {
                (c ^ (b | !d), (7 * i) % 16)
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(a.wrapping_add(f).wrapping_add(K[i]).wrapping_add(m[g]).rotate_left(S[i]));
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }

    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

// guard: already true - checks the test's own MD5 helper, so the signature test cannot pass on a wrong helper.
#[test]
fn md5_matches_the_known_vectors() {
    assert_eq!(hex(&md5(b"")), "d41d8cd98f00b204e9800998ecf8427e");
    assert_eq!(hex(&md5(b"abc")), "900150983cd24fb0d6963f7d28e17f72");
    assert_eq!(hex(&md5(b"The quick brown fox jumps over the lazy dog")), "9e107d9d372bb6826bd81d3542a419d6");
}

#[test]
fn flac_streaminfo_md5_is_the_pcm_signature() {
    let t = TempDir::new("md5");
    for channels in [1usize, 2] {
        for (ty, bits) in [(SampleType::Int16, 16u32), (SampleType::Int24, 24)] {
            let frames = 2 * BLOCK_FRAMES + 37;
            let data = samples(bits, frames, channels);
            let doc = doc_from(&t.0.join(format!("{channels}-{bits}-store")), &data);
            let path = t.0.join(format!("{channels}-{bits}.flac"));
            save(&doc, &path, SaveFormat::Flac, ty, &mut |_| {}).unwrap();

            let raw = std::fs::read(&path).unwrap();
            assert_eq!(&raw[..4], b"fLaC", "{channels} ch, {bits}-bit: the FLAC marker");
            assert_eq!(raw[4] & 0x7f, 0, "{channels} ch, {bits}-bit: the first block is STREAMINFO");
            assert_eq!(&raw[5..8], &[0, 0, 34], "{channels} ch, {bits}-bit: STREAMINFO is 34 bytes");

            // The STREAMINFO body starts at 8; its MD5 field is bytes 18..34 of the body.
            let signature = &raw[26..42];
            assert_ne!(signature, &[0u8; 16], "{channels} ch, {bits}-bit: the MD5 must be computed, not left zero");
            let want = md5(&pcm_bytes(&data, bits));
            assert_eq!(signature, &want, "{channels} ch, {bits}-bit: STREAMINFO MD5 of the interleaved PCM");
        }
    }
}
