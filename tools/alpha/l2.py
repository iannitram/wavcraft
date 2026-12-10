#!/usr/bin/env python3
"""L2.3 transcript playhead tracking; run against a release wavcraft binary.

    python3 tools/alpha/l2.py --exe <release build>

With the fake speech engine on a 65 s file the words sit at 48000-72000,
1488000-1512000 and 2928000-2952000. This checks the three things L2.3 adds:

  - `TRANSCRIPT click 1` puts the cursor on word 1's start (STATE cursor_frame=1488000);
  - during `PLAY 50000 70000`, inside word 0, `TRANSCRIPT state` reports current=0;
  - stopped at frame 0, a gap before the first word, it reports current=-.
"""
import argparse
import os
import re
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import wave

PORT = 47230
RATE = 48_000


def make_wav(path, seconds):
    # One 16 384-frame chunk of a repeating ramp, written as many times as the length needs.
    chunk_frames = 16_384
    chunk = bytearray()
    for i in range(chunk_frames):
        value = int(5000 * ((i % 97) / 48 - 1))
        chunk.extend(struct.pack("<hh", value, value))
    total = seconds * RATE
    full, rest = divmod(total, chunk_frames)
    with wave.open(path, "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(RATE)
        for _ in range(full):
            out.writeframesraw(chunk)
        if rest:
            out.writeframesraw(bytes(chunk[: rest * 4]))


class Control:
    def __init__(self, token):
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            try:
                self.sock = socket.create_connection(("127.0.0.1", PORT), timeout=10)
                break
            except OSError:
                time.sleep(.1)
        else:
            raise RuntimeError("control channel did not start")
        self.file = self.sock.makefile("rw", encoding="utf-8")
        assert self.ask("TOKEN " + token) == "OK"

    def ask(self, line):
        self.file.write(line + "\n")
        self.file.flush()
        answer = self.file.readline().strip()
        if answer.startswith("ERR"):
            raise RuntimeError(answer)
        return answer

    def transcript_state(self):
        answer = self.ask("TRANSCRIPT state")
        return dict(field.split("=", 1) for field in answer.split()[1:] if "=" in field)


def field(line, name):
    m = re.search(rf"(?:^|\s){re.escape(name)}=(\S+)", line)
    return m.group(1) if m else None


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    exe = os.path.abspath(parser.parse_args().exe)
    work = tempfile.mkdtemp(prefix="l2.")  # system temp, never the repo root; removed in finally
    proc = None
    try:
        good = os.path.join(work, "speech65.wav")
        make_wav(good, 65)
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
            WAVCRAFT_FAKE_SPEECH="1",
        )
        proc = subprocess.Popen([exe, good], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 60
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            time.sleep(.1)
        c = Control(open(token_path, encoding="utf-8").read().strip())
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            state = c.ask("STATE")
            if "frames=3120000 " in state and "busy=0" in state:
                break
            time.sleep(.1)
        else:
            raise AssertionError("the 65 s file did not finish opening")

        # Transcribe so the three words exist to click and to track.
        c.ask("TRANSCRIPT run")
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            st = c.transcript_state()
            if st.get("running") == "0" and st.get("words") == "3" and st.get("first") == "48000-72000":
                break
            time.sleep(.05)
        assert st.get("running") == "0" and st.get("words") == "3" and st.get("first") == "48000-72000", st
        print("PASS 65 s file transcribes to 3 words", st)

        # 0. The transcript lane: view 0..96000 shows word 0, and its box runs from half to
        # three quarters of the reported lane width (L2.6).
        assert c.ask("NAV 0 96000").startswith("OK"), "the view is set to frames 0..96000"
        lane = c.ask("TRANSCRIPT lane")
        width = int(field(lane, "width") or 0)
        first = field(lane, "first")
        assert width > 0 and field(lane, "boxes") == "1" and first, lane
        x0, x1 = (int(part) for part in first.split("-"))
        assert abs(x0 - width // 2) <= 1 and abs(x1 - width * 3 // 4) <= 1, lane
        print("PASS TRANSCRIPT lane boxes=1 first=%d-%d of %d" % (x0, x1, width), lane)

        # 1. click word 1: the cursor lands on its start frame and playback is left alone.
        click = c.ask("TRANSCRIPT click 1")
        assert "start=1488000" in click, click
        state = c.ask("STATE")
        assert field(state, "cursor_frame") == "1488000", state
        print("PASS TRANSCRIPT click 1 moves the cursor to 1488000", click)

        # 2. during a play inside word 0, current tracks the word under the playhead.
        c.ask("PLAY 50000 70000")
        time.sleep(.05)
        deadline = time.monotonic() + 3
        seen = None
        while time.monotonic() < deadline:
            st = c.transcript_state()
            if st.get("current") == "0":
                seen = st
                break
            time.sleep(.01)
        assert seen is not None, "current=0 was not seen during PLAY 50000 70000"
        print("PASS current=0 during PLAY 50000 70000", seen)

        # 3. stopped at frame 0, a gap before the first word: current is -.
        c.ask("ACTION view.cursorToStart")
        deadline = time.monotonic() + 3
        st = None
        while time.monotonic() < deadline:
            st = c.transcript_state()
            if st.get("current") == "-":
                break
            time.sleep(.01)
        assert st.get("current") == "-", st
        print("PASS current=- stopped at frame 0", st)

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()