#!/usr/bin/env python3
"""L1.11 transcription runner check; run against a release wavcraft binary.

    python3 tools/alpha/l1.py --exe <release build>
"""
import argparse
import os
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import wave

PORT = 47196
RATE = 48_000


def make_wav(path, seconds):
    # One 16 384-frame chunk of a repeating ramp, written as many times as the length needs (a 30-minute
    # file is 86.4 million frames, too many to pack one sample at a time).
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
        return dict(field.split("=", 1) for field in answer.split()[1:])

    def steps(self):
        state = self.ask("STATE")
        fields = dict(field.split("=", 1) for field in state.split()[1:] if "=" in field)
        return int(fields["steps"])


def peak_memory_mb(pid):
    kilobytes = None
    try:
        with open("/proc/%d/status" % pid, encoding="utf-8") as status:
            for line in status:
                if line.startswith("VmHWM:"):
                    kilobytes = int(line.split()[1])
                    break
    except (OSError, ValueError, IndexError):
        kilobytes = None
    if kilobytes is None:
        try:
            result = subprocess.run(
                ["ps", "-o", "rss=", "-p", str(pid)],
                capture_output=True,
                text=True,
                timeout=10,
            )
            if result.returncode == 0 and result.stdout.split():
                kilobytes = int(result.stdout.split()[0])
        except (OSError, ValueError, subprocess.SubprocessError):
            kilobytes = None
    if kilobytes is None:
        return 0
    megabytes = kilobytes / 1024
    if megabytes <= 0:
        return 0
    return max(1, round(megabytes))


