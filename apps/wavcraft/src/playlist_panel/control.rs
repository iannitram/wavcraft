//! The `PLAYLIST` control verb and status formatting for the playlist panel.

use wavcraft_core::Markers;

use super::PlaylistUi;

impl PlaylistUi {
    /// `OK items=<n> list=<marker index>x<loops>;… running=<0|1> next=<k>/<total> played=<a-b>;…`
    pub fn state_line(&self, markers: &Markers) -> String {
        let items: Vec<String> = self
            .list
            .items()
            .iter()
            .map(|it| format!("{}x{}", markers.index_of(it.marker).map_or("-".to_string(), |i| i.to_string()), it.loops))
            .collect();
        let (next, total) = self.run.as_ref().map_or((0, 0), |r| (r.next, r.seq.len()));
        let played: Vec<String> = self.played.iter().map(|r| format!("{}-{}", r.start, r.end)).collect();
        format!(
            "OK items={} list={} running={} next={next}/{total} played={}",
            self.list.len(),
            items.join(";"),
            u8::from(self.running()),
            played.join(";")
        )
    }

    /// The `PLAYLIST` control verb, except `play` (which needs the player's window).
    pub fn control(&mut self, rest: &str, markers: &Markers, frames: u64) -> String {
        const USAGE: &str =
            "ERR PLAYLIST add <marker> [loops=<n>] | move <i> <j> | remove <i> | loops <i> <n> | play | stop | clear | state | sequence";
        let words: Vec<&str> = rest.split_whitespace().collect();
        let num = |i: usize| words.get(i).and_then(|w| w.trim_start_matches("loops=").parse::<usize>().ok());
        match words.first().copied().unwrap_or("") {
            "add" => {
                let Some(i) = num(1) else { return USAGE.to_string() };
                let Some(m) = markers.id_at(i) else { return format!("ERR no marker {i} (there are {})", markers.len()) };
                if markers.iter().nth(i).is_some_and(|m| m.is_point()) {
                    return "ERR a point marker has no range to play".to_string();
                }
                let loops = if words.len() > 2 { num(2) } else { Some(1) };
                let Some(loops) = loops.filter(|n| *n >= 1) else { return USAGE.to_string() };
                self.list.add(m, loops as u32);
                format!("OK items={}", self.list.len())
            }
            "move" => match (num(1), num(2)) {
                (Some(a), Some(b)) if self.list.move_item(a, b) => "OK".to_string(),
                (Some(_), Some(_)) => format!("ERR no such position (there are {} items)", self.list.len()),
                _ => USAGE.to_string(),
            },
            "remove" => match num(1) {
                Some(i) if self.list.remove(i) => "OK".to_string(),
                Some(i) => format!("ERR no item {i}"),
                None => USAGE.to_string(),
            },
            "loops" => match (num(1), num(2)) {
                (Some(i), Some(n)) if n >= 1 && self.list.set_loops(i, n as u32) => "OK".to_string(),
                (Some(_), Some(_)) => "ERR no such item, or loops below 1".to_string(),
                _ => USAGE.to_string(),
            },
            "stop" => {
                self.cancel();
                "OK".to_string()
            }
            "clear" => {
                self.list.clear();
                self.cancel();
                "OK".to_string()
            }
            "state" => self.state_line(markers),
            "sequence" => {
                let seq = self.list.sequence(markers, frames);
                let body: Vec<String> = seq.iter().map(|r| format!("{}-{}", r.start, r.end)).collect();
                format!("OK count={} {}", seq.len(), body.join(";"))
            }
            _ => USAGE.to_string(),
        }
    }
}
