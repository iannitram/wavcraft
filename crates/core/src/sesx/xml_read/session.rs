//! Top-level `.sesx` XML document parser.

mod events;

use quick_xml::Reader;
use quick_xml::events::Event;

use super::types::RawSesx;
use crate::multitrack::MtError;
use crate::sesx::err;

/// Nesting flags tracked while scanning top-level `.sesx` XML events.
#[derive(Default)]
struct ParseState {
    saw_sesx: bool,
    in_session: bool,
    in_session_state: bool,
    in_tracks: bool,
    in_files: bool,
}

/// Parse a complete `.sesx` XML document into a `RawSesx` intermediate representation.
pub(in crate::sesx) fn parse_sesx_xml(text: &str) -> Result<RawSesx, MtError> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut reader = Reader::from_str(text);
    let mut out = RawSesx::default();
    let mut state = ParseState::default();

    loop {
        let before = reader.buffer_position() as usize;
        match reader.read_event().map_err(|err| MtError(format!("invalid .sesx XML: {err}")))? {
            Event::Start(se) => events::handle_start(text, &mut reader, &se, before, &mut state, &mut out)?,
            Event::Empty(se) => events::handle_empty(text, &mut reader, &se, before, &state, &mut out)?,
            Event::End(ee) => match ee.name().as_ref() {
                b"sessionState" => state.in_session_state = false,
                b"tracks" => state.in_tracks = false,
                b"session" => state.in_session = false,
                b"files" => state.in_files = false,
                _ => {}
            },
            Event::Eof => break,
            _ => {}
        }
    }

    if !state.saw_sesx {
        return err("not a valid .sesx XML session (missing <sesx> root element)");
    }
    Ok(out)
}
