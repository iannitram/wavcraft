#!/usr/bin/env python3
"""Locked check for S5.8 / #1700: provenance, notices and the README pins.

Run from anywhere:

    python3 tools/checks/s5-8-provenance.py

It exits non-zero and prints one FAIL line for every part that is wrong:

  1. PEERS.md names the imported code: BurningTreeC/faderframe at a5bb740 for
     transcript/align.rs, and itsnotaboutthecell/toaster for cut_edges.rs.
  2. tools/notices.py carries the cut_edges.rs MIT notice and
     `python3 tools/notices.py --check` passes.
  3. README.md shows the SoundCraft commit pinned in Cargo.toml and lists the
     subcommands the same way apps/wavcraft/src/cli.rs does.
"""

import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


def read(path):
    with open(os.path.join(ROOT, path), encoding="utf-8") as f:
        return f.read()


def imported_code_rows():
    """The rows of PEERS.md's 'Imported code' table, as lists of cells."""
    text = read("PEERS.md")
    rows = []
    for line in text.splitlines():
        line = line.strip()
        if line.startswith("|") and not set(line) <= set("|-: "):
            rows.append([c.strip() for c in line.strip("|").split("|")])
    return rows


def peers_names(repo, source_file, commit=None):
    for cells in imported_code_rows():
        if len(cells) < 2:
            continue
        here, source = cells[0], cells[1]
        if (
            source_file in here
            and repo in source
            and (commit is None or commit in source)
        ):
            return True
    return False


def check_peers():
    missing = []
    if not peers_names("BurningTreeC/faderframe", "transcript/align.rs", "a5bb740"):
        missing.append("BurningTreeC/faderframe a5bb740 for transcript/align.rs")
    if not peers_names("itsnotaboutthecell/toaster", "cut_edges.rs"):
        missing.append("itsnotaboutthecell/toaster for cut_edges.rs")
    return missing


def check_notices():
    missing = []
    source = read(os.path.join("tools", "notices.py"))
    for needle, what in [
        ("cut_edges.rs", "an entry for cut_edges.rs"),
        ("toaster", "the toaster credit"),
        ("Permission is hereby granted", "the MIT permission text"),
    ]:
        if needle not in source:
            missing.append(f"tools/notices.py has no {what}")
    run = subprocess.run(
        [sys.executable, os.path.join(ROOT, "tools", "notices.py"), "--check"],
        capture_output=True,
        text=True,
    )
    if run.returncode != 0:
        tail = (run.stdout + run.stderr).strip().splitlines()[-3:]
        missing.append("tools/notices.py --check failed: " + " / ".join(tail))
    return missing


def check_readme():
    missing = []
    cargo = read("Cargo.toml")
    revs = re.findall(
        r'^\s*soundcraft-[a-z0-9-]+\s*=.*?\brev\s*=\s*"([0-9a-f]{7,40})"',
        cargo,
        re.MULTILINE,
    )
    readme = read("README.md")
    if not revs:
        missing.append("Cargo.toml has no soundcraft rev")
    elif len(set(revs)) != 1:
        missing.append(
            "the soundcraft revs in Cargo.toml differ: " + ", ".join(sorted(set(revs)))
        )
    elif revs[0] not in readme:
        missing.append(
            f"README.md does not show the SoundCraft pin {revs[0]} from Cargo.toml"
        )

    cli = read(os.path.join("apps", "wavcraft", "src", "cli.rs"))
    found = re.search(
        r"fn is_subcommand_name\b.*?matches!\(\s*text\s*,(.*?)\)", cli, re.DOTALL
    )
    if found is None:
        missing.append("apps/wavcraft/src/cli.rs has no is_subcommand_name list")
    else:
        subs = re.findall(r'"([^"]+)"', found.group(1))
        wanted = "Subcommands: " + ", ".join(f"`{s}`" for s in subs)
        if wanted not in readme:
            missing.append(f"README.md does not list the subcommands as '{wanted}'")
    return missing


def main():
    failures = 0
    for name, check in [
        ("PEERS.md provenance", check_peers),
        ("tools/notices.py", check_notices),
        ("README.md pins", check_readme),
    ]:
        missing = check()
        if missing:
            failures += 1
            for m in missing:
                print(f"FAIL: {name}: {m}")
        else:
            print(f"ok: {name}")
    if failures:
        print(f"FAIL: {failures} of 3 parts of the S5.8 check failed")
        return 1
    print("PASS: S5.8 provenance, notices and README pins")
    return 0


if __name__ == "__main__":
    sys.exit(main())
