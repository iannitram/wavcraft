# Audition 2025 markers: observed behaviour

How markers behave in Audition's Waveform editor and Markers panel, written in our own words
from the running program (2026-12-09). Each item says what WavCraft has to match. Command names
are Audition's short labels.

## Making markers

- **Add Cue Marker (M)** at the playhead makes a point marker. With a time selection, the same
  key makes a range marker over the selection. Its type is still Cue, and Start, End and
  Duration are all filled in.
- New markers are numbered: Marker 01, Marker 02, and so on.
- **Shift+M** makes a CD-track marker, numbered separately as CD Track 01, 02 and so on.
- The marker types are Cue, Subclip, CD Track and Cart Timer. WavCraft needs Cue and Subclip at
  least. CD and cart-timer markers belong to features v1 leaves out.

## On the timeline

- Markers sit in a lane above the time ruler.
- A point marker shows a flag and its name.
- A range marker shows a handle at each end with the name, and the span between is shaded.
- Right-clicking a marker offers:
  - delete, rename, and show it in the Markers panel;
  - convert a point to a range, or a range to a point;
  - change its type;
  - send a range marker on to the playlist or to a multitrack session. These are greyed out for
    point markers.

## The Markers panel

- Columns: Name, Start, End, Duration, Type (editable through a menu) and Description.
- Toolbar:
  - add a marker;
  - delete the selected markers;
  - merge the selected markers;
  - put the selected ranges in the playlist;
  - export the audio of each selected range as its own file;
  - send the selection to a multitrack session;
  - a search box;
  - a switch to show the markers of all open files.
- The panel menu sets whether search matches case, the default marker name, and how markers are
  displayed.
- Right-clicking a row adds: delete all markers, change type, export the selected markers to a
  CSV file, and import markers from a file.

## Menu commands and keys

| Action | Key |
|---|---|
| Add Cue Marker | M (also F8, Shift+8, numeric-keypad *) |
| Add Cue Point Marker (always a point) | Ctrl+F8, Ctrl+Shift+8, Ctrl+* (Num) |
| Add Cue Range Marker | Ctrl+Shift+M, Ctrl+Shift+F8, Ctrl+Shift+* (Num) |
| Add CD Track Marker (out of v1 scope) | Shift+M, Shift+F8 |
| Rename Selected Marker | /, or / on the numeric keypad |
| Delete Selected Markers | Ctrl+0 |
| Delete All Markers | Ctrl+Alt+0 |
| Move Playhead to Next / Previous | Alt+Right / Alt+Left |
| Move Playhead to Next / Previous Marker | Ctrl+Alt+Right / Ctrl+Alt+Left |
| Show the Markers panel | Alt+8 |

Add Subclip Marker has no key. Add Cart Timer Marker is C, but cart timers are out of scope.

## Related editing that uses markers

- **Snapping** (S toggles it) can snap to markers, to a coarse or fine ruler, to clips, loops,
  zero crossings and frames. Snap to markers and the coarse ruler are on by default.
- **Zero Crossings** moves the selection edges to the nearest zero crossing:

  | Action | Key |
  |---|---|
  | Both edges inward | Shift+I |
  | Both edges outward | Shift+O |
  | Left edge left | Shift+H |
  | Left edge right | Shift+J |
  | Right edge left | Shift+K |
  | Right edge right | Shift+L |
