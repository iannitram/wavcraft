#!/usr/bin/env python3
"""K4.8 CHECK fix <row> and the stale list, and K4.9 CHECK ab before|after; run against a release wavcraft binary.

    python3 tools/alpha/k4.py --exe <release build>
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

PORT = 47197
RATE = 48_000


def make_wav(path):
    """20 s of a quiet sawtooth: a DC offset on the left from 12 to 14 s, dead air from 16 to 19.5 s."""
    with wave.open(path, "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(RATE)
        chunk_frames = 16_384
        for base in range(0, 20 * RATE, chunk_frames):
            count = min(chunk_frames, 20 * RATE - base)
            frames = bytearray()
            for i in range(base, base + count):
                saw = int(5000 * ((i % 97) / 48 - 1))
                left = saw + 4000 if 12 * RATE <= i < 14 * RATE else saw
                dead = 16 * RATE <= i < 19 * RATE + RATE // 2
                frames.extend(struct.pack("<hh", *((0, 0) if dead else (left, saw))))
            out.writeframesraw(frames)


def wait_idle(c):
    """CHECK fix runs as a background job: wait until STATE says busy=0."""
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        if "busy=0" in c.ask("STATE"):
            return
        time.sleep(.1)
    raise RuntimeError("the fix job did not finish")


def playback(c):
    return dict(f.split("=", 1) for f in c.ask("PLAYBACK").split()[1:] if "=" in f)


def run_check(c):
    """CHECK run, waited for; returns the state and the rows as lists of fields."""
    c.ask("CHECK run")
    deadline = time.monotonic() + 60
    while time.monotonic() < deadline:
        state = c.check_state()
        if state.get("running") == "0" and state.get("progress") == "100":
            break
        time.sleep(.05)
    return state, [r.split(",") for r in c.ask("CHECK list").split(" ", 2)[2].split(";")]


def swap(c, side):
    """One swap during a play: it keeps playing, does not go back and does not underrun."""
    before = playback(c)
    assert before["playing"] == "1", before
    assert c.ask("CHECK ab " + side) == "OK source=" + side
    after = playback(c)
    assert after["playing"] == "1" and int(after["position"]) >= int(before["position"]), (before, after)
    time.sleep(.2)
    later = playback(c)
    assert later["playing"] == "1" and later["underruns"] == before["underruns"], (before, later)


def steps(c):
    # Some STATE values hold spaces (the undo step's name), so take only the words with a "=".
    return int(dict(f.split("=", 1) for f in c.ask("STATE").split()[1:] if "=" in f)["steps"])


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

    def ask_raw(self, line):
        self.file.write(line + "\n")
        self.file.flush()
        return self.file.readline().strip()

    def ask(self, line):
        answer = self.ask_raw(line)
        if answer.startswith("ERR"):
            raise RuntimeError(answer)
        return answer

    def check_state(self):
        answer = self.ask("CHECK state")
        return dict(field.split("=", 1) for field in answer.split()[1:])


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    exe = os.path.abspath(parser.parse_args().exe)
    work = tempfile.mkdtemp(prefix="k4.")  # system temp; removed in finally
    proc = None
    try:
        audio = os.path.join(work, "dc.wav")
        make_wav(audio)
        home = os.path.join(work, "home")
        os.makedirs(home)
        token_path = os.path.join(work, "token")
        env = dict(os.environ, HOME=home, WAVCRAFT_CONTROL_PORT=str(PORT), WAVCRAFT_CONTROL_TOKEN_FILE=token_path,
                   WAVCRAFT_SESSION_DIR=os.path.join(work, "sessions"), WAVCRAFT_NO_AUDIO="1")
        proc = subprocess.Popen([exe, audio], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 60
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            time.sleep(.1)
        with open(token_path, encoding="utf-8") as token_file:
            c = Control(token_file.read().strip())

        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            state = c.ask("STATE")
            if f"frames={20 * RATE} " in state and "busy=0" in state:
                break
            time.sleep(.1)

        state, _ = run_check(c)
        rows = c.ask("CHECK list").split(" ", 2)[2].split(";")
        dc = [r.split(",") for r in rows if r.split(",")[1] == "DC offset"]
        assert len(dc) == 1 and dc[0][2:] == [str(12 * RATE), str(14 * RATE)], rows
        assert dc[0][0] == "0", f"the DC row should be row 0: {rows}"
        assert state["stale"] == "0", state
        steps_before, findings_before = steps(c), int(state["findings"])

        # Hold a job with the test-only slow job (2 s per chunk) so the refusal does not depend on
        # how fast the fix is, then cancel it (no step) and wait for busy=0.
        assert c.ask("JOB testslow 2000") == "OK"
        assert "busy=1" in c.ask("STATE"), "the held job is running"
        assert c.ask_raw("CHECK fix 0").startswith("ERR wait for the current job"), "a fix while a job runs"
        assert c.ask("JOB cancel") == "OK"
        wait_idle(c)
        assert steps(c) == steps_before, "a cancelled job adds no step"
        print("PASS CHECK fix is refused while a job runs")

        answer = c.ask("CHECK fix 0")
        assert answer == "OK", answer
        wait_idle(c)
        assert steps(c) == steps_before + 1, answer
        state = c.check_state()
        assert int(state["findings"]) == findings_before - 1 and state["stale"] == "0", state
        print("PASS CHECK fix 0 is one step and drops one finding", answer)

        history = steps(c)
        c.ask(f"PLAY {12 * RATE} {14 * RATE}")
        time.sleep(.2)
        swap(c, "before")
        swap(c, "after")
        assert steps(c) == history and c.check_state()["stale"] == "0", "a swap changes nothing"
        c.ask("ACTION transport.stop")
        print("PASS CHECK ab before|after swaps the DC fix while it plays")

        c.ask("ACTION edit.undo")
        wait_idle(c)
        state = c.check_state()
        assert state["stale"] == "1", state
        assert c.ask_raw("CHECK fix 0").startswith("ERR"), "a stale list should not be fixed"
        print("PASS undo marks the list stale", state)
        assert c.ask_raw("CHECK ab before").startswith("ERR"), "undo ends the comparison"
        print("PASS undo ends the comparison")

        _, rows = run_check(c)
        dead = [r for r in rows if r[1] == "Dead air"]
        assert len(dead) == 1 and dead[0][2:] == ["768000", "936000"], rows
        assert c.ask(f"CHECK fix {dead[0][0]}") == "OK"
        wait_idle(c)
        c.ask("PLAY 96000 400000")  # elsewhere: only the restart brings the play to the range
        time.sleep(.2)
        assert c.ask("CHECK ab before") == "OK source=before"
        now = playback(c)
        assert now["playing"] == "1" and 768000 <= int(now["position"]) < 768000 + RATE, now
        print("PASS CHECK ab before restarts a Delete fix at its range start", now["position"])
        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


main()
