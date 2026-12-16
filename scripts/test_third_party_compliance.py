import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import third_party_compliance as compliance


class ShippedLicenseTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.enterContext(patch.object(compliance, "REPO_ROOT", self.root))
        self.enterContext(
            patch.object(compliance, "CLI_LICENSES", self.root / "licenses")
        )

    def test_exceptions_require_exact_versions_and_original_notice_bytes(self):
        manifest = self.root / "Cargo.toml"
        package = dict(
            id="watch",
            name="watch",
            version="1.2.3",
            license="ISC",
            manifest_path=str(manifest),
        )
        metadata = {"workspace_members": [], "packages": [package]}
        policy = self.root / "deny.toml"
        notice = b"Copyright \r\nOriginal notice\r\n"
        (self.root / "LICENSE").write_bytes(notice)
        for spec in ["watch", "watch@1.2.3", "watch@=1.2.2", "watch@=1.2.3"]:
            policy.write_text(
                f'[licenses]\nexceptions = [{{ crate = "{spec}", allow = ["ISC"] }}]'
            )
            if spec == "watch@=1.2.3":
                self.assertEqual(
                    compliance.exception_notices(metadata),
                    {
                        self.root / "licenses/watch-1.2.3/LICENSE": notice,
                    },
                )
            else:
                with self.assertRaisesRegex(ValueError, "license exception"):
                    compliance.exception_notices(metadata)

    def test_packaged_dependencies_cannot_drift_from_reviewed_lock(self):
        locked = '[[package]]\nname="watch"\nversion="1.2.3"\nsource="registry"\nchecksum="abc"\n'
        (self.root / "Cargo.lock").write_text(locked)
        packaged = self.root / "package.lock"
        packaged.write_text(locked)
        compliance.verify_package_lock(packaged)
        for old in ["1.2.3", "registry", "abc"]:
            packaged.write_text(locked.replace(old, "changed"))
            with self.assertRaisesRegex(ValueError, "unreviewed dependency"):
                compliance.verify_package_lock(packaged)
