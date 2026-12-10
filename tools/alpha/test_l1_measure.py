"""Tests for the `l1.py --measure --wav` mode (issue wavcraft#1734, L1.17).

python3 -I -m unittest tools/alpha/test_l1_measure.py -v
"""

import os
import re
import struct
import subprocess
import sys
import tempfile
import time
import unittest
import wave

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
L1 = os.path.join(ROOT, "tools", "alpha", "l1.py")
PORT = 47196

FAKE_APP = """#!{python}
import os
import socket
import sys
import time
import wave

PORT = 47196


def main():
    log_path = os.environ.get("FAKE_APP_LOG")

    def log(text):
        if log_path:
            with open(log_path, "a", encoding="utf-8") as handle:
                handle.write(text + "\\n")

    log("PID " + str(os.getpid()))
    log("ARGV " + " ".join(sys.argv))
    with open(os.environ["WAVCRAFT_CONTROL_TOKEN_FILE"], "w", encoding="utf-8") as handle:
        handle.write("l1-measure-token")
    frames = 0
    if len(sys.argv) > 1 and os.path.exists(sys.argv[1]):
        try:
            with wave.open(sys.argv[1], "rb") as wav:
                frames = wav.getnframes()
        except wave.Error:
            frames = 0
    words = int(os.environ.get("FAKE_APP_WORDS", "3"))
    server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind(("127.0.0.1", PORT))
    server.listen(1)
    conn, _ = server.accept()
    with conn:
        stream = conn.makefile("rw", encoding="utf-8")
        run_at = None
        while True:
            line = stream.readline()
            if not line:
                break
            line = line.strip()
            log(line)
            parts = line.split()
            head = parts[0] if parts else ""
            if head == "TOKEN":
                answer = "OK"
            elif head == "STATE":
                answer = "OK frames=" + str(frames) + " busy=0 steps=0"
            elif head == "ACTION" and len(parts) > 1 and parts[1] == "transcript.run":
                run_at = time.monotonic()
                answer = "OK"
            elif head == "TRANSCRIPT" and len(parts) > 1 and parts[1] == "state":
                if run_at is not None and time.monotonic() - run_at < 1.2:
                    answer = "OK running=1 words=0"
                else:
                    answer = "OK running=0 words=" + str(words) + " first=48000-72000"
            elif head == "QUIT":
                stream.write("OK\\n")
                stream.flush()
                break
            else:
                answer = "ERR unknown command"
            stream.write(answer + "\\n")
            stream.flush()
    server.close()


main()
"""


def write_fake(directory, name="fake-app"):
    path = os.path.join(directory, name)
    with open(path, "w", encoding="utf-8") as handle:
        handle.write(FAKE_APP.format(python=sys.executable))
    os.chmod(path, 0o755)
    return path


def write_wav(path):
    rate = 48_000
    frames = bytearray()
    for i in range(rate * 2):
        value = int(1000 * ((i % 48) / 48.0))
        frames.extend(struct.pack("<hh", value, value))
    with wave.open(path, "wb") as out:
        out.setnchannels(2)
        out.setsampwidth(2)
        out.setframerate(rate)
        out.writeframes(bytes(frames))


def run_l1(args, log_path, extra_env=None):
    env = dict(os.environ)
    env["FAKE_APP_LOG"] = log_path
    if extra_env:
        env.update(extra_env)
    return subprocess.run(
        [sys.executable, L1] + args,
        cwd=ROOT,
        env=env,
        capture_output=True,
        text=True,
        timeout=60,
    )


def read_log(path):
    if not os.path.exists(path):
        return ""
    with open(path, encoding="utf-8") as handle:
        return handle.read()


@unittest.skipIf(sys.platform == "win32", "POSIX only: the fake app is a shebang script and os.kill(pid, 0) is a kill on Windows")
class Measure(unittest.TestCase):
    def test_measure_prints_one_line(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            wav = os.path.join(tmp, "w.wav")
            write_wav(wav)
            result = run_l1(
                ["--exe", fake, "--measure", "--wav", wav], os.path.join(tmp, "log")
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            lines = [line for line in result.stdout.splitlines() if line.strip()]
            self.assertEqual(len(lines), 1, result.stdout)
            self.assertRegex(
                lines[0].strip(), r"^seconds=\d+(\.\d+)? words=3 peak_mb=\d+(\.\d+)?$"
            )
            for line in result.stdout.splitlines():
                self.assertFalse(line.startswith("PASS"), line)

    def test_measure_seconds_cover_the_scan(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            wav = os.path.join(tmp, "w.wav")
            write_wav(wav)
            result = run_l1(
                ["--exe", fake, "--measure", "--wav", wav], os.path.join(tmp, "log")
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            match = re.search(r"seconds=(\d+(?:\.\d+)?)", result.stdout)
            self.assertIsNotNone(match, result.stdout)
            seconds = float(match.group(1))
            self.assertGreaterEqual(seconds, 1.0, result.stdout)
            self.assertLess(seconds, 30, result.stdout)

    def test_measure_reads_the_word_count_from_the_app(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            wav = os.path.join(tmp, "w.wav")
            write_wav(wav)
            result = run_l1(
                ["--exe", fake, "--measure", "--wav", wav],
                os.path.join(tmp, "log"),
                {"FAKE_APP_WORDS": "7"},
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            self.assertIn("words=7", result.stdout)
            self.assertRegex(
                result.stdout.strip(),
                r"^seconds=\d+(\.\d+)? words=7 peak_mb=\d+(\.\d+)?$",
            )

    def test_measure_peak_mb_is_positive(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            wav = os.path.join(tmp, "w.wav")
            write_wav(wav)
            result = run_l1(
                ["--exe", fake, "--measure", "--wav", wav], os.path.join(tmp, "log")
            )
            self.assertEqual(result.returncode, 0, result.stderr)
            match = re.search(r"peak_mb=(\d+(?:\.\d+)?)", result.stdout)
            self.assertIsNotNone(match, result.stdout)
            self.assertGreater(float(match.group(1)), 0, result.stdout)

    def test_measure_runs_the_transcript_and_opens_the_file(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            wav = os.path.join(tmp, "w.wav")
            write_wav(wav)
            log_path = os.path.join(tmp, "log")
            result = run_l1(["--exe", fake, "--measure", "--wav", wav], log_path)
            self.assertEqual(result.returncode, 0, result.stderr)
            log = read_log(log_path)
            self.assertIn("ACTION transcript.run", log)
            self.assertIn(wav, log)

    def test_measure_without_wav_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            result = run_l1(["--exe", fake, "--measure"], os.path.join(tmp, "log"))
            self.assertNotEqual(result.returncode, 0, result.stdout)
            self.assertNotIn("unrecognized arguments", result.stderr, result.stderr)
            self.assertNotIn("seconds=", result.stdout)

    def test_measure_does_not_leave_the_app_running(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            wav = os.path.join(tmp, "w.wav")
            write_wav(wav)
            log_path = os.path.join(tmp, "log")
            result = run_l1(["--exe", fake, "--measure", "--wav", wav], log_path)
            self.assertEqual(result.returncode, 0, result.stderr)
            match = re.search(r"PID (\d+)", read_log(log_path))
            self.assertIsNotNone(match, "the fake app never reported its pid")
            pid = int(match.group(1))
            deadline = time.monotonic() + 5
            while time.monotonic() < deadline:
                try:
                    os.kill(pid, 0)
                except ProcessLookupError:
                    return
                time.sleep(0.1)
            self.fail("the fake app is still running after l1.py returned")


if __name__ == "__main__":
    unittest.main()
