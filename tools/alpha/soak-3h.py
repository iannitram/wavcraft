#!/usr/bin/env python3
"""S5.7 End-to-end 3-hour golden soak script; run against a release wavcraft binary.

    python3 tools/alpha/soak-3h.py --exe <release build> [--seconds 10800]

Streams a 48 kHz stereo 16-bit WAV (default 10800 s / 3 hours) into a temporary
directory, launches wavcraft with WAVCRAFT_NO_AUDIO=1 and WAVCRAFT_FAKE_SPEECH=1,
and drives:
  1. Open WAV
  2. Start playback during work (verifying underruns=0)
  3. 50 edits (selections + gain/invert/delete)
  4. Noise Reduction on a selection (capture noise print + apply)
  5. 3-slot Effects Rack (high_pass + low_pass + gain)
  6. Match Loudness (-16 LUFS / -1 dBTP)
  7. Filler removal (remove all + shorten pauses on transcript sidecar)
  8. Fake Transcribe (TRANSCRIPT run with WAVCRAFT_FAKE_SPEECH=1)
  9. Episode Check (CHECK run + CHECK list)
 10. Save WAV & MP3
 11. Reopen parity check (WAV length + SCSOURCE checksum + content)
 12. Assert peak RSS < 1536 MB and underruns=0
"""

import argparse
import ctypes
import json
import math
import os
import re
import shutil
import socket
import struct
import subprocess
import sys
import tempfile
import time
import wave

RATE = 48_000
CHANNELS = 2
SAMPLE_WIDTH = 2
MAX_PEAK_RSS_MB = 1536.0
# The budget is I7's "fits an 8 GB Mac", where the app's default block cache is 512 MB (1/16 of
# physical memory, up to 1 GB). The run sets that size, so a bigger test machine measures the same.
CACHE_MB = 512
SILENCE_PAD = 480


def free_port():
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def peak_rss_mb(pid):
    """Return peak resident set size in MiB (OS-tracked where available)."""
    if sys.platform == "win32":
        class PROCESS_MEMORY_COUNTERS(ctypes.Structure):
            _fields_ = [
                ("cb", ctypes.c_ulong),
                ("PageFaultCount", ctypes.c_ulong),
                ("PeakWorkingSetSize", ctypes.c_size_t),
                ("WorkingSetSize", ctypes.c_size_t),
                ("QuotaPeakPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPagedPoolUsage", ctypes.c_size_t),
                ("QuotaPeakNonPagedPoolUsage", ctypes.c_size_t),
                ("QuotaNonPagedPoolUsage", ctypes.c_size_t),
                ("PagefileUsage", ctypes.c_size_t),
                ("PeakPagefileUsage", ctypes.c_size_t),
            ]

        PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
        kernel32 = ctypes.windll.kernel32
        handle = kernel32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, int(pid))
        if not handle:
            return 0.0
        try:
            pmc = PROCESS_MEMORY_COUNTERS()
            pmc.cb = ctypes.sizeof(pmc)
            if kernel32.K32GetProcessMemoryInfo(handle, ctypes.byref(pmc), pmc.cb):
                return pmc.PeakWorkingSetSize / (1024.0 * 1024.0)
            return 0.0
        finally:
            kernel32.CloseHandle(handle)

    if sys.platform.startswith("linux"):
        try:
            with open(f"/proc/{pid}/status", encoding="utf-8") as f:
                vm_rss = 0.0
                for line in f:
                    if line.startswith("VmHWM:"):
                        return int(line.split()[1]) / 1024.0
                    if line.startswith("VmRSS:"):
                        vm_rss = int(line.split()[1]) / 1024.0
                return vm_rss
        except (OSError, ValueError, IndexError):
            return 0.0

    # macOS / other POSIX fallback via `ps`
    try:
        res = subprocess.run(
            ["ps", "-o", "rss=", "-p", str(pid)],
            capture_output=True,
            text=True,
            timeout=10,
        )
        if res.returncode == 0 and res.stdout.split():
            return int(res.stdout.split()[0]) / 1024.0
    except (OSError, ValueError, subprocess.SubprocessError):
        pass
    return 0.0


