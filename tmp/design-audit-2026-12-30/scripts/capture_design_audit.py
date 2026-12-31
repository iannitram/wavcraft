#!/usr/bin/env python3
"""Capture a rich, populated visual audit gallery of WavCraft across faces, themes, sizes,
panels, menus, core dialogs, and the new Audition 2025 effect dialogs."""
import concurrent.futures, json, math, os, queue, shutil, socket, struct, subprocess, sys, tempfile, time, wave

EXE = os.path.abspath("target/release/wavcraft")
OUT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "shots"))


def write_rich_wav(path, seconds=6, rate=48000):
    """Stereo WAV with varied envelope, silence gap, and high peak for realistic visuals."""
    n = rate * seconds
    buf = bytearray()
    for i in range(n):
        t = i / rate
        if 1.8 <= t <= 3.5:
            l = r = 0
        elif 4.5 <= t <= 4.68:
            v = int(32720 * math.sin(2 * math.pi * 1000 * t))
            l, r = v, v
        else:
            env = (0.35 + 0.65 * abs(math.sin(2 * math.pi * 1.7 * t))) * (0.6 + 0.4 * math.sin(2 * math.pi * 0.4 * t))
            l = int(18000 * env * (0.6 * math.sin(2 * math.pi * 240 * t) + 0.25 * math.sin(2 * math.pi * 720 * t) + 0.15 * math.sin(2 * math.pi * 2200 * t)))
            r = int(15000 * env * (0.5 * math.sin(2 * math.pi * 310 * t) + 0.3 * math.sin(2 * math.pi * 930 * t) + 0.2 * math.sin(2 * math.pi * 3400 * t)))
        buf += struct.pack("<hh", max(-32768, min(32767, l)), max(-32768, min(32767, r)))
    with wave.open(path, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(bytes(buf))


def start_display():
    r, w = os.pipe()
    proc = subprocess.Popen(
        ["Xvfb", "-displayfd", str(w), "-screen", "0", "4000x3000x24", "-nolisten", "tcp"],
        pass_fds=(w,),
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    os.close(w)
    with os.fdopen(r) as f:
        num = f.readline().strip()
    return proc, ":" + num


class ShotApp:
    def __init__(self, work, display, width, height, file_arg=None, scale=1):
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
            DISPLAY=display,
            WINIT_X11_SCALE_FACTOR=str(scale),
            WAVCRAFT_NO_AUDIO="1",
            WAVCRAFT_FAKE_INPUT="sine:440:-12",
            WAVCRAFT_CONTROL_PORT=str(self.port),
            WAVCRAFT_CONTROL_TOKEN_FILE=self.token,
        )
        env.pop("WAYLAND_DISPLAY", None)
        self.log = open(os.path.join(work, "app.log"), "w")
        args = [EXE] + ([file_arg] if file_arg else [])
        self.proc = subprocess.Popen(args, env=env, stdout=self.log, stderr=self.log)
        for _ in range(250):
            if self.proc.poll() is not None:
                raise RuntimeError(f"exited {self.proc.returncode}")
            if os.path.exists(self.token) and os.path.getsize(self.token) > 0:
                try:
                    self.sock = socket.create_connection(("127.0.0.1", self.port), timeout=30)
                    break
                except OSError:
                    pass
            time.sleep(0.1)
        else:
            raise RuntimeError("no control channel")
        self.f = self.sock.makefile("rw", encoding="utf-8")
        tok = open(self.token).read().strip()
        assert self.ask("TOKEN " + tok) == "OK"
        self.width, self.height, self.scale, self.display = width, height, scale, display
        self.ask("UI state")
        self.ask(f"UI size {width} {height}")

    def ask(self, line):
        ans = ""
        for _ in range(40):
            self.f.write(line + "\n")
            self.f.flush()
            ans = self.f.readline().strip()
            if not ans.endswith("ask again"):
                return ans
            time.sleep(0.08)
        return ans

    def idle(self):
        for _ in range(200):
            if " busy=0 " in self.ask("STATE") + " ":
                return
            time.sleep(0.08)

    def settle(self, frames=6, pause=0.35):
        st = self.ask("UI state")
        first = 0
        for part in st.split()[1:]:
            if part.startswith("frame="):
                first = int(part.split("=")[1])
        for _ in range(120):
            time.sleep(0.02)
            st = self.ask("UI state")
            kv = dict(p.split("=") for p in st.split()[1:] if "=" in p)
            if kv.get("pending") == "0" and int(kv.get("frame", "0")) >= first + frames:
                break
        time.sleep(pause)
        self.ask("UI state")

    def snap(self, name):
        self.settle()
        out = os.path.join(OUT, f"{name}.png")
        geom = f"{self.width * self.scale}x{self.height * self.scale}+0+0"
        subprocess.run(
            ["import", "-display", self.display, "-window", "root", "-crop", geom, "+repage", out],
            check=True,
            timeout=30,
        )
        return out

    def close(self):
        for h in (self.f, self.sock):
            try:
                h.close()
            except Exception:
                pass
        if self.proc.poll() is None:
            self.proc.kill()
        self.proc.wait(10)
        self.log.close()


# Each job: (name, width, height, theme, empty, steps)
JOBS = [
    # 1. Main Studio faces (Dark & Light, 1440x900 & 1280x800 handheld, populated)
    ("01_studio_dark_1440", 1440, 900, "dark", False, [
        "SELECT 24000 72000", "ACTION marker.add", "SELECT 160000 220000", "ACTION marker.add",
        "SELECT 48000 130000", "CHECK run", "!wait_check", "RACK set 1 parametric_eq", "RACK set 2 dynamics", "RACK set 3 studio_reverb",
    ]),
    ("02_studio_light_1440", 1440, 900, "light", False, [
        "SELECT 24000 72000", "ACTION marker.add", "SELECT 48000 130000", "CHECK run", "!wait_check",
        "RACK set 1 parametric_eq", "RACK set 2 dynamics",
    ]),
    ("03_studio_dark_1280", 1280, 800, "dark", False, [
        "SELECT 48000 130000", "ACTION marker.add", "CHECK run", "!wait_check",
    ]),
    ("04_studio_empty_dark", 1440, 900, "dark", True, []),
    ("05_studio_empty_light", 1440, 900, "light", True, []),

    # 2. Podcast face (all 4 steps + empty + light)
    ("06_podcast_empty_dark", 1280, 800, "dark", True, ["FACE podcast", "STEP record"]),
    ("07_podcast_record_dark", 1280, 800, "dark", False, ["FACE podcast", "STEP record", "ACTION meter.input.toggle"]),
    ("08_podcast_clean_dark", 1440, 900, "dark", False, ["FACE podcast", "STEP clean", "SELECT 48000 130000", "CHECK run", "!wait_check"]),
    ("09_podcast_check_dark", 1440, 900, "dark", False, ["FACE podcast", "STEP check", "CHECK run", "!wait_check"]),
    ("10_podcast_publish_dark", 1440, 900, "dark", False, ["FACE podcast", "STEP publish", "CHECK run", "!wait_check"]),
    ("11_podcast_clean_light", 1440, 900, "light", False, ["FACE podcast", "STEP clean", "SELECT 48000 130000"]),

    # 3. Workbench layout & Two files open
    ("12_workbench_dark_1440", 1440, 900, "dark", False, ["PREF set layout_style workbench", "SELECT 48000 130000"]),
    ("13_workbench_dark_1280", 1280, 800, "dark", False, ["PREF set layout_style workbench", "SELECT 48000 130000"]),
    ("14_two_files_dark", 1440, 900, "dark", False, ["!open_second", "SELECT 24000 96000", "PANEL activate files"]),

    # 4. Populated Panels (docked, floating, maximized)
    ("15_panels_markers_findings_time", 1440, 900, "dark", False, [
        "SELECT 24000 24000", "ACTION marker.add", "SELECT 48000 144000", "ACTION marker.add",
        "CHECK run", "!wait_check", "PANEL activate markers", "PANEL activate findings", "PANEL activate time",
    ]),
    ("16_panels_history_transport_metadata", 1440, 900, "dark", False, [
        "ACTION effect.reverse", "ACTION effect.invert", "PANEL activate history", "PANEL activate transport",
        "UI click #0 View", "UI click Metadata Panel",
    ]),
    ("17_panels_match_properties_tools", 1440, 900, "dark", False, [
        "PANEL activate tools", "PANEL activate match", "PANEL activate properties",
    ]),
    ("18_panels_transcript_zoom_playlist", 1440, 900, "dark", False, [
        "PANEL activate playlist", "PANEL activate transcript", "PANEL activate zoom",
    ]),
    ("19_panels_floated_default", 1440, 900, "dark", False, [
        "RACK set 1 mastering", "RACK set 2 studio_reverb",
        "PANEL float rack 260 120 420 440", "PANEL float markers 720 140 380 340",
    ]),
    ("20_panel_maximized_findings", 1440, 900, "dark", False, [
        "CHECK run", "!wait_check", "PANEL activate findings", "PANEL maximize findings",
    ]),

    # 5. Menus
    ("21_menu_file", 1440, 900, "dark", False, ["UI click #0 File"]),
    ("22_menu_edit", 1440, 900, "dark", False, ["UI click #0 Edit"]),
    ("23_menu_effects", 1440, 900, "dark", False, ["UI click #0 Effects"]),
    ("24_menu_view", 1440, 900, "dark", False, ["UI click #0 View"]),

    # 6. Core Dialogs
    ("25_dialog_save_as_dark", 1440, 900, "dark", False, ["UI click #0 File", "UI click Save As…"]),
    ("26_dialog_save_as_light", 1440, 900, "light", False, ["UI click #0 File", "UI click Save As…"]),
    ("27_dialog_prefs_appearance", 1440, 900, "dark", False, ["UI click #0 Edit", "UI hover Preferences", "UI click Appearance…"]),
    ("28_dialog_prefs_audio", 1440, 900, "dark", False, ["UI click #0 Edit", "UI hover Preferences", "UI click Audio Hardware…"]),
    ("29_dialog_prefs_loudness", 1440, 900, "dark", False, ["UI click #0 Edit", "UI hover Preferences", "UI click Loudness…"]),
    ("30_dialog_shortcuts", 1440, 900, "dark", False, ["UI click #0 Edit", "UI click Keyboard Shortcuts…"]),
    ("31_dialog_new_recording", 1440, 900, "dark", False, ["UI click #0 File", "UI click New Recording…"]),
    ("32_dialog_mic_check", 1440, 900, "dark", False, ["ACTION meter.input.micCheck"]),
    ("33_dialog_convert", 1440, 900, "dark", False, ["ACTION edit.convertSampleType"]),
    ("34_dialog_about", 1440, 900, "dark", False, ["ABOUT"]),
    ("35_dialog_amp_stats", 1440, 900, "dark", False, ["UI click #0 Window", "UI click Amplitude/Loudness Statistics"]),

    # 7. NEW Audition 2025 Parity Effect Dialogs + Key Core Effect Dialogs
    ("36_effect_mastering_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG mastering"]),
    ("37_effect_mastering_light", 1440, 900, "light", False, ["EFFECT_DIALOG mastering"]),
    ("38_effect_studio_reverb_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG studio_reverb"]),
    ("39_effect_distortion_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG distortion"]),
    ("40_effect_distortion_light", 1440, 900, "light", False, ["EFFECT_DIALOG distortion"]),
    ("41_effect_center_channel_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG center_channel"]),
    ("42_effect_vocal_enhancer_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG vocal_enhancer"]),
    ("43_effect_fft_filter_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG fft_filter"]),
    ("44_effect_fft_filter_light", 1440, 900, "light", False, ["EFFECT_DIALOG fft_filter"]),
    ("45_effect_parametric_eq_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG parametric_eq"]),
    ("46_effect_parametric_eq_light", 1440, 900, "light", False, ["EFFECT_DIALOG parametric_eq"]),
    ("47_effect_dehummer_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG dehummer"]),
    ("48_effect_dynamics_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG dynamics"]),
    ("49_effect_noise_reduction_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG noise_reduction"]),
    ("50_effect_graphic_eq_dark", 1440, 900, "dark", False, ["EFFECT_DIALOG graphic_eq"]),

    # 8. States: Busy + Error
    ("51_state_busy_dark", 1440, 900, "dark", False, ["SELECT 0 240000", "JOB testslow 15000"]),
    ("52_state_error_dark", 1440, 900, "dark", False, ["OPEN /nonexistent/episode_2026_final_take_07_very_long_filename.wav"]),
]


