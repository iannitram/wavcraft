#!/usr/bin/env python3
"""S6.1: a screenshot of every surface a release build shows, through the control channel.

    python3 tools/alpha/design-shots.py (--build | --exe <release wavcraft binary>) --out <folder>
        [--only <regex on the surface id>] [--scale 1,2] [--theme light,dark] [--jobs N] [--list]

The surfaces are the rows of design-surfaces.tsv beside this script. Each is captured at each scale
and theme in a fresh app (scratch HOME, silent audio) on a private X server, as
<id>.<scale>x.<theme>.png, and manifest.json lists each with its name, the control lines that
opened it and its file. A surface that cannot be opened, or whose picture is blank or the same as
another surface's, has status "missing"; the exit code is 0 only when nothing is missing.
--build first builds the app as release.yml does (cargo build --release -p wavcraft --features
whisper) and captures that binary; the speech model prompt and transcript need that feature.
A part run: --only 'menu\\.' --scale 1 --theme dark takes about a minute.

Linux only: needs Xvfb, ImageMagick (import, convert, identify), libxkbcommon-x11 and a GL or
Vulkan driver (Mesa's software ones are enough: libegl1, libegl-mesa0, mesa-vulkan-drivers).

Step words that are not control lines: !empty (start with no file), !two (open a second file),
!idle (wait until no job runs), !crash (kill the app with unsaved work and start it again).
"""
import argparse, concurrent.futures, json, math, os, queue, re, shutil, socket, struct, subprocess, sys, tempfile, time, wave

HERE = os.path.dirname(os.path.abspath(__file__))
WIDTH, HEIGHT = 1400, 1200  # the window, in points
STATUS = 28  # the status bar's height, left out when two pictures are compared (it shows timings)
ROOT = os.path.dirname(os.path.dirname(HERE))
BUILD = ["cargo", "build", "--release", "-p", "wavcraft", "--features", "whisper"]  # as release.yml does


def build():
    """Build the release binary and give its path."""
    subprocess.run(BUILD, cwd=ROOT, check=True)
    target = os.path.join(ROOT, os.environ.get("CARGO_TARGET_DIR", "target"))
    return os.path.join(target, "release", "wavcraft")


def surfaces(path=os.path.join(HERE, "design-surfaces.tsv")):
    rows = []
    for line in open(path, encoding="utf-8"):
        if not line.strip() or line.startswith("#"):
            continue
        sid, name, covers, steps, expect, same = line.rstrip("\n").split("\t")
        rows.append({"id": sid, "name": name, "covers": covers, "same": None if same == "-" else same,
                     "steps": [] if steps == "-" else steps.split(" ; "), "expect": [] if expect == "-" else expect.split(" ; ")})
    return rows


def write_wav(path, seconds):
    rate = 48000
    with wave.open(path, "wb") as w:
        w.setnchannels(2)
        w.setsampwidth(2)
        w.setframerate(rate)
        w.writeframes(b"".join(struct.pack("<hh", int(12000 * math.sin(i / 17) * math.sin(i / 9000)),
                                           int(9000 * math.sin(i / 7) * abs(math.sin(i / 20000)))) for i in range(rate * seconds)))


class Failed(Exception):
    pass