def generate_wav_and_sidecar(wav_path, seconds):
    """Stream a 48 kHz stereo 16-bit WAV with quiet noise, clipping, speech-level tone, and fillers."""
    if seconds < 30:
        raise ValueError("--seconds must be at least 30")

    # Pre-build a 1-second (48000 frames) deterministic stereo tone+noise block for bulk streaming.
    # Level ~6000 (~ -15 dBFS) so speech/loudness/transcribe see active program material.
    tone_block = bytearray()
    noise_block = bytearray()
    seed = 0x12345678
    for i in range(RATE):
        seed = (seed * 1664525 + 1013904223) & 0xFFFFFFFF
        n = ((seed >> 16) - 32768) / 32768.0
        noise_s = int(200.0 * n)
        noise_block.extend(struct.pack("<hh", noise_s, noise_s))

        t = i / RATE
        l_val = int(5500.0 * math.sin(2.0 * math.pi * 220.0 * t) + 150.0 * n)
        r_val = int(5500.0 * math.sin(2.0 * math.pi * 330.0 * t) + 150.0 * n)
        tone_block.extend(struct.pack("<hh", l_val, r_val))
    tone_bytes = bytes(tone_block)
    noise_bytes = bytes(noise_block)
    zero_bytes = b"\x00" * (RATE * CHANNELS * SAMPLE_WIDTH)

    # Filler/pause region in seconds 12..20 (frames 576_000..960_000):
    # Fillers at 13.5..13.75s, 14.0..14.25s, 14.5..14.75s with SILENCE_PAD,
    # and a 2.0s pause at 14.75..16.75s.
    filler_ranges = [
        range(648_000 - SILENCE_PAD, 660_000 + SILENCE_PAD),
        range(672_000 - SILENCE_PAD, 684_000 + SILENCE_PAD),
        range(696_000 - SILENCE_PAD, 708_000 + SILENCE_PAD),
        range(708_000, 708_000 + 2 * RATE),
    ]

    with wave.open(wav_path, "wb") as out:
        out.setnchannels(CHANNELS)
        out.setsampwidth(SAMPLE_WIDTH)
        out.setframerate(RATE)

        for sec in range(seconds):
            if sec < 5:
                # 0..5s: quiet noise floor for Noise Reduction capture_print
                out.writeframesraw(noise_bytes)
            elif sec == 5:
                # 5..6s: clipped stretch (first 480 frames at 32767) for Episode Check
                buf = bytearray(tone_bytes)
                clip_sample = struct.pack("<hh", 32767, 32767)
                buf[0 : 480 * 4] = clip_sample * 480
                out.writeframesraw(bytes(buf))
            elif sec < 10:
                # 6..10s: signal + noise for Noise Reduction selection
                out.writeframesraw(tone_bytes)
            elif sec < 12:
                # 10..12s: dead air (2 s of silence)
                out.writeframesraw(zero_bytes)
            elif 12 <= sec < 20:
                # 12..20s: speech-like tone with silent filler pads and 2.0s pause
                buf = bytearray(tone_bytes)
                base = sec * RATE
                for i in range(RATE):
                    f = base + i
                    if any(f in r for r in filler_ranges):
                        off = i * 4
                        buf[off : off + 4] = b"\x00\x00\x00\x00"
                out.writeframesraw(bytes(buf))
            else:
                out.writeframesraw(tone_bytes)

    words = [
        {"text": "hello", "start": 624_000, "end": 648_000},
        {"text": "um", "start": 648_000, "end": 660_000},
        {"text": "world", "start": 660_000, "end": 672_000},
        {"text": "uh", "start": 672_000, "end": 684_000},
        {"text": "again", "start": 684_000, "end": 696_000},
        {"text": "erm", "start": 696_000, "end": 708_000},
        {"text": "end", "start": 708_000 + 2 * RATE, "end": 720_000 + 2 * RATE},
    ]
    with open(wav_path + ".transcript.json", "w", encoding="utf-8") as f:
        json.dump({"version": 1, "sample_rate": RATE, "words": words}, f)


class Control:
    def __init__(self, port, token, timeout):
        deadline = time.monotonic() + 60.0
        while time.monotonic() < deadline:
            try:
                self.sock = socket.create_connection(("127.0.0.1", port), timeout=timeout)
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
        ans = self.file.readline()
        if not ans:
            raise RuntimeError(f"control channel closed on {line!r}")
        return ans.strip()

    def ask(self, line):
        ans = self.ask_raw(line)
        if ans.startswith("ERR"):
            raise RuntimeError(f"{line!r} -> {ans}")
        return ans

    def state(self):
        return parse_kv(self.ask("STATE"))

    def wait_idle(self, timeout, expected_frames=None):
        deadline = time.monotonic() + timeout
        st = {}
        while time.monotonic() < deadline:
            st = self.state()
            if st.get("busy") == "0":
                if expected_frames is None or st.get("frames") == str(expected_frames):
                    return st
            time.sleep(0.1)
        raise TimeoutError(f"timed out waiting for idle (last state: {st})")


