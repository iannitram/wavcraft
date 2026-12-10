"""Tests for the `l1.py --measure` scan timeout (issue wavcraft#1734, L1.17).

python3 -I -m unittest tools/alpha/test_l1_measure_timeout.py -v
"""

import os
import struct
import subprocess
import sys
import tempfile
import unittest
import wave

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
L1 = os.path.join(ROOT, "tools", "alpha", "l1.py")
PORT = 47196

FAKE_APP = """#!{python}
import os
import socket
import sys
import wave

PORT = 47196


def main():
    log_path = os.environ.get("FAKE_APP_LOG")

    def log(text):
        if log_path:
            with open(log_path, "a", encoding="utf-8") as handle:
                handle.write(text + "\\n")

    log("PID " + str(os.getpid()))
    with open(os.environ["WAVCRAFT_CONTROL_TOKEN_FILE"], "w", encoding="utf-8") as handle:
        handle.write("l1-measure-token")
    frames = 0
    if len(sys.argv) > 1 and os.path.exists(sys.argv[1]):
        try:
            with wave.open(sys.argv[1], "rb") as wav:
                frames = wav.getnframes()
        except wave.Error:
            frames = 0
    server = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
    server.setsockopt(socket.SOL_SOCKET, socket.SO_REUSEADDR, 1)
    server.bind(("127.0.0.1", PORT))
    server.listen(1)
    conn, _ = server.accept()
    with conn:
        stream = conn.makefile("rw", encoding="utf-8")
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
                answer = "OK"
            elif head == "TRANSCRIPT" and len(parts) > 1 and parts[1] == "state":
                answer = "OK running=1 words=0"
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


def read_pid(path):
    if not os.path.exists(path):
        return None
    with open(path, encoding="utf-8") as handle:
        for line in handle:
            if line.startswith("PID "):
                try:
                    return int(line.split()[1])
                except (IndexError, ValueError):
                    return None
    return None


@unittest.skipIf(sys.platform == "win32", "POSIX only")
class MeasureTimeout(unittest.TestCase):
    def test_measure_scan_timeout_exits_non_zero(self):
        with tempfile.TemporaryDirectory() as tmp:
            fake = write_fake(tmp)
            wav = os.path.join(tmp, "w.wav")
            write_wav(wav)
            log_path = os.path.join(tmp, "log")
            env = dict(os.environ)
            env["FAKE_APP_LOG"] = log_path
            try:
                result = subprocess.run(
                    [
                        sys.executable,
                        L1,
                        "--exe",
                        fake,
                        "--measure",
                        "--wav",
                        wav,
                        "--timeout",
                        "3",
                    ],
                    cwd=ROOT,
                    env=env,
                    capture_output=True,
                    text=True,
                    timeout=30,
                )
                self.assertNotEqual(result.returncode, 0, result.stdout)
                self.assertNotIn("seconds=", result.stdout)
            finally:
                pid = read_pid(log_path)
                if pid is not None:
                    try:
                        os.kill(pid, 9)
                    except ProcessLookupError:
                        pass


if __name__ == "__main__":
    unittest.main()