class App:
    """One running app and its control connection, in the scratch folder `work`."""

    def __init__(self, exe, work, display, scale, file):
        with socket.socket() as s:
            s.bind(("127.0.0.1", 0))
            port = s.getsockname()[1]
        token = os.path.join(work, "control.token")
        dirs = {k: os.path.join(work, v) for k, v in (("HOME", "home"), ("USERPROFILE", "home"), ("XDG_CONFIG_HOME", "config"),
                ("XDG_CACHE_HOME", "cache"), ("XDG_DATA_HOME", "data"), ("WAVCRAFT_SESSION_DIR", "sessions"), ("WAVCRAFT_LOG_DIR", "logs"))}
        for d in dirs.values():
            os.makedirs(d, exist_ok=True)
        env = dict(os.environ, **dirs, DISPLAY=display, WINIT_X11_SCALE_FACTOR=str(scale), WAVCRAFT_NO_AUDIO="1",
                   WAVCRAFT_FAKE_INPUT="silence", WAVCRAFT_CONTROL_PORT=str(port), WAVCRAFT_CONTROL_TOKEN_FILE=token)
        env.pop("WAYLAND_DISPLAY", None)
        self.log = open(os.path.join(work, "stderr.log"), "a")
        self.proc = self.sock = self.f = None
        try:
            self.start(exe, env, file, port, token)
        except Exception as e:
            self.log.flush()
            with open(self.log.name, errors="replace") as f:
                tail = f.read()[-300:]
            self.close()
            raise Failed(f"the app did not start: {type(e).__name__}: {e}; its log ends: {tail!r}") from e

    def start(self, exe, env, file, port, token):
        """Start the process and open its control connection."""
        self.proc = subprocess.Popen([exe] + ([file] if file else []), env=env, stdout=self.log, stderr=self.log)
        for _ in range(300):
            if self.proc.poll() is not None:
                raise Failed(f"the app exited at start with {self.proc.returncode}")
            try:
                self.sock = socket.create_connection(("127.0.0.1", port), timeout=60)
                break
            except OSError:
                time.sleep(0.1)
        else:
            raise Failed("no control channel")
        self.f = self.sock.makefile("rw", encoding="utf-8")
        with open(token) as f:
            word = f.read().strip()
        if self.ask("TOKEN " + word) != "OK":
            raise Failed("token refused")

    def ask(self, line):
        """Send a control line. "ask again" means the screen was not looked at yet (nothing was
        done), so it is asked again: it must never pass for "not on screen"."""
        for _ in range(50):
            self.f.write(line + "\n")
            self.f.flush()
            answer = self.f.readline().strip()
            if not answer.endswith("ask again"):
                return answer
            time.sleep(0.1)
        raise Failed(f"{line!r} was never answered: {answer[:160]!r}")

    def ok(self, line):
        answer = self.ask(line)
        if not answer.startswith("OK"):
            raise Failed(f"{line!r} answered {answer[:160]!r}")
        return answer

    def settle(self, frames=4, pause=0.25):
        """Until the queued input is taken and `frames` more frames are drawn, then a moment for fades."""
        def state():
            return dict(w.split("=") for w in self.ok("UI state").split()[1:])
        first = int(state()["frame"])
        for _ in range(200):
            time.sleep(0.02)
            now = state()
            if now["pending"] == "0" and int(now["frame"]) >= first + frames:
                break
        time.sleep(pause)
        self.ask("UI state")
        time.sleep(0.05)

    def idle(self):
        for _ in range(300):
            if " busy=0 " in self.ask("STATE") + " ":
                return
            time.sleep(0.1)
        raise Failed("the app stayed busy")

    def close(self):
        for handle in (self.f, self.sock):
            if handle:
                try:
                    handle.close()
                except OSError:
                    pass  # the app is gone
        if self.proc:
            if self.proc.poll() is None:
                self.proc.kill()
            self.proc.wait(20)
        self.log.close()


def open_surface(exe, work, display, scale, theme, row, files, shot):
    """Start the app, run the row's steps, check what they should show and take the picture."""
    steps = row["steps"]
    file = None if "!empty" in steps else files["wav"]
    app = App(exe, work, display, scale, file)
    try:
        app.ok("UI state")
        app.ok(f"UI size {WIDTH} {HEIGHT}")
        app.ok(f"PREF set theme {theme}")
        if "!crash" in steps:
            app.ask("PREF set autosave_interval_secs 1")
        app.idle()
        app.settle()
        texts = [w for w in row["expect"] if not w.startswith("?")]
        working = False  # a JOB step leaves it busy through every later step
        for i, step in enumerate(steps):
            # Text that shows before the step meant to bring it up proves nothing.
            if i == len(steps) - 1 and step.startswith("UI "):
                for want in texts:
                    if app.ask(f"UI find {want}").startswith("OK"):
                        raise Failed(f"{want!r} is on screen before {step!r}")
            step = step.replace("{wav}", files["wav"]).replace("{second}", files["second"])
            if step == "!empty":
                continue
            elif step == "!two":
                app.ok(f"OPEN {files['second']}")
                app.idle()
            elif step == "!idle":
                app.idle()
            elif step == "!crash":
                app.ok("ACTION effect.reverse")
                app.idle()
                for _ in range(200):
                    if re.search(r"written=[1-9]\d* .*pending=0", app.ask("AUTOSAVE")):
                        break
                    time.sleep(0.2)
                else:
                    raise Failed("nothing was auto saved: " + app.ask("AUTOSAVE"))
                app.close()
                app = App(exe, work, display, scale, None)
                app.ok("UI state")
                app.ok(f"UI size {WIDTH} {HEIGHT}")
            else:
                app.ok(step)
                working = working or step.startswith("JOB ")
                if not working and not step.startswith("OPEN_PICK "):  # these stay busy on purpose
                    app.idle()
            app.settle()
        for want in row["expect"]:
            for attempt in range(50):
                if want.startswith("?"):
                    command, part = want[1:].split("=>", 1)
                    answer = app.ask(command)
                    good = part in answer
                else:
                    answer = app.ask(f"UI find {want}")
                    good = answer.startswith("OK")
                if good:
                    break
                time.sleep(0.1)
            else:
                raise Failed(f"expected {want!r}, got {answer[:160]!r}")
        app.settle(pause=0.35)
        size = f"{WIDTH * scale}x{HEIGHT * scale}+0+0"
        subprocess.run(["import", "-display", display, "-window", "root", "-crop", size, "+repage",
                        "-define", "png:exclude-chunks=date,time", shot], check=True, timeout=60)
        if app.proc.poll() is not None:
            raise Failed("the app died")
    finally:
        app.close()


def picture_key(path, scale):
    """(how many colours, a signature of all but the status bar)."""
    out = subprocess.run(["convert", path, "-gravity", "south", "-chop", f"0x{STATUS * scale}", "-format", "%k %#", "info:"],
                         check=True, capture_output=True, text=True, timeout=60).stdout.split()
    return int(out[0]), out[1]


