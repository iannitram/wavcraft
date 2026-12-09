#!/usr/bin/env python3
"""C4.4 & C4.7 alpha run: spectral marquee and lasso selections routed through masked effects.

    python3 tools/alpha/c4-band.py --exe <wavcraft binary> [--port 47244] [--keep]
    python3 tools/alpha/c4-band.py --selftest

Synthesizes a 5 s 48 kHz mono 16-bit WAV of seeded pink noise (-30 dBFS) plus a 1 kHz sine
(-12 dBFS), launches WavCraft with WAVCRAFT_NO_AUDIO=1 in an isolated scratch folder, and checks:
  1. GESTURE marquee 96000 144000 900 1100 + EFFECT amplify left_db=-20 drops 1 kHz by 20 +/- 1.5 dB
     while leaving 2-8 kHz within 0.5 dB and pre-1.9 s samples bit-identical.
  2. Undo restores bit-identical samples.
  3. EFFECT_DIALOG amplify left_db=-20 + EFFECT_DIALOG OK also routes through the live band.
  4. GESTURE lasso <4 corners> + EFFECT amplify left_db=-20 drops 1 kHz by 20 +/- 1.5 dB
     while leaving 2-8 kHz within 0.5 dB and pre-1.9 s samples bit-identical.
"""
import argparse, cmath, math, os, shutil, socket, struct, subprocess, sys, tempfile, time, wave

RATE = 48000
FRAMES = 5 * RATE


def pink_noise(frames, seed=1):
    x = max(1, seed)
    b0 = b1 = b2 = 0.0
    out = [0.0] * frames
    mask64 = (1 << 64) - 1
    for i in range(frames):
        x ^= (x >> 12) & mask64
        x ^= (x << 25) & mask64
        x ^= (x >> 27) & mask64
        v = (x * 0x2545F4914F6CDD1D) & mask64
        w = (v >> 11) / float(1 << 52) - 1.0
        b0 = 0.99765 * b0 + w * 0.0990460
        b1 = 0.96300 * b1 + w * 0.2965164
        b2 = 0.57000 * b2 + w * 0.5700000
        out[i] = (b0 + b1 + b2 + w * 0.1848) * 0.25
    return out


def make_test_signal():
    noise = pink_noise(FRAMES, 1)
    rms = math.sqrt(sum(v * v for v in noise) / FRAMES)
    k = 0.031623 / rms
    two_pi_f = 2.0 * math.pi * 1000.0 / RATE
    return [noise[i] * k + 0.251189 * math.sin(two_pi_f * i) for i in range(FRAMES)]


def write_mono_wav(path, samples):
    buf = bytearray(len(samples) * 2)
    for i, s in enumerate(samples):
        v = max(-32768, min(32767, int(round(s * 32767.0))))
        struct.pack_into("<h", buf, i * 2, v)
    with wave.open(path, "wb") as w:
        w.setnchannels(1)
        w.setsampwidth(2)
        w.setframerate(RATE)
        w.writeframes(bytes(buf))


def read_mono_wav(path):
    with wave.open(path, "rb") as w:
        assert w.getnchannels() == 1 and w.getsampwidth() == 2 and w.getframerate() == RATE
        raw = w.readframes(w.getnframes())
    n = len(raw) // 2
    ints = struct.unpack(f"<{n}h", raw)
    return ints, [v / 32768.0 for v in ints]


def fft_radix2(buf):
    n = len(buf)
    j = 0
    for i in range(1, n):
        bit = n >> 1
        while j & bit:
            j ^= bit
            bit >>= 1
        j ^= bit
        if i < j:
            buf[i], buf[j] = buf[j], buf[i]
    length = 2
    while length <= n:
        ang = -2.0 * math.pi / length
        wlen = cmath.rect(1.0, ang)
        half = length // 2
        for i in range(0, n, length):
            w = 1.0 + 0.0j
            for k in range(half):
                u = buf[i + k]
                v = buf[i + k + half] * w
                buf[i + k] = u + v
                buf[i + k + half] = u - v
                w *= wlen
        length <<= 1
    return buf


