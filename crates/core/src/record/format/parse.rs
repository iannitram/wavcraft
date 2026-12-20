use super::RecFormat;

impl RecFormat {
    /// `rate=48000 ch=1 bits=24` (any subset, any order; the rest are the defaults).
    pub fn parse_args(text: &str) -> Result<RecFormat, String> {
        let mut f = RecFormat::default();
        let (mut ch_given, mut chosen) = (false, None);
        for word in text.split_whitespace() {
            let (key, value) = word.split_once('=').ok_or_else(|| format!("expected key=value, got {word:?}"))?;
            let bad = |_| format!("{key}: {value:?} is not a number");
            match key {
                "rate" => f.rate = value.parse().map_err(bad)?,
                "ch" | "channels" => {
                    f.channels = value.parse().map_err(bad)?;
                    ch_given = true;
                }
                "inputs" => {
                    let list = value
                        .split(',')
                        .map(|v| v.trim().parse::<u32>().map_err(|_| format!("inputs: {v:?} is not an input number")))
                        .collect::<Result<Vec<_>, _>>()?;
                    chosen = Some(list);
                }
                "bits" => f.bits = value.parse().map_err(bad)?,
                _ => return Err(format!("unknown setting {key:?} (rate, ch, bits, inputs)")),
            }
        }
        if let Some(list) = chosen {
            let want = f.channels;
            f = f.with_inputs(&list)?;
            if ch_given && f.channels != want {
                return Err(format!("ch={want} does not match the {} inputs chosen", f.channels));
            }
        }
        f.validate()
    }
}