def start_display():
    read, write = os.pipe()
    # Bigger than twice the window, so the real pointer (mid screen) never rests on it.
    proc = subprocess.Popen(["Xvfb", "-displayfd", str(write), "-screen", "0", "6000x5000x24", "-nolisten", "tcp"],
                            pass_fds=(write,), stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    os.close(write)
    with os.fdopen(read) as f:
        number = f.readline().strip()
    if not number:
        raise SystemExit("Xvfb did not start")
    return proc, ":" + number


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--exe")
    ap.add_argument("--build", action="store_true", help="build with --features whisper, as release.yml does, and capture that")
    ap.add_argument("--out")
    ap.add_argument("--only", default="", help="regex on surface ids")
    ap.add_argument("--scale", default="1,2")
    ap.add_argument("--theme", default="light,dark")
    ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--list", action="store_true", help="print the selected surface ids and stop")
    args = ap.parse_args()
    rows = [r for r in surfaces() if re.search(args.only, r["id"])]
    if args.list:
        print("\n".join(r["id"] for r in rows))
        return 0
    if not ((args.exe or args.build) and args.out and rows) or (args.exe and args.build):
        ap.error("--exe or --build, --out and at least one selected surface are needed")
    scales = [int(s) for s in args.scale.split(",")]
    themes = args.theme.split(",")
    if not set(scales) <= {1, 2} or not set(themes) <= {"light", "dark"}:
        ap.error("--scale takes 1 and 2, --theme light and dark")
    exe, out = os.path.abspath(build() if args.build else args.exe), os.path.abspath(args.out)
    os.makedirs(out, exist_ok=True)
    jobs = [(r, s, t) for r in rows for s in scales for t in themes]
    # One entry per capture from the start, so the manifest lists them all whatever goes wrong.
    entries = [{"id": r["id"], "name": r["name"], "scale": s, "theme": t, "commands": r["steps"],
                "file": f"{r['id']}.{s}x.{t}.png", "status": "missing", "why": "not captured"} for r, s, t in jobs]
    start = time.time()
    scratch, files, displays, free = None, {}, [], queue.Queue()

    def capture(job, entry):
        row, scale, theme = job
        path = os.path.join(out, entry["file"])
        display = free.get()
        try:
            for attempt in (1, 2):
                work = None
                try:
                    work = tempfile.mkdtemp(dir=scratch)
                    if os.path.exists(path):
                        os.remove(path)
                    open_surface(exe, work, display, scale, theme, row, files, path)
                    colours, entry["signature"] = picture_key(path, scale)
                    if colours < 8:
                        raise Failed("the picture is blank")
                    entry["status"] = "ok"
                    entry.pop("why", None)
                    break
                except Exception as e:  # any failure is this capture's "missing", never the run's end
                    entry["status"], entry["why"] = "missing", f"{type(e).__name__}: {e}"
                finally:
                    if work:
                        shutil.rmtree(work, ignore_errors=True)
        finally:
            free.put(display)
        print(f"{entry['status']:7} {entry['file']}" + (f"  {entry['why']}" if "why" in entry else ""), flush=True)

    try:
        scratch = tempfile.mkdtemp(prefix="design-shots.")
        files.update(wav=os.path.join(scratch, "test.wav"), second=os.path.join(scratch, "second.wav"))
        write_wav(files["wav"], 5)
        write_wav(files["second"], 2)
        for _ in range(max(1, args.jobs)):
            displays.append(start_display())
            free.put(displays[-1][1])
        with concurrent.futures.ThreadPoolExecutor(len(displays)) as pool:
            list(pool.map(capture, jobs, entries))
    finally:
        for proc, _ in displays:
            proc.kill()
            proc.wait()
        if scratch:
            shutil.rmtree(scratch, ignore_errors=True)
        missing = finish(rows, entries, out)
        manifest = {"only": args.only, "scales": scales, "themes": themes, "captures": len(entries), "missing": missing,
                    "surfaces": entries}
        with open(os.path.join(out, "manifest.json"), "w", encoding="utf-8") as f:
            json.dump(manifest, f, indent=1)
    print(f"{len(entries) - missing}/{len(entries)} captured, {missing} missing, {time.time() - start:.0f} s")
    return 1 if missing else 0


def finish(rows, entries, out):
    """Mark pictures that repeat another surface's as missing (and delete them); count the missing."""
    same = {r["id"]: r["same"] for r in rows}
    seen = {}
    for e in entries:
        signature = e.pop("signature", None)
        if e["status"] != "ok":
            e["file"] = None
            continue
        key = (e["scale"], e["theme"], signature)
        first = seen.setdefault(key, e["id"])
        if first != e["id"] and same[e["id"]] != first and same[first] != e["id"] and not (same[first] and same[first] == same[e["id"]]):
            e["status"], e["why"] = "missing", f"the same picture as {first}"
            print(f"missing {e['file']}  {e['why']}", flush=True)
            try:
                os.remove(os.path.join(out, e["file"]))
            except OSError as error:
                e["why"] += f" (its file could not be deleted: {error})"
            e["file"] = None
    return sum(e["status"] != "ok" for e in entries)


if __name__ == "__main__":
    sys.exit(main())