def band_power(samples, lo_hz, hi_hz):
    n = 4096
    win = [0.5 * (1.0 - math.cos(2.0 * math.pi * i / n)) for i in range(n)]
    lo_bin = max(0, int(math.ceil(lo_hz * n / RATE)))
    hi_bin = min(n // 2, int(math.floor(hi_hz * n / RATE)))
    total = 0.0
    for start in range(105600, 134400, 4096):
        block = [complex(samples[start + i] * win[i], 0.0) for i in range(n)]
        fft_radix2(block)
        for b in range(lo_bin, hi_bin + 1):
            c = block[b]
            total += c.real * c.real + c.imag * c.imag
    return total


def db_change(after_p, before_p):
    return 10.0 * math.log10(max(after_p, 1e-30) / max(before_p, 1e-30))


class Control:
    def __init__(self, port, token):
        for _ in range(80):
            try:
                self.s = socket.create_connection(("127.0.0.1", port), timeout=120)
                break
            except OSError:
                time.sleep(0.25)
        else:
            raise RuntimeError(f"no control channel on port {port}")
        self.f = self.s.makefile("rw", encoding="utf-8")
        if self.ask(f"TOKEN {token}") != "OK":
            raise RuntimeError("token refused")

    def ask(self, line):
        self.f.write(line + "\n")
        self.f.flush()
        return self.f.readline().strip()

    def wait_idle(self):
        for _ in range(240):
            st = self.ask("STATE")
            words = dict(kv.split("=", 1) for kv in st.split()[1:] if "=" in kv)
            if words.get("busy") == "0":
                return words
            time.sleep(0.1)
        raise RuntimeError("timed out waiting for busy=0")

    def open(self, path):
        ans = self.ask(f"OPEN {path}")
        if ans != "OK":
            raise RuntimeError(f"OPEN failed: {ans}")
        for _ in range(240):
            words = self.wait_idle()
            if int(words.get("frames", "0")) > 0:
                return words
            time.sleep(0.1)
        raise RuntimeError("open timed out")

    def save(self, path):
        ans = self.ask(f"SAVE {path}")
        if not ans.startswith("OK"):
            raise RuntimeError(f"SAVE failed: {ans}")
        self.wait_idle()


def selftest():
    sig = make_test_signal()
    p1k = band_power(sig, 900.0, 1100.0)
    p2k = band_power(sig, 2000.0, 8000.0)
    assert p1k > p2k, f"expected 1 kHz tone above pink noise: {p1k} vs {p2k}"
    scaled = [v * 0.1 for v in sig]
    delta = db_change(band_power(scaled, 900.0, 1100.0), p1k)
    assert abs(delta + 20.0) < 0.01, f"expected -20 dB, got {delta}"
    print("PASS selftest: signal synthesis and FFT band power")
    return 0


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--exe")
    ap.add_argument("--port", type=int, default=47244)
    ap.add_argument("--keep", action="store_true")
    ap.add_argument("--selftest", action="store_true")
    args = ap.parse_args()
    if args.selftest:
        return selftest()
    if not args.exe:
        ap.error("--exe is required unless --selftest is given")

    work = tempfile.mkdtemp(prefix="wavcraft-c4-band.")
    home, logs, sessions = (os.path.join(work, d) for d in ("home", "logs", "sessions"))
    os.makedirs(home)
    token_file = os.path.join(work, "control.token")
    checks = []

    def check(label, ok, detail=""):
        checks.append((label, bool(ok), detail))
        print(("PASS " if ok else "FAIL ") + label + (f"  [{detail}]" if detail else ""), flush=True)

    src_wav = os.path.join(work, "input.wav")
    write_mono_wav(src_wav, make_test_signal())
    orig_ints, orig_floats = read_mono_wav(src_wav)
    base_1k = band_power(orig_floats, 900.0, 1100.0)
    base_hi = band_power(orig_floats, 2000.0, 8000.0)

    env = dict(
        os.environ,
        HOME=home,
        USERPROFILE=home,
        WAVCRAFT_SESSION_DIR=sessions,
        WAVCRAFT_LOG_DIR=logs,
        XDG_CONFIG_HOME=os.path.join(home, ".config"),
        XDG_CACHE_HOME=os.path.join(home, ".cache"),
        WAVCRAFT_CONTROL_PORT=str(args.port),
        WAVCRAFT_CONTROL_TOKEN_FILE=token_file,
        RUST_BACKTRACE="1",
        WAVCRAFT_NO_AUDIO="1",
        WAVCRAFT_NO_AUDIO_RATE=str(RATE),
    )
    err_path = os.path.join(work, "stderr.log")
    err = open(err_path, "w")
    proc = subprocess.Popen([args.exe], env=env, stdout=err, stderr=err)
    try:
        for _ in range(80):
            if os.path.exists(token_file):
                break
            time.sleep(0.25)
        c = Control(args.port, open(token_file).read().strip())
        c.open(src_wav)

        # 1. Marquee + EFFECT verb
        m_ans = c.ask("GESTURE marquee 96000 144000 900 1100")
        check("GESTURE marquee sets selection and band", m_ans == "OK selection=96000-144000 band=900-1100", m_ans)

        e_ans = c.ask("EFFECT amplify left_db=-20")
        check("EFFECT amplify in marquee band succeeds", e_ans.startswith("OK ") and "changed=1" in e_ans, e_ans)

        out_marquee = os.path.join(work, "marquee.wav")
        c.save(out_marquee)
        m_ints, m_floats = read_mono_wav(out_marquee)
        m_1k = db_change(band_power(m_floats, 900.0, 1100.0), base_1k)
        m_hi = db_change(band_power(m_floats, 2000.0, 8000.0), base_hi)
        check("marquee: 1 kHz drops by 20 +/- 1.5 dB", abs(m_1k + 20.0) <= 1.5, f"{m_1k:.2f} dB")
        check("marquee: 2-8 kHz noise changes under 0.5 dB", abs(m_hi) <= 0.5, f"{m_hi:.2f} dB")
        check("marquee: audio before 1.9 s is bit-identical", m_ints[:91200] == orig_ints[:91200])

        # 2. Undo restores bit-identical samples
        u_ans = c.ask("ACTION edit.undo")
        check("Undo reverses band effect in one step", u_ans.startswith("OK "), u_ans)
        out_undo = os.path.join(work, "undo.wav")
        c.save(out_undo)
        u_ints, _ = read_mono_wav(out_undo)
        check("Undo restores bit-identical samples", u_ints == orig_ints)

        # 3. Marquee + EFFECT_DIALOG path
        c.ask("GESTURE marquee 96000 144000 900 1100")
        d_open = c.ask("EFFECT_DIALOG amplify left_db=-20")
        d_ok = c.ask("EFFECT_DIALOG OK")
        check("EFFECT_DIALOG OK runs in marquee band", d_open == "OK" and d_ok.startswith("OK ") and "changed=1" in d_ok, f"{d_open}; {d_ok}")
        out_dlg = os.path.join(work, "dialog.wav")
        c.save(out_dlg)
        _, d_floats = read_mono_wav(out_dlg)
        d_1k = db_change(band_power(d_floats, 900.0, 1100.0), base_1k)
        d_hi = db_change(band_power(d_floats, 2000.0, 8000.0), base_hi)
        check("dialog: 1 kHz drops by 20 +/- 1.5 dB and 2-8 kHz stays within 0.5 dB", abs(d_1k + 20.0) <= 1.5 and abs(d_hi) <= 0.5, f"1k={d_1k:.2f} hi={d_hi:.2f}")
        c.ask("ACTION edit.undo")

        # 4. Lasso + EFFECT verb
        l_ans = c.ask("GESTURE lasso 96000,900 144000,900 144000,1100 96000,1100")
        check("GESTURE lasso sets outline and time extent", l_ans == "OK selection=96000-144000 band=lasso:900-1100 points=4", l_ans)
        le_ans = c.ask("EFFECT amplify left_db=-20")
        check("EFFECT amplify in lasso outline succeeds", le_ans.startswith("OK ") and "changed=1" in le_ans, le_ans)
        out_lasso = os.path.join(work, "lasso.wav")
        c.save(out_lasso)
        l_ints, l_floats = read_mono_wav(out_lasso)
        l_1k = db_change(band_power(l_floats, 900.0, 1100.0), base_1k)
        l_hi = db_change(band_power(l_floats, 2000.0, 8000.0), base_hi)
        check("lasso: 1 kHz drops by 20 +/- 1.5 dB", abs(l_1k + 20.0) <= 1.5, f"{l_1k:.2f} dB")
        check("lasso: 2-8 kHz noise changes under 0.5 dB", abs(l_hi) <= 0.5, f"{l_hi:.2f} dB")
        check("lasso: audio before 1.9 s is bit-identical", l_ints[:91200] == orig_ints[:91200])

        q_ans = c.ask("QUIT discard")
        check("QUIT discard closes cleanly", q_ans == "OK", q_ans)
        proc.wait(30)
    except Exception as exc:
        check("run finished without exception", False, f"{type(exc).__name__}: {exc}")
        proc.kill()
    finally:
        err.close()

    log_files = [os.path.join(d, f) for d, _, fs in os.walk(logs) for f in fs if f == "wavcraft.log"]
    errors = [line.strip()[:200] for p in log_files for line in open(p, errors="replace") if " ERROR " in line]
    check("no ERROR lines in wavcraft.log", not errors, "; ".join(errors[:3]))

    passed = sum(1 for _, ok, _ in checks if ok)
    total = len(checks)
    print(f"{passed}/{total} checks passed", flush=True)
    if not args.keep:
        shutil.rmtree(work, ignore_errors=True)
    return 0 if passed == total else 1


if __name__ == "__main__":
    sys.exit(main())