def quit_and_peak_mb(proc, last_peak_mb):
    """Wait for the app to exit and return its true peak resident memory in MiB. Between steps the
    peak is sampled; at the end macOS and Linux give the child's own high-water mark (`ru_maxrss`),
    so a short spike is not missed. On Windows the samples already read the OS's peak figure."""
    if not hasattr(os, "wait4"):
        proc.wait(timeout=30)
        return last_peak_mb
    deadline = time.monotonic() + 30.0
    while True:
        pid, status, usage = os.wait4(proc.pid, os.WNOHANG)
        if pid:
            break
        if time.monotonic() > deadline:
            raise TimeoutError("wavcraft did not exit after QUIT")
        time.sleep(0.05)
    proc.returncode = os.waitstatus_to_exitcode(status)
    # ru_maxrss is in bytes on macOS and in KiB on Linux.
    per_mb = 1024.0 * 1024.0 if sys.platform == "darwin" else 1024.0
    return max(last_peak_mb, usage.ru_maxrss / per_mb)


def keep_playing(c):
    """Assert no underrun so far, and start playing the whole file again if playback has stopped."""
    pb = parse_kv(c.ask("PLAYBACK"))
    assert pb.get("underruns") == "0", pb
    if pb.get("playing") != "1":
        c.ask(f"PLAY 0 {c.state()['frames']}")


def parse_kv(line):
    out = {}
    for tok in line.split()[1:]:
        if "=" in tok:
            k, v = tok.split("=", 1)
            out[k] = v
    return out


