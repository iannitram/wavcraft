#!/usr/bin/env python3
"""L4.4 `FILLERS` control verb check; run against a release wavcraft binary.

    python3 tools/alpha/l4.py --exe <release build>

A 30 s 48 kHz file is written with a transcript sidecar of seven words: three
fillers ("um", "uh", "umm") and one 2.0 s gap before "end". Opening it must let
`FILLERS list` count them, `FILLERS remove all` remove the fillers as one step,
and `FILLERS shorten 500` keep 0.5 s of the pause, removing 72,000 frames.
"""

import argparse
import json
import os
import re
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import wave

PORT = 47199
RATE = 48_000
FRAMES = 30 * RATE
PAUSE = 2 * RATE
# Near-silence reaches this far either side of a filler word, matching l4_4_fillers_tests.rs.
SILENCE_PAD = 480


def make_wav(path):
    # A quiet ramp for speech, and near-silence (zeros) around each filler word and through the
    # long pause, matching the fixture in l4_4_fillers_tests.rs: word times are only good to tens
    # of milliseconds, so a real pause around a filler is a little wider than its timestamps.
    quiet = []
    for start, end in ((72_000, 84_000), (96_000, 108_000), (120_000, 132_000)):
        quiet.append(range(start - SILENCE_PAD, end + SILENCE_PAD))
    quiet.append(range(132_000, 132_000 + PAUSE))
    with wave.open(path, "wb") as out:
        out.setnchannels(1)
        out.setsampwidth(2)
        out.setframerate(RATE)
        frames = bytearray()
        for i in range(FRAMES):
            silent = any(i in r for r in quiet)
            value = 0 if silent else 100 * ((i % 100) + 1)
            frames.extend(struct.pack("<h", value))
        out.writeframesraw(frames)


def write_sidecar(path):
    # Seven words with three fillers and one 2.0 s gap before "end".
    words = [
        {"text": "hello", "start": 48_000, "end": 72_000},
        {"text": "um", "start": 72_000, "end": 84_000},
        {"text": "world", "start": 84_000, "end": 96_000},
        {"text": "uh", "start": 96_000, "end": 108_000},
        {"text": "again", "start": 108_000, "end": 120_000},
        {"text": "umm", "start": 120_000, "end": 132_000},
        {"text": "end", "start": 132_000 + PAUSE, "end": 144_000 + PAUSE},
    ]
    with open(path, "w", encoding="utf-8") as out:
        json.dump({"version": 1, "sample_rate": RATE, "words": words}, out)


class Control:
    def __init__(self, token):
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            try:
                self.sock = socket.create_connection(("127.0.0.1", PORT), timeout=10)
                break
            except OSError:
                time.sleep(0.1)
        else:
            raise RuntimeError("control channel did not start")
        self.file = self.sock.makefile("rw", encoding="utf-8")
        assert self.ask("TOKEN " + token) == "OK"

    def ask(self, line):
        self.file.write(line + "\n")
        self.file.flush()
        return self.file.readline().strip()

    def state(self):
        return self.ask("STATE")


def field(line, name):
    m = re.search(rf"(?:^|\s){re.escape(name)}=(\S+)", line)
    return m.group(1) if m else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    exe = os.path.abspath(parser.parse_args().exe)
    work = tempfile.mkdtemp(
        prefix="l4."
    )  # system temp, never the repo root; removed in finally
    proc = None
    try:
        wav = os.path.join(work, "episode.wav")
        make_wav(wav)
        write_sidecar(wav + ".transcript.json")
        home = os.path.join(work, "home")
        os.makedirs(home)
        token_path = os.path.join(work, "token")
        env = dict(
            os.environ,
            HOME=home,
            WAVCRAFT_CONTROL_PORT=str(PORT),
            WAVCRAFT_CONTROL_TOKEN_FILE=token_path,
            WAVCRAFT_SESSION_DIR=os.path.join(work, "sessions"),
            WAVCRAFT_NO_AUDIO="1",
        )
        proc = subprocess.Popen(
            [exe], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        deadline = time.monotonic() + 60
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            time.sleep(0.1)
        c = Control(open(token_path, encoding="utf-8").read().strip())

        assert c.ask("OPEN " + wav) == "OK", "OPEN the 30 s file"
        deadline = time.monotonic() + 120
        state = c.state()
        while time.monotonic() < deadline:
            state = c.state()
            if "frames=1440000 " in state and "busy=0" in state:
                break
            time.sleep(0.1)
        else:
            raise AssertionError("the 30 s file did not finish opening: " + state)

        answer = c.ask("FILLERS list")
        assert answer == "OK fillers=3 pauses=1", answer
        print("PASS FILLERS list gives fillers=3 pauses=1", answer)

        steps0 = int(field(c.state(), "steps"))
        answer = c.ask("FILLERS remove all")
        assert answer == "OK removed=3", answer
        steps1 = int(field(c.state(), "steps"))
        assert steps1 == steps0 + 1, f"remove all is one step: {steps0} -> {steps1}"
        answer = c.ask("FILLERS list")
        assert answer == "OK fillers=0 pauses=1", answer
        print("PASS FILLERS remove all removes 3 fillers in one step", answer)

        frames0 = int(field(c.state(), "frames"))
        answer = c.ask("FILLERS shorten 500")
        assert answer == "OK removed_frames=72000", answer
        frames1 = int(field(c.state(), "frames"))
        assert frames0 - frames1 == 72_000, (
            f"shorten 500 removes 72000 frames: {frames0} -> {frames1}"
        )
        print("PASS FILLERS shorten 500 removes 72000 frames", answer)

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
