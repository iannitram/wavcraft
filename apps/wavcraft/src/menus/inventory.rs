//! Test-only inventory of every fixed menu-bar label in a build.

use wavcraft_core::actions::{self, ActionId};
use wavcraft_core::i18n::tr;
use wavcraft_core::panels::{self, PanelSet};
use wavcraft_core::save::{SampleType, SaveFormat};
use wavcraft_core::view::TimeFormat;

use crate::v1::{self, Feature};

use super::{Entry, FAVORITES, SAVE_CONTAINER_FILTERS, TOOLS, bar, effects_extra, favorite_action};

/// Every fixed label the menu bar and its submenus can draw in this build, plus the Window
/// list, Tools panel, rack slot picker, Keyboard Shortcuts list and Save As filters (M5.5).
/// Effect-dialog ellipses are markers, so effects retain their action-table labels.
/// Recent-file names, workspace names, Zoom to Time slot times, language names and Undo/Redo
/// history steps are user data: only their fixed entries and submenu titles are included.
/// Other live values (FFT size, custom frame rate and metronome values) are omitted too.
pub fn bar_labels(release: bool) -> Vec<String> {
    let mut labels: Vec<String> = bar::BAR_ENTRIES.iter().filter(|row| row.offered_in(release)).map(|row| row.label()).collect();
    let panels = PanelSet::for_build(release);
    labels.extend(panels::REGISTRY.iter().filter(|panel| panels.offers(panel.id)).map(|panel| panel.title.to_string()));
    labels.extend(TOOLS.iter().filter(|tool| v1::tool_offered_in(release, tool.name)).map(|tool| tool.label.to_string()));
    labels.extend(crate::app::WaveApp::effects_menu_rows(release).iter().map(|action| action.menu.to_string()));
    labels.extend(crate::rack_panel::slot_effects(release).iter().map(|effect| effect.name().to_string()));
    labels.extend(crate::rack_panel::slot_plugins(release));
    if v1::offered_in(release, Feature::Plugins) {
        // Unlike scanned plugin names, this rack button exists even before a scan has run.
        labels.push("Scan VST3".to_string());
    }
    labels.extend(crate::shortcut_editor::listed(release).map(|command| command.label().to_string()));
    labels.extend(v1::save_formats_in(release, SaveFormat::Wav).iter().map(|format| format.name().to_string()));
    labels.extend(SAVE_CONTAINER_FILTERS.iter().map(|(label, _)| (*label).to_string()));

    // Edit and View use translations; Markers and the grouped Edit items use action.menu.
    for action in actions::TABLE {
        let grouped = matches!(
            action.id,
            ActionId::SelectAll
                | ActionId::DeselectAll
                | ActionId::ClearTimeSelection
                | ActionId::LeftChannel
                | ActionId::RightChannel
                | ActionId::BothChannels
        );
        if (action.name.starts_with("edit.") && !grouped)
            || (action.name.starts_with("view.")
                && !action.name.starts_with("view.time_display.")
                && !action.name.starts_with("view.snap.")
                && !action.name.starts_with("view.zoom.preset."))
            || action.name.starts_with("tool.")
        {
            labels.push(tr(&format!("action.{}", action.name)));
        }
        if action.name.starts_with("marker.")
            || action.name.starts_with("view.snap.")
            || matches!(
                action.id,
                ActionId::SelectAll
                    | ActionId::SelectCurrentView
                    | ActionId::DeselectAll
                    | ActionId::ClearTimeSelection
                    | ActionId::SelectToStart
                    | ActionId::SelectToEnd
                    | ActionId::LeftChannel
                    | ActionId::RightChannel
                    | ActionId::BothChannels
            )
        {
            labels.push(action.menu.to_string());
        }
    }
    labels.extend(effects_extra().into_iter().filter_map(|entry| match entry {
        Entry::Item(item) => Some(item.label.to_string()),
        Entry::Sep => None,
    }));
    labels.extend(FAVORITES.iter().filter(|favorite| favorite_action(favorite).is_some()).map(|favorite| format!("{}…", favorite.label)));
    labels.extend(wavcraft_core::generate::all().iter().map(|generator| format!("{}…", generator.name().trim_start_matches("Generate "))));
    labels.extend([SampleType::Int16, SampleType::Int24, SampleType::Int32, SampleType::Float32].iter().map(|ty| ty.describe().to_string()));
    labels.extend(TimeFormat::ALL.into_iter().map(|format| match format {
        TimeFormat::Custom(_) => format.menu().to_string(),
        _ => format.menu_with_rate(),
    }));
    for slot in 1..=wavcraft_core::view::ZOOM_SLOTS {
        labels.push(format!("Set Slot {slot} from View"));
    }
    // The ungated View submenus implemented in app/spectral.rs.
    labels.extend(
        [
            "menu.frequency_scale",
            "menu.scale.linear",
            "menu.scale.log_above",
            "menu.scale.log_full",
            "menu.reset_frequency_range",
            "menu.spectral_display",
            "menu.resolution_up",
            "menu.resolution_down",
        ]
        .into_iter()
        .map(wavcraft_core::i18n::tr),
    );
    labels.extend(wavcraft_core::settings::SpecWindow::ALL.iter().map(|window| wavcraft_core::i18n::tr(&format!("menu.window.{}", window.name()))));
    labels.extend([40, 60, 80, 100, 120, 140, 160].into_iter().map(|db| wavcraft_core::i18n::tr_args("menu.db_range", &[&db.to_string()])));
    labels
}
