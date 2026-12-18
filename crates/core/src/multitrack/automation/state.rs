//! JSON and control-channel state serialization for per-track automation lanes.

use serde_json::json;
use soundcraft_model::{AutoParam, TrackId};

use super::Multitrack;

impl Multitrack {
    /// The automation of every audio track as JSON: `{track name: {param: [[seconds, value]…]}}`.
    pub fn automation_json(&self) -> serde_json::Value {
        let rate = self.session.sample_rate;
        let mut out = serde_json::Map::new();
        for t in self.session.tracks.iter().filter(|t| t.kind == soundcraft_model::TrackKind::Audio) {
            let mut lanes = serde_json::Map::new();
            for l in &t.automation {
                let pts: Vec<_> = l.points.iter().map(|p| json!([rate.seconds(p.at), p.value])).collect();
                lanes.insert(l.param.label(), json!(pts));
            }
            out.insert(t.name.clone(), serde_json::Value::Object(lanes));
        }
        serde_json::Value::Object(out)
    }

    /// The state line for `AUTO state`: every track's lanes, and which lanes are showing.
    pub fn automation_state(&self, shown: &[(TrackId, AutoParam)]) -> String {
        let shown: serde_json::Map<String, serde_json::Value> =
            shown.iter().filter_map(|(id, p)| self.session.track(*id).map(|t| (t.name.clone(), json!(p.label())))).collect();
        json!({"lanes": self.automation_json(), "shown": shown}).to_string()
    }
}
