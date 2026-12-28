import contextlib
import io
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from tools import vanilla_world_check

# Stands in for `java -jar server.jar`: starts, reads the console until `stop`, then ends as its first argument says.
SERVER = """
import sys, time
print("Done (1.0s)! For help, type help", flush=True)
for line in sys.stdin:
    print("console:", line.strip(), flush=True)
    if line.strip() in ("stop", "crash"):
        break
end = sys.argv[1]
if end == "hang":
    time.sleep(60)
print("ERROR while saving" if end == "error" else "All dimensions are saved", flush=True)
sys.exit(3 if end == "crash" else 0)
"""


class VanillaWorldCheckTests(unittest.TestCase):
    def check(self, end, *arguments):
        """The tool's exit status, what it printed, and the log it kept, for a server that ends in the way `end`."""
        popen = subprocess.Popen
        started = []

        def server(command, **options):
            started.append(popen([sys.executable, "-c", SERVER, end], **options))
            return started[-1]

        with tempfile.TemporaryDirectory() as folder, \
                contextlib.redirect_stdout(io.StringIO()) as out, contextlib.redirect_stderr(out), \
                mock.patch.object(vanilla_world_check.subprocess, "Popen", server), \
                mock.patch.object(sys, "argv", ["vanilla_world_check.py", "--jar", "server.jar", "--dir", folder,
                                                "--port", "1", "--wait-after", "0", *arguments]):
            status = vanilla_world_check.main()
            log = (Path(folder) / "check.log").read_text()
        for process in started:
            self.assertIsNotNone(process.poll(), "the server still runs")
            with contextlib.suppress(OSError):  # a command the crashed server never read
                process.stdin.close()
            process.stdout.close()
        return status, out.getvalue(), log

    def test_a_clean_stop_passes_with_the_whole_log(self):
        status, printed, log = self.check("clean", "--command", "say hi")
        self.assertEqual((status, printed), (0, "4 log lines, 0 suspicious\n"))
        self.assertEqual(log.splitlines()[1:], ["console: say hi", "console: stop", "All dimensions are saved"])

    def test_an_error_in_the_log_fails(self):
        status, printed, _ = self.check("error")
        self.assertEqual(status, 1)
        self.assertIn("ERROR while saving", printed)

    def test_a_crash_on_stop_fails(self):
        status, printed, log = self.check("crash")
        self.assertEqual(status, 1)
        self.assertIn("server exited with code 3", printed)
        self.assertIn("All dimensions are saved", log)

    def test_a_crash_before_stop_fails_without_a_traceback(self):
        status, printed, _ = self.check("crash", "--command", "crash", "--command", "sleep 1", "--command", "say hi")
        self.assertEqual(status, 1)
        self.assertIn("server exited with code 3", printed)

    def test_a_server_that_has_to_be_killed_fails(self):
        status, printed, _ = self.check("hang", "--timeout", "5")
        self.assertEqual(status, 1)
        self.assertIn("server did not stop within 5 s and was killed", printed)


if __name__ == "__main__":
    unittest.main()
