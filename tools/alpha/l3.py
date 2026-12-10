#!/usr/bin/env python3
"""L3.5 transcript word-drag selection; run against a release wavcraft binary.

    python3 tools/alpha/l3.py --exe <release build>

With the fake speech engine on a 65 s file the words sit at 48000-72000,
1440000-1464000 and a third word later. This checks the three things L3.5 adds:

  - `TRANSCRIPT select 0 1` sets the time selection to the words' `range_of`
    (48000-1464000), the selection a panel word drag sends through the same verb;
  - `ACTION edit.delete` on that selection raises `steps` by 1 and leaves
    `words=1`, the ordinary edit running on the selection;
  - `ACTION edit.undo` gives the words back (`words=3`).
"""
import argparse
import os
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import wave

PORT = 47196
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

    def steps(self):
        state = self.ask("STATE")
        fields = dict(field.split("=", 1) for field in state.split()[1:] if "=" in field)
        return int(fields["steps"])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    exe = os.path.abspath(parser.parse_args().exe)
    work = tempfile.mkdtemp(prefix="l3.")  # system temp, never the repo root; removed in finally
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

        # Transcribe so the three words exist to select.
        c.ask("TRANSCRIPT run")
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            st = c.transcript_state()
            if st.get("running") == "0" and st.get("words") == "3" and st.get("first") == "48000-72000":
                break
            time.sleep(.05)
        assert st.get("running") == "0" and st.get("words") == "3" and st.get("first") == "48000-72000", st
        print("PASS 65 s file transcribes to 3 words", st)

        # 1. select words 0 and 1: the time selection is their range_of, 48000 to 1464000.
        answer = c.ask("TRANSCRIPT select 0 1")
        assert answer == "OK selection=48000-1464000", answer
        state = c.ask("STATE")
        assert " selection=48000-1464000 " in state, state
        print("PASS TRANSCRIPT select 0 1 selects 48000-1464000", answer)

        # 2. Delete runs on the selection as the ordinary edit: one step, one word left.
        steps_before = c.steps()
        answer = c.ask("ACTION edit.delete")
        assert answer.startswith("OK"), answer
        steps_after = c.steps()
        assert steps_after == steps_before + 1, f"edit.delete is one step: {steps_before} -> {steps_after}"
        st = c.transcript_state()
        assert st.get("words") == "1", st
        print("PASS edit.delete removes the selection in one step and leaves one word", st)

        # 3. Undo gives the words back.
        answer = c.ask("ACTION edit.undo")
        assert answer.startswith("OK"), answer
        st = c.transcript_state()
        assert st.get("words") == "3", st
        print("PASS edit.undo gives the three words back", st)

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()