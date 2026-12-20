//! Validated [`Metadata::set`] assignment across channel names, XMP, INFO, and BEXT fields.

use crate::xmp::Xmp;

use super::Metadata;
use super::fields::{FIELDS, chname_index, info_id, is_pattern};

impl Metadata {
    /// Set `field` to `value`. Setting a `bext` field on a file without one gives it a `bext`.
    /// Errors name what is wrong; nothing changes then.
    pub fn set(&mut self, field: &str, value: &str) -> Result<(), String> {
        if let Some(ch) = chname_index(field) {
            if value.contains(['\0', '\r', '\n']) {
                return Err("a channel name is one line".to_string());
            }
            let n = self.chnames.len();
            let slot = self.chnames.get_mut(ch).ok_or_else(|| format!("no channel {} (the file has {n})", ch + 1))?;
            *slot = value.trim().to_string();
            self.chnames_edited = true;
            return Ok(());
        }
        if let Some(key) = self.xmp_key(field) {
            let (ns, name) = key?;
            if let Some(why) = &self.xmp_problem {
                return Err(format!("the file's XMP packet could not be read ({why}); it is kept as it is"));
            }
            let mut x = self.xmp.clone().unwrap_or_else(Xmp::empty);
            if x.set(&ns, &name, value)? {
                self.xmp = Some(x);
                self.xmp_edited = true;
            }
            return Ok(());
        }
        if let Some(id) = info_id(field) {
            if value.contains('\0') {
                return Err(format!("{field} cannot hold a zero byte"));
            }
            self.info.set(id, value);
            self.info_edited = true;
            return Ok(());
        }
        if !FIELDS.contains(&field) {
            return Err(format!("no metadata field {field:?}; the fields are {}", FIELDS.join(", ")));
        }
        let limit = |max: usize| -> Result<(), String> {
            if !value.is_ascii() {
                return Err(format!("{field} takes ASCII text only"));
            }
            if value.len() > max {
                return Err(format!("{field} takes at most {max} characters"));
            }
            Ok(())
        };
        let mut b = self.bext.clone().unwrap_or_default();
        match field {
            "description" => {
                limit(256)?;
                b.description = value.to_string();
            }
            "originator" => {
                limit(32)?;
                b.originator = value.to_string();
            }
            "originator_reference" => {
                limit(32)?;
                b.originator_reference = value.to_string();
            }
            "origination_date" => {
                if !value.is_empty() && !is_pattern(value, b"dddd-dd-dd") {
                    return Err("origination_date is yyyy-mm-dd".to_string());
                }
                b.origination_date = value.to_string();
            }
            "origination_time" => {
                if !value.is_empty() && !is_pattern(value, b"dd:dd:dd") {
                    return Err("origination_time is hh:mm:ss".to_string());
                }
                b.origination_time = value.to_string();
            }
            "time_reference" => b.time_reference = value.trim().parse().map_err(|_| "time_reference is a whole number of samples".to_string())?,
            _ => {
                if !value.is_ascii() {
                    return Err("coding_history takes ASCII text only".to_string());
                }
                b.coding_history = value.to_string();
            }
        }
        self.bext = Some(b);
        Ok(())
    }
}
