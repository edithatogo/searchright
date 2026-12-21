"""Lockfile regression for RustSec serde_json security advisories."""
from pathlib import Path
import re
import tomllib
import unittest

ROOT = Path(__file__).resolve().parents[1]

class SerdeJsonSecurityLockTests(unittest.TestCase):
    def test_all_locked_serde_json_versions_are_patched(self):
        packages = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))["package"]
        selected = [p for p in packages if p["name"] == "serde_json"]
        self.assertTrue(selected)
        for package in selected:
            with self.subTest(version=package["version"]):
                self.assertRegex(package["version"], r"^\d+\.\d+\.\d+$")
                version = tuple(map(int, package["version"].split(".")))
                self.assertGreaterEqual(version, (1, 0, 157))
                self.assertEqual(package["source"], "registry+https://github.com/rust-lang/crates.io-index")
                self.assertRegex(package["checksum"], r"^[0-9a-f]{64}$")

if __name__ == "__main__":
    unittest.main()
