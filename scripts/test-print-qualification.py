"""Verify the physical printer fixture inventory without any installed runtime."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest


class FixtureVerification(unittest.TestCase):
    def test_verifies_copied_fixtures_and_reports_missing_or_changed_files(self):
        script = Path(__file__).with_name("make-print-qualification.py")
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            names = [
                "Reader 50 pages.pdf", "Rotated cropped page.pdf",
                "ruler-mark.png", "ruler-placement.json",
                *(f"Ruler unit {unit} {kind}.pdf"
                  for unit in ("0.5", "1", "2") for kind in ("source", "marked")),
            ]
            hashes = {}
            for name in names:
                content = name.encode()
                (folder / name).write_bytes(content)
                hashes[name] = hashlib.sha256(content).hexdigest()
            manifest = folder / "manifest.json"
            manifest.write_text(json.dumps({"sha256": hashes}), encoding="utf-8")
            command = [sys.executable, str(script), str(folder), "--verify"]
            verified = subprocess.run(command, capture_output=True, text=True, timeout=5)
            self.assertEqual(verified.returncode, 0, verified.stderr)
            self.assertIn("Verified 10 print fixture files", verified.stdout)

            changed = folder / names[0]
            changed.write_bytes(b"other document")
            rejected = subprocess.run(command, capture_output=True, text=True, timeout=5)
            self.assertNotEqual(rejected.returncode, 0)
            self.assertIn(f"Fixture checksum mismatch: {changed.name}", rejected.stderr)

            changed.unlink()
            rejected = subprocess.run(command, capture_output=True, text=True, timeout=5)
            self.assertNotEqual(rejected.returncode, 0)
            self.assertIn(changed.name, rejected.stderr)

            del hashes[changed.name]
            manifest.write_text(json.dumps({"sha256": hashes}), encoding="utf-8")
            rejected = subprocess.run(command, capture_output=True, text=True, timeout=5)
            self.assertNotEqual(rejected.returncode, 0)
            self.assertIn("Manifest must record a hash for every print fixture", rejected.stderr)


if __name__ == "__main__":
    unittest.main()
