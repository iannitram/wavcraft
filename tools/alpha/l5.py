#!/usr/bin/env python3
"""L5.6 transcript export check; run against a release wavcraft binary.

    python3 tools/alpha/l5.py --exe <release build>

`TRANSCRIPT export txt <tmp>/a.txt` and `TRANSCRIPT export srt <tmp>/a.srt` must write files whose
bytes equal the literal expected text and SRT below for the fixture sidecar, and no temporary file
may be left in the folder.
"""
import argparse
import json
import os
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import wave

PORT = 47256
RATE = 48_000
SECONDS = 4

# The fixture sidecar's words: (text, start frame, end frame) at RATE. "world." closes the first
# SRT cue, "test." the second; nothing splits on the 10-word limit.
WORDS = [
    ("hello", 48_000, 72_000),
    ("world.", 72_000, 96_000),
    ("This", 96_000, 120_000),
    ("is", 120_000, 132_000),
    ("a", 132_000, 138_000),
    ("test.", 138_000, 156_000),
]

# What the two exports must write, byte for byte, for the fixture above.
EXPECTED_TXT = b"hello world. This is a test.\n"
EXPECTED_SRT = (
    "1\n"
    "00:00:01,000 --> 00:00:02,000\n"
    "hello world.\n"
    "\n"
    "2\n"
    "00:00:02,000 --> 00:00:03,250\n"
    "This is a test.\n"
).encode("utf-8")


def make_wav(path):
    # One 16 384-frame chunk of a repeating ramp, written as many times as the length needs.
    chunk_frames = 16_384
    chunk = bytearray()
    for i in range(chunk_frames):
        value = int(5000 * ((i % 97) / 48 - 1))
        chunk.extend(struct.pack("<hh", value, value))
    total = SECONDS * RATE
    full, rest = divmod(total, chunk_frames)
    with wave.open(path, "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(RATE)
        for _ in range(full):
            out.writeframesraw(chunk)
        if rest:
            out.writeframesraw(bytes(chunk[: rest * 4]))


def write_sidecar(path):
    sidecar = {
        "version": 1,
        "sample_rate": RATE,
        "words": [{"text": text, "start": start, "end": end} for text, start, end in WORDS],
    }
    with open(path, "w", encoding="utf-8") as out:
        json.dump(sidecar, out)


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
        assert self.ask_raw("TOKEN " + token) == "OK"

    def ask_raw(self, line):
        self.file.write(line + "\n")
        self.file.flush()
        return self.file.readline().strip()

    def ask(self, line):
        answer = self.ask_raw(line)
        if answer.startswith("ERR"):
            raise RuntimeError(answer)
        return answer


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    exe = os.path.abspath(parser.parse_args().exe)
    work = tempfile.mkdtemp(prefix="l5.")  # system temp, never the repo root; removed in finally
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
        proc = subprocess.Popen([exe, wav], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 60
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            time.sleep(.1)
        c = Control(open(token_path, encoding="utf-8").read().strip())
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            state = c.ask("STATE")
            if f"frames={SECONDS * RATE} " in state and "busy=0" in state:
                break
            time.sleep(.1)
        else:
            raise RuntimeError("the file did not finish opening")

        words = c.ask("TRANSCRIPT state")
        assert words == f"OK running=0 words={len(WORDS)} first=48000-72000", words

        out_txt = os.path.join(work, "a.txt")
        out_srt = os.path.join(work, "a.srt")
        assert c.ask("TRANSCRIPT export txt " + out_txt) == "OK"
        assert c.ask("TRANSCRIPT export srt " + out_srt) == "OK"
        with open(out_txt, "rb") as f:
            got_txt = f.read()
        with open(out_srt, "rb") as f:
            got_srt = f.read()
        assert got_txt == EXPECTED_TXT, f"a.txt was {got_txt!r}, expected {EXPECTED_TXT!r}"
        assert got_srt == EXPECTED_SRT, f"a.srt was {got_srt!r}, expected {EXPECTED_SRT!r}"
        print("PASS TRANSCRIPT export txt and srt write the expected bytes for the fixture sidecar")

        temps = [name for name in os.listdir(work) if ".wavcraft-tmp-" in name]
        assert not temps, f"temporary files were left in the folder: {temps}"
        print("PASS no temporary file is left in the folder")

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()