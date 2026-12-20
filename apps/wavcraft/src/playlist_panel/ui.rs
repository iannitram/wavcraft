//! egui panel rendering for the Playlist panel.

use wavcraft_core::{Markers, format_time};

use super::{PanelOut, PlaylistUi};

impl PlaylistUi {
    pub fn panel(&mut self, ui: &mut egui::Ui, markers: &Markers, rate: u32) -> PanelOut {
        let mut out = PanelOut::default();
        ui.separator();
        ui.heading("Playlist");
        let ranges: Vec<(usize, &wavcraft_core::Marker)> = markers.iter().enumerate().filter(|(_, m)| !m.is_point()).collect();
        ui.horizontal(|ui| {
            let label = ranges.iter().find(|(i, _)| *i == self.add_index).map_or("Pick a range".to_string(), |(_, m)| m.name.clone());
            egui::ComboBox::from_id_salt("playlist-add").selected_text(label).show_ui(ui, |ui| {
                for (i, m) in &ranges {
                    ui.selectable_value(&mut self.add_index, *i, &m.name);
                }
            });
            if ui.add_enabled(ranges.iter().any(|(i, _)| *i == self.add_index), egui::Button::new("Add")).clicked()
                && let Some(id) = markers.id_at(self.add_index)
            {
                self.list.add(id, 1);
            }
        });
        let mut remove = None;
        let mut mv: Option<(usize, usize)> = None;
        let mut loops: Option<(usize, u32)> = None;
        let count = self.list.len();
        for (row, item) in self.list.items().iter().enumerate() {
            ui.horizontal(|ui| {
                let (name, span) = markers.iter().find(|m| m.id == item.marker).map_or(("(deleted marker)".to_string(), String::new()), |m| {
                    (m.name.clone(), format!("{} – {}", format_time(m.start as usize, rate), format_time(m.end as usize, rate)))
                });
                let picked = self.pick == Some(row);
                if ui.selectable_label(picked, format!("{}. {name}  {span}", row + 1)).clicked() {
                    self.pick = Some(row);
                }
                let mut n = item.loops;
                if ui.add(egui::DragValue::new(&mut n).range(1..=wavcraft_core::playlist::MAX_LOOPS).prefix("x ")).changed() {
                    loops = Some((row, n));
                }
                if ui.add_enabled(row > 0, egui::Button::new("↑")).clicked() {
                    mv = Some((row, row - 1));
                }
                if ui.add_enabled(row + 1 < count, egui::Button::new("↓")).clicked() {
                    mv = Some((row, row + 1));
                }
                if ui.button("✕").clicked() {
                    remove = Some(row);
                }
            });
        }
        if let Some((r, n)) = loops {
            self.list.set_loops(r, n);
        }
        if let Some((a, b)) = mv {
            self.list.move_item(a, b);
            self.pick = Some(b);
        }
        if let Some(r) = remove {
            self.list.remove(r);
            self.pick = None;
        }
        ui.horizontal(|ui| {
            if self.running() {
                if ui.button("■ Stop playlist").clicked() {
                    out.stop = true;
                }
            } else if ui.add_enabled(!self.list.is_empty(), egui::Button::new("▶ Play playlist")).clicked() {
                out.play = true;
            }
        });
        out
    }
}
