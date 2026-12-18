use crate::effects::ParamDesc;

pub mod limiter {
    pub const MODE: usize = 0;
    pub const MAX_DB: usize = 1;
    pub const BOOST_DB: usize = 2;
    pub const LOOKAHEAD: usize = 3;
    pub const RELEASE: usize = 4;
    pub const LINK: usize = 5;
}

pub(super) static LIMITER_PARAMS: [ParamDesc; 6] = [
    ParamDesc::choice("mode", "Peak or True Peak", &["Peak", "True Peak"], 0),
    ParamDesc::db("max_amplitude_db", "Maximum Amplitude", -100.0, 0.0, -0.1),
    ParamDesc::db("boost_db", "Input Boost", -100.0, 50.0, 0.0),
    ParamDesc::time("lookahead_ms", "Look-Ahead Time", 1.0, 20.0, 7.0, "ms"),
    ParamDesc::time("release_ms", "Release Time", 10.0, 200.0, 100.0, "ms"),
    ParamDesc::choice("link", "Link Channels", &["off", "on"], 1),
];
