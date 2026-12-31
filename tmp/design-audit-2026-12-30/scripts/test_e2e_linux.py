#!/usr/bin/env python3
"""Comprehensive live Linux E2E test of WavCraft: real ALSA recording, fake-input recording,
all export formats, effects (including Audition 2025 parity), panels, faces, and CLI/MCP."""
import json, math, os, shutil, socket, struct, subprocess, sys, tempfile, time, wave

EXE = os.path.abspath("target/release/wavcraft")
FINDINGS = []
RESULTS = []


def record(area, name, ok, detail=""):
    tag = "PASS" if ok else "FAIL"
    RESULTS.append((area, name, tag, detail))
    print(f"[{tag}] {area} :: {name} -- {detail}", flush=True)
    if not ok:
        FINDINGS.append((area, name, detail))


def write_test_wav(path, seconds=4, rate=48000):
    """Stereo 16-bit WAV with speech-like amplitude modulation, a 1.6s silence, and a loud peak."""
    n = rate * seconds
    buf = bytearray()
    for i in range(n):
        t = i / rate
        if 1.2 <= t <= 2.8:
            # silence gap for Episode Check / Delete Silence
            l = r = 0
        elif 3.2 <= t <= 3.35:
            # near-clipping peak for Episode Check / loudness
            v = int(32700 * math.sin(2 * math.pi * 880 * t))
            l, r = v, v
        else:
            env = 0.5 + 0.5 * math.sin(2 * math.pi * 3.0 * t)
            l = int(14000 * env * (0.7 * math.sin(2 * math.pi * 220 * t) + 0.3 * math.sin(2 * math.pi * 660 * t)))
            r = int(12000 * env * (0.6 * math.sin(2 * math.pi * 330 * t) + 0.4 * math.sin(2 * math.pi * 550 * t)))
        buf += struct.pack("<hh", max(-32768, min(32767, l)), max(-32768, min(32767, r)))
    with wave.open(path, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(bytes(buf))


class AppSession:
    def __init__(self, work, extra_env=None, file_arg=None):
        self.work = work
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            self.port = s.getsockname()[1]
        self.token = os.path.join(work, "control.token")
        dirs = {
            "HOME": os.path.join(work, "home"),
            "XDG_CONFIG_HOME": os.path.join(work, "config"),
            "XDG_CACHE_HOME": os.path.join(work, "cache"),
            "XDG_DATA_HOME": os.path.join(work, "data"),
            "WAVCRAFT_SESSION_DIR": os.path.join(work, "sessions"),
            "WAVCRAFT_LOG_DIR": os.path.join(work, "logs"),
        }
        for d in dirs.values():
            os.makedirs(d, exist_ok=True)
        env = dict(
            os.environ,
            **dirs,
            WAVCRAFT_CONTROL_PORT=str(self.port),
            WAVCRAFT_CONTROL_TOKEN_FILE=self.token,
            RUST_LOG="info",
        )
        if extra_env:
            env.update(extra_env)
        self.log_path = os.path.join(work, "stderr.log")
        self.log = open(self.log_path, "w")
        args = [EXE] + ([file_arg] if file_arg else [])
        self.proc = subprocess.Popen(args, env=env, stdout=self.log, stderr=self.log)
        for _ in range(200):
            if os.path.exists(self.token) and os.path.getsize(self.token) > 0:
                break
            if self.proc.poll() is not None:
                raise RuntimeError(f"App exited early with {self.proc.returncode}")
            time.sleep(0.1)
        if not (os.path.exists(self.token) and os.path.getsize(self.token) > 0):
            raise RuntimeError("Control token never appeared")
        self.tok = open(self.token).read().strip()

    def ask(self, cmd, timeout=30):
        for _ in range(40):
            s = socket.create_connection(("127.0.0.1", self.port), timeout=timeout)
            s.sendall(f"TOKEN {self.tok}\n{cmd}\n".encode())
            s.shutdown(socket.SHUT_WR)
            out = b""
            while True:
                c = s.recv(8192)
                if not c:
                    break
                out += c
            s.close()
            lines = out.decode(errors="replace").strip().splitlines()
            ans = lines[-1] if lines else ""
            if not ans.endswith("ask again"):
                return ans
            time.sleep(0.1)
        return ans

    def idle(self, limit=30):
        t0 = time.time()
        while time.time() - t0 < limit:
            st = self.ask("STATE")
            if " busy=0 " in st + " ":
                return st
            time.sleep(0.1)
        return self.ask("STATE")

    def close(self):
        try:
            self.ask("QUIT discard", timeout=5)
        except Exception:
            pass
        for _ in range(40):
            if self.proc.poll() is not None:
                break
            time.sleep(0.1)
        if self.proc.poll() is None:
            self.proc.terminate()
            try:
                self.proc.wait(5)
            except subprocess.TimeoutExpired:
                self.proc.kill()
                self.proc.wait(5)
        self.log.close()
        return self.proc.returncode


def test_real_alsa_recording():
    work = tempfile.mkdtemp(prefix="wc_alsa_")
    try:
        app = AppSession(work, extra_env={})
        ai = app.ask("AUDIOINFO")
        record("alsa", "AUDIOINFO", ai.startswith("OK") and "host=ALSA" in ai, ai)
        ap = app.ask("AUDIOPROFILE list")
        record("alsa", "AUDIOPROFILE list", ap.startswith("OK"), ap)

        # Input monitoring toggle/arm on real ALSA
        arm = app.ask("ACTION meter.input.arm")
        tog = app.ask("ACTION meter.input.toggle")
        time.sleep(0.4)
        mt = app.ask("METERS")
        record("alsa", "input meter real ALSA", mt.startswith("OK"), f"arm={arm} tog={tog} meters={mt}")

        # Real ALSA Mic Check (2s)
        mc = app.ask("MICCHECK 2", timeout=15)
        record("alsa", "MICCHECK 2 real ALSA", mc.startswith("OK"), mc)

        # Real ALSA Record -> Pause -> Resume -> Stop
        r_start = app.ask("RECORD start")
        time.sleep(1.5)
        st_rec = app.ask("STATE")
        r_pause = app.ask("RECORD pause")
        time.sleep(0.4)
        st_pause = app.ask("STATE")
        r_res = app.ask("RECORD resume")
        time.sleep(0.8)
        r_stop = app.ask("RECORD stop")
        st_after = app.idle()
        ok_rec = r_start.startswith("OK") and "recording=1" in st_rec and r_stop.startswith("OK")
        frames = 0
        for tok in st_after.split():
            if tok.startswith("frames="):
                frames = int(tok.split("=")[1])
        record(
            "alsa",
            "live ALSA record/pause/resume/stop",
            ok_rec and frames > 0,
            f"start={r_start} pause={r_pause} resume={r_res} stop={r_stop} frames={frames} rec_st={st_rec[:160]}",
        )
        if frames > 0:
            out_wav = os.path.join(work, "live_take.wav")
            sv = app.ask(f"SAVE {out_wav}")
            app.idle()
            insp = subprocess.run([EXE, "inspect", out_wav], capture_output=True, text=True)
            record("alsa", "save & inspect live ALSA recording", sv.startswith("OK") and insp.returncode == 0, insp.stdout.strip().replace("\n", " | "))
        ec = app.close()
        record("alsa", "clean shutdown", ec == 0, f"exit={ec}")
    finally:
        shutil.rmtree(work, ignore_errors=True)


def test_fake_input_recording():
    work = tempfile.mkdtemp(prefix="wc_fake_")
    try:
        app = AppSession(work, extra_env={"WAVCRAFT_FAKE_INPUT": "sine:440:-12"})
        mc = app.ask("MICCHECK 2", timeout=15)
        record("record", "MICCHECK 2 fake 440Hz -12dBFS", mc.startswith("OK") and "verdict=ok" in mc, mc)
        r1 = app.ask("RECORD start")
        time.sleep(1.5)
        st1 = app.ask("STATE")
        r2 = app.ask("RECORD stop")
        st2 = app.idle()
        stats = app.ask("STATS")
        loud = app.ask("LOUDNESS")
        frames = 0
        for tok in st2.split():
            if tok.startswith("frames="):
                frames = int(tok.split("=")[1])
        record("record", "fake-input 440Hz record + STATS + LOUDNESS", r1.startswith("OK") and r2.startswith("OK") and frames > 20000 and stats.startswith("OK"), f"frames={frames} loud={loud}")
        ec = app.close()
        record("record", "clean shutdown", ec == 0, f"exit={ec}")
    finally:
        shutil.rmtree(work, ignore_errors=True)


def test_exports_and_formats():
    work = tempfile.mkdtemp(prefix="wc_exp_")
    try:
        src = os.path.join(work, "source.wav")
        write_test_wav(src, seconds=4, rate=48000)
        app = AppSession(work, extra_env={"WAVCRAFT_NO_AUDIO": "1"}, file_arg=src)
        st = app.idle()
        record("export", "open test WAV", "frames=192000" in st, st[:120])

        # Test SAVE across formats and bit depths
        cases = [
            ("out_16.wav", "bits=16", "WAV", "16-bit"),
            ("out_24.wav", "bits=24", "WAV", "24-bit"),
            ("out_32i.wav", "bits=32 float=0", "WAV", "32-bit integer"),
            ("out_32f.wav", "bits=32 float=1", "WAV", "32-bit float"),
            ("out_16.aiff", "bits=16 aiff=aiff", "AIFF", "16-bit"),
            ("out_24.aiff", "bits=24 aiff=aiff", "AIFF", "24-bit"),
            ("out_16.flac", "bits=16", "FLAC", "16-bit"),
            ("out_24.flac", "bits=24", "FLAC", "24-bit"),
            ("out.mp3", "", "MP3", ""),
        ]
        for fname, opts, exp_fmt, exp_bits in cases:
            p = os.path.join(work, fname)
            cmd = f"SAVE {p}" + (f" {opts}" if opts else "")
            ans = app.ask(cmd)
            app.idle()
            exists = os.path.exists(p) and os.path.getsize(p) > 0
            insp = subprocess.run([EXE, "inspect", p], capture_output=True, text=True) if exists else None
            out = insp.stdout.strip().replace("\n", " | ") if insp else f"MISSING (save={ans})"
            ok = ans.startswith("OK") and exists and insp.returncode == 0 and (exp_fmt in out) and (not exp_bits or exp_bits in out)
            record("export", f"SAVE {fname} ({opts or 'default'})", ok, f"ans={ans} inspect={out}")

        # Test SAVE_SELECTION & EXPORT
        sel = app.ask("SELECT 48000 144000")
        p_sel = os.path.join(work, "sel_2s.wav")
        sv_sel = app.ask(f"SAVE_SELECTION {p_sel}")
        app.idle()
        insp = subprocess.run([EXE, "inspect", p_sel], capture_output=True, text=True)
        record("export", "SAVE_SELECTION 2s WAV", sv_sel.startswith("OK") and "96000 frames" in insp.stdout, f"ans={sv_sel} {insp.stdout.strip().replace(chr(10), ' | ')}")

        p_exp = os.path.join(work, "exported_copy.mp3")
        sv_exp = app.ask(f"EXPORT {p_exp}")
        app.idle()
        insp_exp = subprocess.run([EXE, "inspect", p_exp], capture_output=True, text=True) if os.path.exists(p_exp) else None
        record("export", "EXPORT copy MP3", sv_exp.startswith("OK") and insp_exp is not None and insp_exp.returncode == 0, f"ans={sv_exp} out={insp_exp.stdout.strip().replace(chr(10), ' | ') if insp_exp else 'missing'}")

        # Test EXPORT_RANGES with a range marker
        app.ask("SELECT 0 48000")
        app.ask("ACTION marker.add")
        rdir = os.path.join(work, "ranges")
        os.makedirs(rdir, exist_ok=True)
        er = app.ask(f"EXPORT_RANGES {rdir}")
        app.idle()
        rfiles = os.listdir(rdir)
        record("export", "EXPORT_RANGES", er.startswith("OK") and len(rfiles) >= 1, f"ans={er} files={rfiles}")

        # Test MATCH Loudness -> SAVE MP3 -> CHECK verify
        m_ans = app.ask("MATCH preset=podcast")
        app.idle()
        l_ans = app.ask("LOUDNESS")
        p_pod = os.path.join(work, "podcast.mp3")
        app.ask(f"SAVE {p_pod}")
        app.idle()
        v_ans = app.ask(f"CHECK verify {p_pod}")
        record("export", "MATCH podcast + SAVE MP3 + CHECK verify", m_ans.startswith("OK") and v_ans.startswith("OK"), f"match={m_ans} loud={l_ans} verify={v_ans}")

        # Test CONVERT sample type
        c_ans = app.ask("CONVERT rate=44100 channels=1 bits=16 dither=tpdf shaping=light quality=high")
        app.idle()
        p_conv = os.path.join(work, "conv_44k_mono.wav")
        app.ask(f"SAVE {p_conv} bits=16")
        app.idle()
        insp_c = subprocess.run([EXE, "inspect", p_conv], capture_output=True, text=True)
        record("export", "CONVERT 44.1kHz mono 16-bit + SAVE", c_ans.startswith("OK") and "44100 Hz" in insp_c.stdout and "Channels: 1" in insp_c.stdout, insp_c.stdout.strip().replace("\n", " | "))

        # Test error handling on bad export path & bad open
        bad_exp = app.ask(f"EXPORT {work}/does_not_exist_dir/out.wav")
        app.idle()
        record("export", "EXPORT to nonexistent dir reports error", bad_exp.startswith("ERR") or "ERR" in bad_exp, f"ans={bad_exp}")

        # Test CLI convert round-trips
        for ext in ("flac", "aiff", "mp3", "wav"):
            dst = os.path.join(work, f"cli_out.{ext}")
            r = subprocess.run([EXE, "convert", src, dst], capture_output=True, text=True)
            insp = subprocess.run([EXE, "inspect", dst], capture_output=True, text=True) if r.returncode == 0 else None
            record("cli", f"wavcraft convert -> .{ext}", r.returncode == 0 and insp is not None and insp.returncode == 0, f"rc={r.returncode} err={r.stderr.strip()} insp={insp.stdout.strip().replace(chr(10), ' | ') if insp else ''}")

        # Test MCP tools/list
        mcp_req = (
            '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}\n'
            '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}\n'
        )
        r_mcp = subprocess.run([EXE, "mcp"], input=mcp_req, capture_output=True, text=True, timeout=15)
        lines = [l for l in r_mcp.stdout.splitlines() if l.strip()]
        tools_count = 0
        if len(lines) >= 2:
            resp2 = json.loads(lines[1])
            tools_count = len(resp2.get("result", {}).get("tools", []))
        record("mcp", "initialize + tools/list", r_mcp.returncode == 0 and tools_count > 0, f"tools={tools_count}")

        ec = app.close()
        record("export", "clean shutdown", ec == 0, f"exit={ec}")
    finally:
        shutil.rmtree(work, ignore_errors=True)


def test_panels_effects_and_faces():
    work = tempfile.mkdtemp(prefix="wc_ui_")
    try:
        src = os.path.join(work, "episode.wav")
        write_test_wav(src, seconds=5, rate=48000)
        app = AppSession(work, extra_env={"WAVCRAFT_NO_AUDIO": "1"}, file_arg=src)
        app.idle()
        app.ask("UI size 1440 900")

        # Walk every panel
        panels = [
            "editor", "waveform", "spectral", "rack", "history", "selection",
            "playlist", "properties", "transport", "time", "zoom", "tools",
            "files", "markers", "match", "findings", "transcript", "levels",
        ]
        for pid in panels:
            a1 = app.ask(f"PANEL activate {pid}")
            pm = app.ask(f"PANELMENU {pid} list")
            ok = a1.startswith("OK")
            record("panels", f"activate + menu {pid}", ok, f"act={a1[:60]} menu={pm[:80]}")

        # Float, maximize, restore, layout switches
        for pid in ("rack", "markers", "findings", "transcript", "files", "match"):
            fl = app.ask(f"PANEL float {pid} 200 150 480 420")
            record("panels", f"float {pid}", fl.startswith("OK") and pid in fl, fl[:90])
        mx = app.ask("PANEL maximize rack")
        rs = app.ask("PANEL maximize rack")
        record("panels", "maximize & restore rack", mx.startswith("OK") and "maximized=rack" in mx and "maximized=-" in rs, f"mx={mx[:70]} rs={rs[:70]}")

        # Reset layout
        app.ask("WORKSPACE reset")

        # Studio vs Podcast steps + Workbench
        for step in ("record", "clean", "check", "publish"):
            f1 = app.ask("FACE podcast")
            s1 = app.ask(f"STEP {step}")
            st = app.ask("STATE")
            record("faces", f"Podcast step={step}", f1.startswith("OK") and s1.startswith("OK") and f"step={step}" in st, f"face={f1} step={s1}")
        app.ask("FACE studio")
        wb = app.ask("PREF set layout_style workbench")
        app.ask("UI state")
        std = app.ask("PREF set layout_style standard")
        record("faces", "Workbench <-> Standard switch", wb.startswith("OK") and std.startswith("OK"), f"wb={wb} std={std}")

        # Episode Check run + list + summary + fix + ab
        ck = app.ask("CHECK run")
        t0 = time.time()
        while time.time() - t0 < 20:
            cst = app.ask("CHECK state")
            if "running=0" in cst:
                break
            time.sleep(0.2)
        clist = app.ask("CHECK list")
        csum = app.ask("CHECK summary")
        record("check", "Episode Check run/list/summary", ck.startswith("OK") and "running=0" in cst and csum.startswith("OK"), f"state={cst} sum={csum} list={clist[:100]}")

        # Transcript run without model (should ask confirm or show state cleanly)
        tr_st = app.ask("TRANSCRIPT state")
        tr_run = app.ask("TRANSCRIPT run")
        time.sleep(0.3)
        tr_st2 = app.ask("TRANSCRIPT state")
        tr_no = app.ask("TRANSCRIPT confirm no")
        record("transcript", "TRANSCRIPT run -> confirm prompt -> confirm no", tr_st.startswith("OK"), f"before={tr_st} run={tr_run} after={tr_st2} no={tr_no}")

        # Test ALL effects list & open every effect dialog (including new Audition 2025 parity ones!)
        eff_list = app.ask("EFFECT")
        record("effects", "EFFECT registry list", eff_list.startswith("OK"), f"len={len(eff_list)}")
        new_and_core = [
            "distortion", "center_channel", "vocal_enhancer", "mastering", "studio_reverb",
            "fft_filter", "parametric_eq", "dehummer", "dynamics", "noise_reduction",
            "normalize", "amplify", "reverb", "plate", "delay", "echo", "analog_delay",
            "chorus", "flanger", "phaser", "pitch_shift", "saturator", "deesser",
            "speech_leveler", "graphic_eq", "high_pass", "low_pass", "notch",
            "phase_correction", "channel_mixer", "time_shift", "fade_in", "fade_out",
        ]
        for eid in new_and_core:
            op = app.ask(f"EFFECT_DIALOG {eid}")
            q = app.ask("EFFECT_DIALOG")
            cl = app.ask("EFFECT_DIALOG CANCEL")
            # Note: out-of-v1 effects like dehummer/dereverb may be gated in release builds
            record("effects", f"EFFECT_DIALOG {eid}", op.startswith("OK") and f"open={eid}" in q, f"open={op} state={q[:70]} cancel={cl}")

        # Test XMP + Metadata + Shortcuts + Frame times
        x1 = app.ask("XMP set dc:title TestEpisode")
        x2 = app.ask("XMP get dc:title")
        record("meta", "XMP set/get dc:title", x1.startswith("OK") and "TestEpisode" in x2, f"set={x1} get={x2}")
        ft = app.ask("FRAMETIMES")
        record("perf", "FRAMETIMES", ft.startswith("OK"), ft)

        ec = app.close()
        record("panels", "clean shutdown", ec == 0, f"exit={ec}")
    finally:
        shutil.rmtree(work, ignore_errors=True)


if __name__ == "__main__":
    test_real_alsa_recording()
    test_fake_input_recording()
    test_exports_and_formats()
    test_panels_effects_and_faces()
    print(f"\n=== SUMMARY: total={len(RESULTS)} pass={sum(1 for r in RESULTS if r[2]=='PASS')} fail={len(FINDINGS)} ===")
    for f in FINDINGS:
        print("  FAIL:", f)
