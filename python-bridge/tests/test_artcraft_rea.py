"""End-to-end tests for the ArtCraft-REA Python bridge and Rust workspace."""

from __future__ import annotations

import json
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
            self.assertTrue(result["inferred_prefix"].startswith("PFRM"))
            self.assertEqual(result["generated_crate"], "smoke-pulseframe")
            self.assertIn("Valid document:", result["generated_cli_inspect_output"])
            self.assertTrue((workdir / "snapshot.json").is_file())
            self.assertTrue((workdir / "agent_packet.md").is_file())

    def test_cli_validate_and_packet_on_example(self) -> None:
        root = find_repo_root()
        example_dir = root / "examples" / "pulseframe"
        ledger = example_dir / "evidence.json"
        spec = example_dir / "spec.json"
        self.assertTrue(ledger.is_file())
        self.assertTrue(spec.is_file())

        with tempfile.TemporaryDirectory() as tmp:
            pkt_out = Path(tmp) / "packet.md"
            rc = cli_main(["validate", "--ledger", str(ledger), "--spec", str(spec), "--strict"])
            self.assertEqual(rc, 0)

            rc_pkt = cli_main(
                ["packet", "--ledger", str(ledger), "--spec", str(spec), "--out", str(pkt_out)]
            )
            self.assertEqual(rc_pkt, 0)
            content = pkt_out.read_text(encoding="utf-8")
            self.assertIn("EV-001", content)
            self.assertIn("ArtCraft-REA Clean-Room Builder Packet", content)


if __name__ == "__main__":
    unittest.main()
