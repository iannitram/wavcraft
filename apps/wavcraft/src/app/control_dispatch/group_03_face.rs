//! Control-channel dispatch handlers for `FACE`, `STEP`, `STEPTOOL`.

use crate::app::*;

impl WaveApp {
    /// Dispatch control-channel commands: `FACE`, `STEP`, `STEPTOOL`.
    pub(in crate::app) fn control_dispatch_group_03_face(&mut self, cmd: &str, rest: &str, ctx: &egui::Context) -> String {
        match cmd {
            // `FACE studio|podcast`: switch the interface's face and keep it in the settings file.
            "FACE" => match settings::Face::from_name(rest.trim()) {
                Some(face) => self.set_face(face).map_or_else(|e| format!("ERR {e}"), |()| format!("OK face={}", face.name())),
                None => "ERR FACE studio|podcast".to_string(),
            },
            // `STEP <name>`: move the Podcast face's step bar (M1.5). The studio face has no steps,
            // and an unknown name leaves the step where it was.
            "STEP" => {
                if self.face != settings::Face::Podcast {
                    "ERR STEP needs the Podcast face".to_string()
                } else {
                    match faces::Step::from_name(rest.trim()) {
                        Some(step) => {
                            self.step = step;
                            format!("OK step={}", step.name())
                        }
                        None => "ERR STEP record|clean|check|publish".to_string(),
                    }
                }
            }
            // `STEPTOOL <tool name>`: run a tool of the Podcast face's current step (M1.5). A tool
            // of another step, or of no step, answers ERR and leaves the document alone.
            "STEPTOOL" => {
                let name = rest.trim();
                if self.face != settings::Face::Podcast {
                    "ERR STEPTOOL needs the Podcast face".to_string()
                } else {
                    match faces::step_of(name) {
                        Some(step) if step == self.step => match self.run_step_tool(name, ctx) {
                            Ok(()) => format!("OK step={} tool={}", self.step.name(), name),
                            Err(e) => format!("ERR {e}"),
                        },
                        Some(step) => format!("ERR {name} is a {} tool; the step is {}", step.name(), self.step.name()),
                        None => format!("ERR no tool named {name:?} in the Podcast steps"),
                    }
                }
            }
            _ => format!("ERR unknown request {cmd:?}"),
        }
    }
}