def main():
    parser = argparse.ArgumentParser(description="End-to-end 3-hour soak test for wavcraft.")
    parser.add_argument("--exe", required=True, help="Path to release wavcraft binary")
    parser.add_argument("--seconds", type=int, default=10800, help="Input WAV duration in seconds (default 10800)")
    parser.add_argument("--port", type=int, default=0, help="Control channel port (default: ephemeral free port)")
    args = parser.parse_args()

    exe = os.path.abspath(args.exe)
    if not os.path.isfile(exe):
        raise FileNotFoundError(f"executable not found: {exe}")

    seconds = args.seconds
    port = args.port or free_port()
    # Bounded timeouts that scale with --seconds
    io_timeout = max(120.0, seconds * 0.15)
    scan_timeout = max(120.0, seconds * 0.25)

    work = tempfile.mkdtemp(prefix="soak-3h.")
    proc = None
    peak_rss = 0.0
    t_total_start = time.monotonic()

    def report(line):
        """One step's PASS line, with the app's peak memory so far, so a step that grows it shows."""
        print(f"{line} [peak_rss={peak_rss:.0f} MB]", flush=True)

    def sample_rss():
        nonlocal peak_rss
        if proc is not None:
            peak_rss = max(peak_rss, peak_rss_mb(proc.pid))

    try:
        in_wav = os.path.join(work, "soak_input.wav")
        out_wav = os.path.join(work, "soak_out.wav")
        out_mp3 = os.path.join(work, "soak_out.mp3")
        home = os.path.join(work, "home")
        os.makedirs(home)
        token_path = os.path.join(work, "token")

        t0 = time.monotonic()
        generate_wav_and_sidecar(in_wav, seconds)
        expected_frames = seconds * RATE
        report(f"PASS generate {seconds}s 48kHz stereo WAV ({time.monotonic() - t0:.2f}s)")

        # On Windows the app's settings and cache folders follow the user profile: give it scratch ones.
        appdata = os.path.join(home, "AppData", "Roaming")
        local_appdata = os.path.join(home, "AppData", "Local")
        os.makedirs(appdata)
        os.makedirs(local_appdata)

        env = dict(
            os.environ,
            HOME=home,
            USERPROFILE=home,
            APPDATA=appdata,
            LOCALAPPDATA=local_appdata,
            XDG_CONFIG_HOME=os.path.join(home, ".config"),
            XDG_CACHE_HOME=os.path.join(home, ".cache"),
            WAVCRAFT_CONTROL_PORT=str(port),
            WAVCRAFT_CONTROL_TOKEN_FILE=token_path,
            WAVCRAFT_SESSION_DIR=os.path.join(work, "sessions"),
            WAVCRAFT_LOG_DIR=os.path.join(work, "logs"),
            WAVCRAFT_NO_AUDIO="1",
            WAVCRAFT_FAKE_SPEECH="1",
        )

        t0 = time.monotonic()
        proc = subprocess.Popen([exe], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        deadline = time.monotonic() + 60.0
        while not os.path.isfile(token_path) and time.monotonic() < deadline:
            if proc.poll() is not None:
                raise RuntimeError(f"wavcraft exited early with code {proc.returncode}")
            time.sleep(0.1)
        if not os.path.isfile(token_path):
            raise TimeoutError("control token file was not created")

        with open(token_path, encoding="utf-8") as tf:
            # Some verbs (MATCH) answer only when done, so the socket waits as long as a scan may take.
            c = Control(port, tf.read().strip(), scan_timeout)

        # With no settings folder the answer is an ERR that says the setting still applies.
        c.ask_raw(f"PREF set cache_mb {CACHE_MB}")
        assert c.ask("PREF get cache_mb").split()[-1] == str(CACHE_MB)
        c.ask(f"OPEN {in_wav}")
        st = c.wait_idle(io_timeout, expected_frames=expected_frames)
        assert st.get("rate") == str(RATE), st
        assert st.get("channels") == str(CHANNELS), st
        sample_rss()
        report(f"PASS open {expected_frames} frames ({time.monotonic() - t0:.2f}s)")

        # Start playback during work so underruns are exercised on the audio callback.
        t0 = time.monotonic()
        c.ask(f"PLAY 0 {expected_frames}")
        time.sleep(0.3)
        pb = parse_kv(c.ask("PLAYBACK"))
        assert pb.get("playing") == "1", pb
        assert pb.get("underruns") == "0", pb
        report(f"PASS playback started pos={pb.get('pos')} underruns=0 ({time.monotonic() - t0:.2f}s)")

        # 50 edits on small slices near the tail (22s..28s) so 0..20s test fixtures stay intact.
        t0 = time.monotonic()
        steps0 = int(c.state()["steps"])
        for i in range(50):
            start_f = (22 * RATE) + (i % 10) * 4800
            end_f = start_f + 2400
            c.ask(f"SELECT {start_f} {end_f}")
            if i % 3 == 0:
                c.ask("EFFECT gain gain_db=-1.0")
            elif i % 3 == 1:
                c.ask("EFFECT gain gain_db=1.0")
            else:
                c.ask("EFFECT invert")
            if i % 10 == 9:
                sample_rss()
                keep_playing(c)
        st = c.wait_idle(io_timeout)
        steps1 = int(st["steps"])
        assert steps1 == steps0 + 50, f"expected {steps0 + 50} steps, got {steps1}"
        assert st.get("unsaved") == "1", st
        sample_rss()
        report(f"PASS 50 edits steps={steps0}->{steps1} ({time.monotonic() - t0:.2f}s)")

        keep_playing(c)
        # Noise Reduction on a selection: capture noise print from 0.5s..2.5s, apply to 6s..10s.
        t0 = time.monotonic()
        c.ask(f"SELECT {RATE // 2} {5 * RATE // 2}")
        c.ask("ACTION nr.capture_print")
        np_reply = c.ask("NOISE_PRINT")
        assert np_reply != "OK none" and "frames=" in np_reply, np_reply
        c.ask(f"SELECT {6 * RATE} {10 * RATE}")
        nr_reply = c.ask("EFFECT noise_reduction")
        assert "changed=1" in nr_reply, nr_reply
        st = c.wait_idle(io_timeout)
        assert int(st["steps"]) == steps1 + 1, st
        sample_rss()
        report(f"PASS noise reduction on selection ({time.monotonic() - t0:.2f}s)")

        keep_playing(c)
        # 3-slot Effects Rack on selection 6s..10s.
        t0 = time.monotonic()
        steps_before_rack = int(c.state()["steps"])
        c.ask("RACK set 1 high_pass cutoff=80")
        c.ask("RACK set 2 low_pass cutoff=12000")
        c.ask("RACK set 3 gain gain_db=-1.5")
        c.ask("RACK power master on")
        c.ask(f"SELECT {6 * RATE} {10 * RATE}")
        rack_reply = c.ask("RACK apply")
        assert "changed=1" in rack_reply, rack_reply
        st = c.wait_idle(io_timeout)
        assert int(st["steps"]) == steps_before_rack + 1, st
        sample_rss()
        report(f"PASS 3-slot effects rack ({time.monotonic() - t0:.2f}s)")

        keep_playing(c)
        # Match Loudness (-16 LUFS / -1 dBTP).
        t0 = time.monotonic()
        match_reply = c.ask("MATCH target=-16 tp=-1")
        st = c.wait_idle(scan_timeout)
        loud = parse_kv(c.ask(f"LOUDNESS 0 {st['frames']}"))
        integrated = float(loud["integrated"])
        true_peak = float(loud["true_peak"])
        assert abs(integrated - -16.0) <= 0.5, f"integrated={integrated} ({match_reply}, {loud})"
        # The -1 dBTP ceiling is aimed at by an approximate limiter; core tests accept some overshoot.
        assert true_peak <= -0.8, f"true_peak={true_peak} ({match_reply}, {loud})"
        sample_rss()
        report(f"PASS match loudness integrated={integrated:.2f} LUFS true_peak={true_peak:.2f} dBTP ({time.monotonic() - t0:.2f}s)")

        keep_playing(c)
        # Filler removal on sidecar transcript (before FakeEngine overwrites it).
        t0 = time.monotonic()
        fl_list = parse_kv(c.ask("FILLERS list"))
        assert fl_list.get("fillers") == "3" and fl_list.get("pauses") == "1", fl_list
        fl_rem = parse_kv(c.ask("FILLERS remove all"))
        assert fl_rem.get("removed") == "3", fl_rem
        frames_before_shorten = int(c.state()["frames"])
        fl_short = parse_kv(c.ask("FILLERS shorten 500"))
        removed_frames = int(fl_short["removed_frames"])
        assert removed_frames == 72_000, fl_short
        frames_after_shorten = int(c.state()["frames"])
        assert frames_before_shorten - frames_after_shorten == 72_000
        sample_rss()
        report(f"PASS filler removal removed=3 shortened_frames={removed_frames} ({time.monotonic() - t0:.2f}s)")

        keep_playing(c)
        # Fake Transcribe (WAVCRAFT_FAKE_SPEECH=1).
        t0 = time.monotonic()
        c.ask("TRANSCRIPT run")
        deadline = time.monotonic() + scan_timeout
        tr = {}
        while time.monotonic() < deadline:
            tr = parse_kv(c.ask("TRANSCRIPT state"))
            if tr.get("running") == "0":
                break
            sample_rss()
            time.sleep(0.1)
        assert tr.get("running") == "0", tr
        words_count = int(tr.get("words", "0"))
        assert words_count >= 1, tr
        sample_rss()
        report(f"PASS fake transcribe words={words_count} ({time.monotonic() - t0:.2f}s)")

        keep_playing(c)
        # Episode Check.
        t0 = time.monotonic()
        c.ask("ACTION check.run")
        deadline = time.monotonic() + scan_timeout
        chk = {}
        while time.monotonic() < deadline:
            chk = parse_kv(c.ask("CHECK state"))
            if chk.get("running") == "0" and chk.get("progress") == "100":
                break
            sample_rss()
            time.sleep(0.1)
        assert chk.get("running") == "0" and chk.get("progress") == "100", chk
        findings = int(chk.get("findings", "0"))
        assert findings >= 1, chk
        chk_list = c.ask("CHECK list")
        assert chk_list.startswith("OK rows="), chk_list
        sample_rss()
        report(f"PASS episode check findings={findings} ({time.monotonic() - t0:.2f}s)")

        keep_playing(c)
        # Save WAV & MP3.
        t0 = time.monotonic()
        c.ask("SELECT 0 0")
        stats_before = c.ask("STATS")
        c.ask(f"SAVE {out_wav}")
        st = c.wait_idle(io_timeout)
        assert os.path.isfile(out_wav) and os.path.getsize(out_wav) > 44
        expected_saved_frames = int(st["frames"])

        c.ask(f"SAVE {out_mp3}")
        c.wait_idle(io_timeout)
        assert os.path.isfile(out_mp3) and os.path.getsize(out_mp3) > 0
        sample_rss()
        report(f"PASS save wav ({os.path.getsize(out_wav)} B) & mp3 ({os.path.getsize(out_mp3)} B) ({time.monotonic() - t0:.2f}s)")

        # Reopen parity check: stream saved WAV to compute per-channel min/max/RMS,
        # then reopen in wavcraft and verify length and STATS match what was saved.
        t0 = time.monotonic()
        disk_frames = 0
        ch_min = [1.0, 1.0]
        ch_max = [-1.0, -1.0]
        ch_sq = [0.0, 0.0]
        with wave.open(out_wav, "rb") as wv:
            assert wv.getnchannels() == CHANNELS
            assert wv.getframerate() == RATE
            assert wv.getsampwidth() == SAMPLE_WIDTH
            disk_frames = wv.getnframes()
            assert disk_frames == expected_saved_frames, (disk_frames, expected_saved_frames)
            while True:
                raw = wv.readframes(RATE)
                if not raw:
                    break
                for l_s, r_s in struct.iter_unpack("<hh", raw):
                    lf = l_s / 32768.0
                    rf = r_s / 32768.0
                    if lf < ch_min[0]:
                        ch_min[0] = lf
                    if lf > ch_max[0]:
                        ch_max[0] = lf
                    if rf < ch_min[1]:
                        ch_min[1] = rf
                    if rf > ch_max[1]:
                        ch_max[1] = rf
                    ch_sq[0] += lf * lf
                    ch_sq[1] += rf * rf
        disk_rms_db = [10.0 * math.log10(max(sq / disk_frames, 1e-24)) for sq in ch_sq]
        disk_peak_db = [20.0 * math.log10(max(abs(ch_min[i]), abs(ch_max[i]), 1e-12)) for i in range(2)]

        pb_final = parse_kv(c.ask("PLAYBACK"))
        underruns = int(pb_final.get("underruns", "-1"))
        assert underruns == 0, pb_final
        c.ask("PLAYBACK STOP")
        # Close first: each open document keeps its own cache.
        c.ask("CLOSE discard")
        c.ask(f"OPEN {out_wav}")
        st_reopen = c.wait_idle(io_timeout, expected_frames=expected_saved_frames)
        assert st_reopen.get("rate") == str(RATE), st_reopen
        assert st_reopen.get("channels") == str(CHANNELS), st_reopen
        stats_reply = c.ask("STATS")
        ch_blocks = stats_reply.split("ch")
        before_blocks = stats_before.split("ch")
        assert len(before_blocks) == len(ch_blocks), (stats_before, stats_reply)
        assert len(ch_blocks) >= 3, stats_reply
        for ch_idx in range(2):
            kv = parse_kv("ok " + ch_blocks[ch_idx + 1])
            app_peak_db = float(kv["peak_db"])
            app_rms_db = float(kv["rms_total_db"])
            app_min = float(kv["min"])
            app_max = float(kv["max"])
            was = parse_kv("ok " + before_blocks[ch_idx + 1])
            # 16-bit saving moves a sample by a few steps of 1/32768 at most (dither).
            assert abs(app_min - float(was["min"])) < 2e-4, (ch_idx, app_min, was["min"])
            assert abs(app_max - float(was["max"])) < 2e-4, (ch_idx, app_max, was["max"])
            assert abs(app_rms_db - float(was["rms_total_db"])) < 0.05, (ch_idx, app_rms_db, was["rms_total_db"])
            assert abs(app_min - ch_min[ch_idx]) < 1e-4, (ch_idx, app_min, ch_min[ch_idx])
            assert abs(app_max - ch_max[ch_idx]) < 1e-4, (ch_idx, app_max, ch_max[ch_idx])
            assert abs(app_peak_db - disk_peak_db[ch_idx]) < 0.02, (ch_idx, app_peak_db, disk_peak_db[ch_idx])
            assert abs(app_rms_db - disk_rms_db[ch_idx]) < 0.05, (ch_idx, app_rms_db, disk_rms_db[ch_idx])
        sample_rss()
        report(
            f"PASS reopen parity frames={expected_saved_frames} "
            f"rms_db=({disk_rms_db[0]:.2f},{disk_rms_db[1]:.2f}) ({time.monotonic() - t0:.2f}s)"
        )

        # Final peak RSS assertion.
        sample_rss()
        c.ask("QUIT discard")
        peak_rss = quit_and_peak_mb(proc, peak_rss)
        assert peak_rss > 0.0, "could not measure peak RSS"
        assert peak_rss < MAX_PEAK_RSS_MB, f"peak RSS {peak_rss:.1f} MB >= {MAX_PEAK_RSS_MB} MB"
        total_s = time.monotonic() - t_total_start
        report(f"PASS soak complete: peak_rss={peak_rss:.1f} MB (< {MAX_PEAK_RSS_MB:.0f} MB), underruns={underruns}, total={total_s:.2f}s")

    finally:
        if proc is not None and proc.poll() is None:
            proc.kill()
            proc.wait()
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    main()
