#!/usr/bin/env bash
# Locked check for #980: a click on a clip box selects that clip (sel_clip), and the rest is unchanged.
# Updated for Audition parity (#1706/#1709, owner rulings 2026-12-09): per-tool click branches, a right-press
# or drag start also selects the clip, and the clip menu item is Audition's "Edit Source File".
# Run from the repo root: bash tools/checks/980-click-selects-clip.sh
set -u
cd "$(git rev-parse --show-toplevel)"
python3 - <<'PY' || exit 1
import re, sys
src = open("apps/wavcraft/src/multitrack_ui.rs").read()
bad = []

def block(text, head):
    i = text.find(head)
    if i < 0:
        return None
    j = text.index("{", i)
    depth = 0
    for k in range(j, len(text)):
        depth += (text[k] == "{") - (text[k] == "}")
        if depth == 0:
            return text[j:k + 1]
    return None

# the selecting handler is `if cresp.clicked() {`; skip tool branches such as the Razor one (`if cresp.clicked()` then `&& let`)
m = re.search(r"if cresp\.clicked\(\) \{", src)
clip_click = block(src[m.start():], "if cresp.clicked()") if m else None
if clip_click is None:
    bad.append("no `if cresp.clicked() {` block in multitrack_ui.rs")
elif "self.sel_clip = Some((id, c.id));" not in clip_click:
    bad.append("`if cresp.clicked()` must set `self.sel_clip = Some((id, c.id));`")
elif "self.selected = Some(id);" not in clip_click:
    bad.append("`if cresp.clicked()` must still set `self.selected = Some(id);`")
lane = block(src, "if (lane_resp.clicked() || lane_resp.drag_started()")
if lane is None or "self.sel_clip = None;" not in lane:
    bad.append("an empty-lane click (Move tool) must still clear sel_clip inside the lane click handler")
if src.count("self.sel_clip = Some((id, c.id));") < 1:
    bad.append("a click on a clip must set `self.sel_clip = Some((id, c.id));`")
dbl = block(src, "if cresp.double_clicked()")
if dbl is None or "self.edit_request = Some((id, ci + 1));" not in dbl:
    bad.append("double-click must still set edit_request = Some((id, ci + 1))")
menu = open("apps/wavcraft/src/multitrack_ui/menu.rs").read()
if '"Edit Source File"' not in menu or "MtCmd::EditSource" not in menu:
    bad.append("the right-click clip menu must keep `Edit Source File` (Audition's name)")
for b in bad:
    print("FAIL:", b)
sys.exit(1 if bad else 0)
PY
[ $? -eq 0 ] || exit 1
cargo check -p wavcraft -q || { echo "FAIL: cargo check -p wavcraft"; exit 1; }
echo "PASS: #980 locked check"