def run_job(job, free, files):
    name, w, h, theme, empty, steps = job
    disp = free.get()
    work = tempfile.mkdtemp(prefix=f"shot_{name}_")
    try:
        app = ShotApp(work, disp, w, h, None if empty else files["wav"])
        try:
            app.ask(f"PREF set theme {theme}")
            app.idle()
            app.settle(frames=4, pause=0.2)
            working = False
            for s in steps:
                if s == "!open_second":
                    app.ask(f"OPEN {files['second']}")
                    app.idle()
                elif s == "!wait_check":
                    for _ in range(100):
                        if "running=0" in app.ask("CHECK state"):
                            break
                        time.sleep(0.1)
                else:
                    app.ask(s)
                    if s.startswith("JOB "):
                        working = True
                    elif not working and not s.startswith("UI "):
                        app.idle()
                app.settle(frames=2, pause=0.1)
            path = app.snap(name)
            return (name, "OK", path)
        finally:
            app.close()
    except Exception as e:
        return (name, f"FAIL: {e}", "")
    finally:
        shutil.rmtree(work, ignore_errors=True)
        free.put(disp)


def main():
    os.makedirs(OUT, exist_ok=True)
    scratch = tempfile.mkdtemp(prefix="shots_wavs_")
    displays = []
    free = queue.Queue()
    try:
        files = {
            "wav": os.path.join(scratch, "episode_interview_48k.wav"),
            "second": os.path.join(scratch, "intro_music_bed.wav"),
        }
        write_rich_wav(files["wav"], 6)
        write_rich_wav(files["second"], 3)
        for _ in range(4):
            d = start_display()
            displays.append(d)
            free.put(d[1])
        t0 = time.time()
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            res = list(pool.map(lambda j: run_job(j, free, files), JOBS))
        ok = sum(1 for r in res if r[1] == "OK")
        print(f"CAPTURED {ok}/{len(res)} in {time.time() - t0:.1f}s")
        for r in res:
            if r[1] != "OK":
                print("  ERR:", r)
    finally:
        for proc, _ in displays:
            proc.kill()
            proc.wait()
        shutil.rmtree(scratch, ignore_errors=True)


if __name__ == "__main__":
    main()
