//! Graphic Equalizer (30 Bands) factory presets.

mod bands;

/// Graphic Equalizer (30 Bands) presets: name, Range, Gain, the 30 band gains.
pub(super) const GEQ_30: &[(&str, f64, f64, &[f64])] = &[
    ("Bass - Increased Clarity", 48.0, 0.0, bands::BASS_INCREASED_CLARITY),
    ("Bkg. Vocal - Separate from Lead Vocal", 48.0, 0.0, bands::BKG_VOCAL_SEPARATE),
    ("Classic V", 48.0, 0.0, bands::CLASSIC_V),
    ("Destination - Home Theater", 36.0, -3.0, bands::DESTINATION_HOME_THEATER),
    ("Drums", 48.0, 0.0, bands::DRUMS),
    ("Generic Attack Booster", 48.0, 0.0, bands::GENERIC_ATTACK_BOOSTER),
    ("Generic Mud Removal", 48.0, 0.0, bands::GENERIC_MUD_REMOVAL),
    ("Gentle Hi Boost", 36.0, -1.0, bands::GENTLE_HI_BOOST),
    ("Gentle Hi Cut", 36.0, -1.0, bands::GENTLE_HI_CUT),
    ("Gentle Low Boost", 36.0, -1.0, bands::GENTLE_LOW_BOOST),
    ("Gentle Low Cut", 36.0, -1.0, bands::GENTLE_LOW_CUT),
    ("Gentle Mid Boost", 36.0, -1.0, bands::GENTLE_MID_BOOST),
    ("Gentle Mid Cut", 36.0, -1.0, bands::GENTLE_MID_CUT),
    ("Guitar - Increases Attack", 48.0, 0.0, bands::GUITAR_INCREASES_ATTACK),
    ("Keyboards - Bright and Clear", 48.0, 0.0, bands::KEYBOARDS_BRIGHT_CLEAR),
    ("Kick - Less Boxy, more Attack", 48.0, 0.0, bands::KICK_LESS_BOXY),
    ("Lead Vocal - Presence and Clarity", 48.0, 0.0, bands::LEAD_VOCAL_PRESENCE),
    ("Notch Every 2/3 Octave", 36.0, -18.0, bands::NOTCH_EVERY_TWO_THIRDS_OCTAVE),
    ("RIAA De-Emphasis", 48.0, 0.0, bands::RIAA_DE_EMPHASIS),
    ("Snare - Increase Snap", 48.0, 0.0, bands::SNARE_INCREASE_SNAP),
    ("Take the \"gong\" out of the cymbals", 48.0, 0.0, bands::TAKE_GONG_OUT_CYMBALS),
];