def measure(exe, wav, timeout):
    work = tempfile.mkdtemp(prefix="l1.")
    proc = None
    try:
        token_path = os.path.join(work, "token")
        home = os.path.join(work, "home")
        os.makedirs(home)
        env = dict(
            os.environ,
            HOME=home,
            WAVCRAFT_CONTROL_PORT=str(PORT),
            WAVCRAFT_CONTROL_TOKEN_FILE=token_path,
            WAVCRAFT_SESSION_DIR=os.path.join(work, "sessions"),
            WAVCRAFT_NO_AUDIO="1",
        )
        proc = subprocess.Popen(
            [exe, wav], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        deadline = time.monotonic() + 60
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            time.sleep(0.1)
        c = Control(open(token_path, encoding="utf-8").read().strip())
        deadline = time.monotonic() + 120
        loaded = False
        while time.monotonic() < deadline:
            state = c.ask("STATE")
            fields = dict(field.split("=", 1) for field in state.split()[1:] if "=" in field)
            try:
                frames = int(fields.get("frames", "0"))
            except ValueError:
                frames = 0
            if fields.get("busy") == "0" and frames > 0:
                loaded = True
                break
            time.sleep(0.1)
        if not loaded:
            print("l1: app did not finish loading within 120 s", file=sys.stderr)
            sys.exit(1)

        peak = 0
        start = time.monotonic()
        c.ask("ACTION transcript.run")
        deadline = time.monotonic() + timeout
        state = {}
        while time.monotonic() < deadline:
            state = c.transcript_state()
            if state.get("running") == "0":
                break
            if sys.platform == "darwin":
                peak = max(peak, peak_memory_mb(proc.pid))
            time.sleep(0.05)
        if state.get("running") != "0":
            print("l1: scan did not finish within %g s" % timeout, file=sys.stderr)
            sys.exit(1)
        seconds = time.monotonic() - start
        if sys.platform != "darwin":
            peak = peak_memory_mb(proc.pid)
        print(f"seconds={seconds:.1f} words={state.get('words', '0')} peak_mb={peak}")

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


def check_confirm(exe):
    """L1.13: ask-before-download dialog when the Whisper model folder is empty."""
    work = tempfile.mkdtemp(prefix="l1-confirm.")
    proc = None
    try:
        wav = os.path.join(work, "short.wav")
        make_wav(wav, 2)
        home = os.path.join(work, "home")
        models = os.path.join(work, "models")
        os.makedirs(home)
        os.makedirs(models)
        token_path = os.path.join(work, "token")
        env = dict(
            os.environ,
            HOME=home,
            WAVCRAFT_CONTROL_PORT=str(PORT),
            WAVCRAFT_CONTROL_TOKEN_FILE=token_path,
            WAVCRAFT_SESSION_DIR=os.path.join(work, "sessions"),
            WAVCRAFT_MODELS_DIR=models,
            WAVCRAFT_NO_AUDIO="1",
        )
        env.pop("WAVCRAFT_FAKE_SPEECH", None)
        proc = subprocess.Popen(
            [exe, wav], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL
        )
        deadline = time.monotonic() + 60
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            time.sleep(0.1)
        c = Control(open(token_path, encoding="utf-8").read().strip())
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            state = c.ask("STATE")
            if "frames=96000 " in state and "busy=0" in state:
                break
            time.sleep(0.1)

        c.ask("ACTION transcript.run")
        state = c.transcript_state()
        assert state.get("confirm") == "1" and state.get("running") == "0", state
        c.ask("TRANSCRIPT confirm no")
        state = c.transcript_state()
        assert state.get("confirm") == "0" and state.get("running") == "0", state
        assert os.listdir(models) == [], f"model folder not empty: {os.listdir(models)}"
        print("PASS ask-before-download dialog confirms=1 -> no -> confirms=0 with empty model folder", state)

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--exe", required=True)
    parser.add_argument("--measure", action="store_true")
    parser.add_argument("--confirm", action="store_true")
    parser.add_argument("--wav")
    parser.add_argument("--timeout", type=float, default=3600)
    args = parser.parse_args()
    exe = os.path.abspath(args.exe)
    if args.confirm:
        check_confirm(exe)
        return
    if args.measure:
        if not args.wav:
            parser.error("--wav is required with --measure")
        measure(exe, os.path.abspath(args.wav), args.timeout)
        return
    work = tempfile.mkdtemp(prefix="l1.")  # system temp, never the repo root; removed in finally
    proc = None
    try:
        good = os.path.join(work, "speech65.wav")
        long_file = os.path.join(work, "long.wav")
        make_wav(good, 65)
        make_wav(long_file, 30 * 60)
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

        initial_steps = c.steps()
        c.ask("ACTION transcript.run")
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            state = c.transcript_state()
            if state.get("running") == "0" and state.get("words") == "3" and state.get("first") == "48000-72000":
                break
            time.sleep(.05)
        assert state.get("running") == "0" and state.get("words") == "3" and state.get("first") == "48000-72000", state
        steps_after = c.steps()
        assert steps_after == initial_steps + 1, f"expected steps={initial_steps + 1}, got {steps_after}"
        print("PASS 65 s file transcribes to 3 words and steps up by 1", state)

        saved = os.path.join(work, "x.wav")
        c.ask("SAVE " + saved)
        sidecar = saved + ".transcript.json"
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            if os.path.isfile(sidecar) and "busy=0" in c.ask("STATE"):
                break
            time.sleep(.1)
        assert os.path.isfile(sidecar), f"Save As wrote no sidecar at {sidecar}"
        c.ask("OPEN " + saved)
        deadline = time.monotonic() + 60
        while time.monotonic() < deadline:
            state = c.transcript_state()
            status = c.ask("STATE")
            if "frames=3120000 " in status and "busy=0" in status and state.get("words") == "3":
                break
            time.sleep(.1)
        assert state.get("running") == "0" and state.get("words") == "3", state
        print("PASS sidecar x.wav.transcript.json saves and reopens with words=3", state)

        c.ask("OPEN " + long_file)
        deadline = time.monotonic() + 120
        while time.monotonic() < deadline:
            status = c.ask("STATE")
            if "frames=86400000 " in status and "busy=0" in status:
                break
            time.sleep(.1)

        initial_steps = c.steps()
        c.ask("ACTION transcript.run")
        cancelled_at = time.monotonic()
        c.ask("TRANSCRIPT cancel")
        deadline = cancelled_at + 1.0
        while time.monotonic() < deadline:
            state = c.transcript_state()
            if state.get("running") == "0" and state.get("words") == "0":
                break
            time.sleep(.02)
        assert state.get("running") == "0" and state.get("words") == "0", state
        assert time.monotonic() <= deadline, "cancel did not end within 1 s"
        steps_after = c.steps()
        assert steps_after == initial_steps, f"expected steps={initial_steps}, got {steps_after}"
        print("PASS 30-minute scan cancels within 1 s with words=0 and steps unchanged", state)

        c.ask("QUIT discard")
        proc.wait(timeout=30)
    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
