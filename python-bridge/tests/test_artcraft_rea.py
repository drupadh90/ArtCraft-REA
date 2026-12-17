"""End-to-end tests for the ArtCraft-REA Python bridge and Rust workspace."""

from __future__ import annotations

import json
import os
import sys
import tempfile
import unittest
from pathlib import Path

BRIDGE_SRC = Path(__file__).resolve().parents[1] / "src"
if str(BRIDGE_SRC) not in sys.path:
    sys.path.insert(0, str(BRIDGE_SRC))

from artcraft_rea.cli import main as cli_main  # noqa: E402
from artcraft_rea.runner import find_repo_root  # noqa: E402
from artcraft_rea.workflow import run_smoke_check  # noqa: E402


class ArtCraftReaBridgeTests(unittest.TestCase):
    def test_finds_repo_root(self) -> None:
        root = find_repo_root()
        self.assertTrue((root / "SKILL.md").is_file())
        self.assertTrue((root / "rust-core" / "Cargo.toml").is_file())

    def test_end_to_end_smoke_workflow(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            workdir = Path(tmp) / "smoke"
            result = run_smoke_check(workdir)
            self.assertTrue(result["smoke_passed"])
            self.assertEqual(result["version_at_offset_4"], 1)
            self.assertEqual(result["scanned_chunks"], 2)
            self.assertTrue(result["inferred_prefix"].startswith("PFRM"))
            self.assertEqual(result["generated_crate"], "smoke-pulseframe")
            self.assertIn("Valid document:", result["generated_cli_inspect_output"])
            self.assertTrue((workdir / "snapshot.json").is_file())
            self.assertTrue((workdir / "agent_packet.md").is_file())
            self.assertTrue((workdir / "generated-crate" / "tests" / "integration_tests.rs").is_file())

    def test_cli_validate_and_packet_on_example(self) -> None:
        root = find_repo_root()
        example_dir = root / "examples" / "pulseframe"
        ledger = example_dir / "evidence.json"
        spec = example_dir / "spec.json"
        self.assertTrue(ledger.is_file())
        self.assertTrue(spec.is_file())

        with tempfile.TemporaryDirectory() as tmp:
            pkt_out = Path(tmp) / "packet.md"
            json_out = Path(tmp) / "packet.json"
            rc = cli_main(["validate", "--ledger", str(ledger), "--spec", str(spec), "--strict"])
            self.assertEqual(rc, 0)

            rc_pkt = cli_main(
                ["packet", "--ledger", str(ledger), "--spec", str(spec), "--out", str(pkt_out)]
            )
            self.assertEqual(rc_pkt, 0)
            content = pkt_out.read_text(encoding="utf-8")
            self.assertIn("EV-001", content)
            self.assertIn("ArtCraft-REA Clean-Room Builder Packet", content)

            rc_json = cli_main(
                [
                    "packet",
                    "--ledger",
                    str(ledger),
                    "--spec",
                    str(spec),
                    "--format",
                    "json",
                    "--out",
                    str(json_out),
                ]
            )
            self.assertEqual(rc_json, 0)
            parsed = json.loads(json_out.read_text(encoding="utf-8"))
            self.assertTrue(parsed["gate_passed"])

    def test_works_from_external_working_directory(self) -> None:
        original_cwd = Path.cwd()
        with tempfile.TemporaryDirectory() as tmp:
            ext_dir = Path(tmp)
            sample = ext_dir / "sample.bin"
            sample.write_bytes(b"PFRM\x01\x00\x00\x00hello-world")
            os.chdir(ext_dir)
            try:
                rc = cli_main(["inspect", "--input", "sample.bin", "--out", "out.json"])
                self.assertEqual(rc, 0)
                packet = json.loads((ext_dir / "out.json").read_text(encoding="utf-8"))
                self.assertEqual(packet["size_bytes"], len(b"PFRM\x01\x00\x00\x00hello-world"))

                rc_read = cli_main(
                    ["read-offset", "--input", "sample.bin", "--offset", "4", "--type", "u16le"]
                )
                self.assertEqual(rc_read, 0)
            finally:
                os.chdir(original_cwd)

    def test_single_target_custom_feature_and_localhost_preview(self) -> None:
        root = find_repo_root()
        ledger = root / "examples" / "pulseframe" / "evidence.json"
        spec = root / "examples" / "pulseframe" / "spec.json"
        sample_hex = (root / "examples" / "pulseframe" / "fixtures" / "minimal.pfrm").read_bytes().hex()

        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            out_spec = tmp_path / "custom_spec.json"
            out_crate = tmp_path / "pulseframe-custom"

            rc_blend = cli_main(
                [
                    "blend",
                    "--name",
                    "pulseframe-custom",
                    "--kind",
                    "web_app",
                    "--description",
                    "Single-target PulseFrame extended with custom tempo snap",
                    "--source",
                    f"{spec}:parse_pulseframe",
                    "--custom-feature",
                    "tempo_snap:Snap exported cue points to BPM grid",
                    "--preview-title",
                    "PulseFrame Custom Studio",
                    "--preview-port",
                    "8791",
                    "--preview-marker",
                    "Tempo Snap",
                    "--out",
                    str(out_spec),
                ]
            )
            self.assertEqual(rc_blend, 0)

            rc_craft = cli_main(
                [
                    "craft",
                    "--ledger",
                    str(ledger),
                    "--spec",
                    str(out_spec),
                    "--out",
                    str(out_crate),
                    "--force",
                ]
            )
            self.assertEqual(rc_craft, 0)

            rc_prev = cli_main(
                [
                    "preview-verify",
                    "--crate",
                    str(out_crate),
                    "--port",
                    "0",
                    "--marker",
                    "Tempo Snap",
                    "--inspect-hex",
                    sample_hex,
                    "--state-event",
                    "ReadHeader",
                ]
            )
            self.assertEqual(rc_prev, 0)

    def test_multi_target_blend_example_localhost_preview(self) -> None:
        root = find_repo_root()
        studio_crate = root / "examples" / "studio-blend-rs"
        self.assertTrue((studio_crate / "Cargo.toml").is_file())
        sample_hex = (root / "examples" / "pulseframe" / "fixtures" / "stereo_96k.pfrm").read_bytes().hex()

        rc_prev = cli_main(
            [
                "preview-verify",
                "--crate",
                str(studio_crate),
                "--port",
                "0",
                "--marker",
                "Loudness Guard",
                "--inspect-hex",
                sample_hex,
                "--state-event",
                "ReadHeader",
            ]
        )
        self.assertEqual(rc_prev, 0)


if __name__ == "__main__":
    unittest.main()
