#!/usr/bin/env python3
"""K5.3 / K5.4 Ready to publish summary check; run against a release wavcraft binary.

    python3 tools/alpha/k5.py --exe <release build>
"""
import argparse
import math
import os
import shutil
import socket
import struct
import subprocess
import tempfile
import time
import wave

PORT = 47198
RATE = 48_000


def make_sine_wav(path, channels, seconds=10, hz=1000.0, peak_db=-20.0):
    amp = 10.0 ** (peak_db / 20.0) * 32767.0
    total = seconds * RATE
    chunk_frames = 16_384
    with wave.open(path, "wb") as out:
        out.setnchannels(channels)
        out.setsampwidth(2)
        out.setframerate(RATE)
        for base in range(0, total, chunk_frames):
            count = min(chunk_frames, total - base)
            buf = bytearray()
            for i in range(base, base + count):
                sample = int(round(amp * math.sin(2.0 * math.pi * hz * i / RATE)))
                if channels == 2:
                    buf.extend(struct.pack("<hh", sample, sample))
                else:
                    buf.extend(struct.pack("<h", sample))
            out.writeframesraw(buf)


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

    def ask_raw(self, line):
        self.file.write(line + "\n")
        self.file.flush()
        return self.file.readline().strip()

    def ask(self, line):
        answer = self.ask_raw(line)
        if answer.startswith("ERR"):
            raise RuntimeError(answer)
        return answer

    def kv(self, line):
        answer = self.ask(line)
        return dict(field.split("=", 1) for field in answer.split()[1:] if "=" in field)

    def wait_loaded(self, frames):
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            state = self.ask("STATE")
            if f"frames={frames} " in state and "busy=0" in state:
                return
            time.sleep(0.1)
        raise RuntimeError(f"file with frames={frames} did not finish loading")

    def run_check(self):
        self.ask("ACTION check.run")
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            st = self.kv("CHECK state")
            if st.get("running") == "0" and st.get("progress") == "100":
                return st
            time.sleep(0.05)
        raise RuntimeError("Episode Check did not finish")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    exe = os.path.abspath(parser.parse_args().exe)
    work = tempfile.mkdtemp(prefix="k5.")
    proc = None
    try:
        stereo = os.path.join(work, "stereo.wav")
        mono = os.path.join(work, "mono.wav")
        mp3_out = os.path.join(work, "out.mp3")
        make_sine_wav(stereo, 2, seconds=10, hz=1000.0, peak_db=-20.0)
        make_sine_wav(mono, 1, seconds=10, hz=1000.0, peak_db=-20.0)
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
            [exe, stereo], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        deadline = time.monotonic() + 60
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            time.sleep(0.1)
        with open(token_path, encoding="utf-8") as f:
            c = Control(f.read().strip())

        c.wait_loaded(10 * RATE)
        assert c.ask_raw("CHECK summary").startswith("ERR"), "summary should need a finished check"
        print("PASS summary requires a finished check")

        c.run_check()
        summary = c.kv("CHECK summary")
        loud = c.kv("LOUDNESS")
        assert summary.get("target") == "-16.0", summary
        assert summary.get("left") == "0", summary
        assert summary.get("mp3") == "192kbps_CBR_stereo", summary
        assert abs(float(summary["lufs"]) - float(loud["integrated"])) <= 0.1, (summary, loud)
        assert abs(float(summary["peak"]) - float(loud["true_peak"])) <= 0.1, (summary, loud)
        print("PASS stereo -20 dBFS summary matches LOUDNESS with default MP3 settings", summary)

        c.ask(f"SAVE {mp3_out} bitrate=128 channels=1")
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if "busy=0" in c.ask("STATE"):
                break
            time.sleep(0.05)
        summary_mp3 = c.kv("CHECK summary")
        assert summary_mp3.get("mp3") == "128kbps_CBR_mono", summary_mp3
        print("PASS summary reflects updated MP3 settings (128kbps_CBR_mono)", summary_mp3)

        c.ask("OPEN " + mono)
        c.wait_loaded(10 * RATE)
        c.run_check()
        mono_summary = c.kv("CHECK summary")
        assert mono_summary.get("target") == "-19.0", mono_summary
        assert mono_summary.get("left") == "0", mono_summary
        print("PASS mono file gives target=-19.0", mono_summary)

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
