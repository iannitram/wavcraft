//! `MIXER set` command representation and parser.

/// What `MIXER set` changes; `None` leaves a setting alone.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SetCmd {
    pub vol: Option<f32>,
    pub pan: Option<f32>,
    pub mute: Option<bool>,
    pub solo: Option<bool>,
}

/// Parse the `vol=<db> pan=<p> mute=0|1 solo=0|1` words of `MIXER set <track> ...`.
pub fn parse_set(words: &[&str]) -> Result<SetCmd, String> {
    let mut cmd = SetCmd::default();
    if words.is_empty() {
        return Err("nothing to set: vol=<db> pan=<p> mute=0|1 solo=0|1".into());
    }
    for w in words {
        let (k, v) = w.split_once('=').ok_or_else(|| format!("{w}: expected key=value"))?;
        let flag = |v: &str| match v {
            "0" => Ok(false),
            "1" => Ok(true),
            _ => Err(format!("{k}={v}: expected 0 or 1")),
        };
        let num = |v: &str| v.parse::<f32>().ok().filter(|x| x.is_finite()).ok_or_else(|| format!("{k}={v}: expected a number"));
        match k {
            "vol" => cmd.vol = Some(num(v)?),
            "pan" => cmd.pan = Some(num(v)?),
            "mute" => cmd.mute = Some(flag(v)?),
            "solo" => cmd.solo = Some(flag(v)?),
            _ => return Err(format!("unknown setting {k}")),
        }
    }
    Ok(cmd)
}
