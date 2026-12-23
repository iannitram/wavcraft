//! The `UI` control verbs (S6.1): find a drawn label and click, hover or press keys on the real
//! widgets, so a scripted capture can open the menus, submenus and dialogs no other verb reaches.
//!
//! `UI state` → `OK pending=<n> frame=<n>`; `UI find|click|hover|rclick <label>` (`*` at the end
//! matches a prefix, `#<n> ` in front picks the nth match; the topmost match otherwise) → `OK <x> <y>`;
//! `UI click_at|hover_at|rclick_at <x> <y>` (points); `UI key <name>`; `UI size <w> <h>` (points);
//! `UI open rawimport <path>` (the Import Raw Data dialog, whose menu entry asks the system first);
//! `UI open speechmodel` (the model download prompt, which needs the `whisper` feature).
//!
//! The drawn text is copied only for [`KEEP`] passes after a `UI` line (and while input is queued).
//! An idle window draws nothing, so the last copy stays good; one that kept drawing drops it, and
//! the next `find` or click then asks to be sent again. Scripts and MCP cannot send these verbs
//! (`wavcraft_automation::Request::parse`).

use std::collections::VecDeque;

use egui::{Event, Modifiers, PointerButton, Pos2, Rect, ViewportCommand, ViewportId, pos2};

/// How many passes after a `UI` line the drawn text is still copied.
const KEEP: u32 = 120;

/// Injects queued input into the main window and remembers the text its last pass drew.
#[derive(Default)]
pub(super) struct UiDriver {
    queue: VecDeque<Event>,
    texts: Vec<(String, Rect)>,
    frames: u64,
    /// Passes still to copy the drawn text of.
    keep: u32,
    /// Whether `texts` is what the last pass drew.
    current: bool,
}

impl egui::Plugin for UiDriver {
    /// The profiling name.
    fn debug_name(&self) -> &'static str {
        "wavcraft-ui-driver"
    }

    /// One queued event per pass, so a press and its release land in different frames.
    fn input_hook(&mut self, ctx: &egui::Context, input: &mut egui::RawInput) {
        if input.viewport_id == ViewportId::ROOT
            && let Some(event) = self.queue.pop_front()
        {
            input.events.push(event);
            ctx.request_repaint();
        }
    }

    /// Keep the visible text of the pass; the main window's output comes after any child's.
    fn output_hook(&mut self, _ctx: &egui::Context, output: &mut egui::FullOutput) {
        self.texts.clear();
        self.frames += 1;
        self.current = self.keep > 0 || !self.queue.is_empty();
        if !self.current {
            return;
        }
        self.keep = self.keep.saturating_sub(1);
        for clipped in &output.shapes {
            collect(&clipped.shape, clipped.clip_rect, &mut self.texts);
        }
    }
}

/// Every text shape inside `shape` that shows within `clip`, back to front.
fn collect(shape: &egui::Shape, clip: Rect, out: &mut Vec<(String, Rect)>) {
    match shape {
        egui::Shape::Vec(shapes) => shapes.iter().for_each(|s| collect(s, clip, out)),
        egui::Shape::Text(text) => {
            let rect = text.visual_bounding_rect();
            if clip.intersects(rect) {
                out.push((text.galley.text().trim().to_string(), rect));
            }
        }
        _ => {}
    }
}

impl UiDriver {
    /// The centre of the text `label` names (see the module doc for `*` and `#<n>`).
    fn find(&self, label: &str) -> Option<Pos2> {
        let (nth, label) = match label.strip_prefix('#').and_then(|l| l.split_once(' ')) {
            Some((n, rest)) => (n.parse::<usize>().ok(), rest),
            None => (None, label),
        };
        let hit = |text: &str| label.strip_suffix('*').map_or(text == label, |start| text.starts_with(start));
        let mut matches = self.texts.iter().filter(|(t, _)| hit(t));
        let found = match nth {
            Some(n) => matches.nth(n),
            None => matches.next_back(),
        };
        found.map(|(_, rect)| rect.center())
    }

    /// Queue the pointer going to `at`, then a press and release of `button`, if any.
    fn pointer(&mut self, at: Pos2, button: Option<PointerButton>) {
        self.queue.push_back(Event::PointerMoved(at));
        if let Some(button) = button {
            for pressed in [true, false] {
                self.queue.push_back(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::NONE });
            }
        }
    }

    /// Answer the words after `UI`, but for `open` (which needs the app).
    pub(super) fn command(&mut self, ctx: &egui::Context, rest: &str) -> String {
        let (verb, arg) = rest.split_once(' ').unwrap_or((rest, ""));
        let mut numbers = arg.split_whitespace().map(|w| w.parse::<f32>().ok().filter(|v| v.is_finite()));
        let mut pair = || Some(pos2(numbers.next()??, numbers.next()??));
        let button = match verb.trim_end_matches("_at") {
            "click" => Some(PointerButton::Primary),
            "rclick" => Some(PointerButton::Secondary),
            _ => None,
        };
        self.keep = KEEP;
        if !self.current {
            ctx.request_repaint(); // draw a pass, so that asking again finds the text
        }
        let answer = match verb {
            "state" => return format!("OK pending={} frame={}", self.queue.len(), self.frames),
            "find" | "click" | "rclick" | "hover" if !self.current => Err("the screen text is not read yet: ask again".to_string()),
            "find" | "click" | "rclick" | "hover" => self.find(arg).ok_or_else(|| format!("no text {arg:?} on screen")),
            "click_at" | "rclick_at" | "hover_at" => pair().ok_or_else(|| format!("UI {verb} <x> <y>")),
            "size" => {
                let Some(size) = pair().filter(|s| (200.0..=8000.0).contains(&s.x) && (200.0..=8000.0).contains(&s.y)) else {
                    return "ERR UI size <w> <h> (200 to 8000)".to_string();
                };
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::OuterPosition(Pos2::ZERO));
                ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::InnerSize(size.to_vec2()));
                return "OK".to_string();
            }
            "key" => {
                let Some(key) = egui::Key::from_name(arg.trim()) else { return "ERR UI key <name>".to_string() };
                for pressed in [true, false] {
                    self.queue.push_back(Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE });
                }
                ctx.request_repaint();
                return "OK".to_string();
            }
            _ => return "ERR UI state|find|click|hover|rclick|click_at|hover_at|rclick_at|key|size|open".to_string(),
        };
        match answer {
            Ok(at) => {
                if verb != "find" {
                    self.pointer(at, button);
                    ctx.request_repaint();
                }
                format!("OK {:.0} {:.0}", at.x, at.y)
            }
            Err(why) => format!("ERR {why}"),
        }
    }
}

#[cfg(test)]
mod tests;
