"""Command-line entrypoint for the ArtCraft-REA Python orchestrator."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from artcraft_rea.runner import RustBridgeError, build_core_binaries, get_repo_paths
from artcraft_rea.workflow import (
    add_evidence,
    bench_artifact,
    build_agent_packet,
    craft_crate,
    diff_artifacts,
    diff_ledgers,
    generate_crate,
    infer_schema,
    init_project,
    inspect_artifact,
    read_offset,
    run_smoke_check,
    scan_artifact,
    snapshot_ledger,
    validate_artifacts,
)


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="artcraft-rea",
        description="ArtCraft-REA clean-room reverse-engineering orchestrator (Python + Rust).",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    p_build = sub.add_parser("build", help="Compile rust-core workspace binaries")
    p_build.add_argument("--release", action="store_true")

    p_init = sub.add_parser("init", help="Initialize clean-room evidence ledger and scope")
    p_init.add_argument("--project", required=True)
    p_init.add_argument("--domain", required=True)
    p_init.add_argument("--out", type=Path, required=True)

    p_add = sub.add_parser("add-evidence", help="Append an evidence entry to an existing ledger")
    p_add.add_argument("--ledger", type=Path, required=True)
    p_add.add_argument("--id", required=True)
    p_add.add_argument("--title", required=True)
    p_add.add_argument("--source-type", required=True)
    p_add.add_argument("--source-ref", required=True)
    p_add.add_argument("--confidence", required=True)
    p_add.add_argument("--obs", action="append", required=True)
    p_add.add_argument("--falsification")
    p_add.add_argument("--unknown", action="append", default=[])
    p_add.add_argument("--sha256")
    p_add.add_argument("--offset", type=int)
    p_add.add_argument("--length", type=int)
    p_add.add_argument("--tag", action="append", default=[])

    p_diff_led = sub.add_parser("diff-ledgers", help="Diff two evidence ledgers")
    p_diff_led.add_argument("--left", type=Path, required=True)
    p_diff_led.add_argument("--right", type=Path, required=True)
    p_diff_led.add_argument("--out", type=Path)

    p_inspect = sub.add_parser("inspect", help="Inspect a file safely via Rust re-inspect")
    p_inspect.add_argument("--input", type=Path, required=True)
    p_inspect.add_argument("--out", type=Path)
    p_inspect.add_argument("--chunk-size", type=int, default=4096)
    p_inspect.add_argument("--min-string", type=int, default=4)
    p_inspect.add_argument("--hex-bytes", type=int, default=64)

    p_read = sub.add_parser("read-offset", help="Safely read a typed scalar or string at offset")
    p_read.add_argument("--input", type=Path, required=True)
    p_read.add_argument("--offset", type=int, required=True)
    p_read.add_argument("--type", required=True)
    p_read.add_argument("--max-str", type=int, default=256)
    p_read.add_argument("--out", type=Path)

    p_scan = sub.add_parser("scan", help="Scan bytes for hex patterns, ASCII strings, or TLV chunks")
    p_scan.add_argument("--input", type=Path, required=True)
    p_scan.add_argument("--pattern")
    p_scan.add_argument("--ascii")
    p_scan.add_argument("--chunks-from", type=int)
    p_scan.add_argument("--endian", default="little")
    p_scan.add_argument("--max-hits", type=int, default=64)
    p_scan.add_argument("--out", type=Path)

    p_infer = sub.add_parser("infer", help="Infer schema/TLV hypotheses across multiple samples")
    p_infer.add_argument("--inputs", nargs="*", type=Path)
    p_infer.add_argument("--dir", type=Path)
    p_infer.add_argument("--out", type=Path)

    p_diff = sub.add_parser("diff", help="Byte-level and scalar-delta diff between two artifacts")
    p_diff.add_argument("--left", type=Path, required=True)
    p_diff.add_argument("--right", type=Path, required=True)
    p_diff.add_argument("--max-regions", type=int, default=64)
    p_diff.add_argument("--out", type=Path)

    p_bench = sub.add_parser("bench", help="Benchmark sequential vs rayon parallel scanning")
    p_bench.add_argument("--input", type=Path, required=True)
    p_bench.add_argument("--iterations", type=int, default=10)

    p_val = sub.add_parser("validate", help="Validate evidence ledger and optional SpecManifest")
    p_val.add_argument("--ledger", type=Path, required=True)
    p_val.add_argument("--spec", type=Path)
    p_val.add_argument("--strict", action="store_true")

    p_snap = sub.add_parser("snapshot", help="Write deterministic SHA-256 snapshot of ledger")
    p_snap.add_argument("--ledger", type=Path, required=True)
    p_snap.add_argument("--out", type=Path, required=True)

    p_gen = sub.add_parser("generate", help="Generate clean-room Rust crate from SpecManifest + ledger")
    p_gen.add_argument("--spec", type=Path, required=True)
    p_gen.add_argument("--out", type=Path, required=True)
    p_gen.add_argument("--ledger", type=Path)
    p_gen.add_argument("--force", action="store_true")

    p_craft = sub.add_parser(
        "craft",
        help="Validate strict gates, generate Rust crate, and verify cargo check + cargo test",
    )
    p_craft.add_argument("--ledger", type=Path, required=True)
    p_craft.add_argument("--spec", type=Path, required=True)
    p_craft.add_argument("--out", type=Path, required=True)
    p_craft.add_argument("--force", action="store_true")

    p_pkt = sub.add_parser("packet", help="Format a clean-room Markdown or JSON handoff report")
    p_pkt.add_argument("--ledger", type=Path, required=True)
    p_pkt.add_argument("--spec", type=Path)
    p_pkt.add_argument("--inspection", nargs="*", type=Path, default=[])
    p_pkt.add_argument("--format", choices=["markdown", "json"], default="markdown")
    p_pkt.add_argument("--out", type=Path)

    p_smoke = sub.add_parser("smoke", help="Run end-to-end Rust + Python smoke check")
    p_smoke.add_argument("--workdir", type=Path, default=Path(".artcraft-smoke"))

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    try:
        if args.command == "build":
            paths = get_repo_paths()
            build_core_binaries(paths, release=args.release)
            print(json.dumps({"built": True, "release": args.release}, indent=2))
            return 0

        if args.command == "init":
            res = init_project(args.project, args.domain, args.out)
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "add-evidence":
            res = add_evidence(
                ledger_path=args.ledger,
                evidence_id=args.id,
                title=args.title,
                source_type=args.source_type,
                source_ref=args.source_ref,
                confidence=args.confidence,
                observations=args.obs,
                falsification=args.falsification,
                unknowns=args.unknown,
                sha256=args.sha256,
                offset=args.offset,
                length=args.length,
                tags=args.tag,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "diff-ledgers":
            res = diff_ledgers(left_ledger=args.left, right_ledger=args.right, out_path=args.out)
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "inspect":
            res = inspect_artifact(
                input_path=args.input,
                out_path=args.out,
                chunk_size=args.chunk_size,
                min_string=args.min_string,
                hex_bytes=args.hex_bytes,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "read-offset":
            res = read_offset(
                input_path=args.input,
                offset=args.offset,
                read_type=args.type,
                max_str=args.max_str,
                out_path=args.out,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "scan":
            res = scan_artifact(
                input_path=args.input,
                pattern=args.pattern,
                ascii_text=args.ascii,
                chunks_from=args.chunks_from,
                endian=args.endian,
                max_hits=args.max_hits,
                out_path=args.out,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "infer":
            res = infer_schema(inputs=args.inputs, dir_path=args.dir, out_path=args.out)
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "diff":
            res = diff_artifacts(
                left=args.left,
                right=args.right,
                max_regions=args.max_regions,
                out_path=args.out,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "bench":
            res = bench_artifact(input_path=args.input, iterations=args.iterations)
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "validate":
            res = validate_artifacts(args.ledger, spec_path=args.spec, strict=args.strict)
            print(json.dumps(res, indent=2))
            return 0 if res["ok"] else 2

        if args.command == "snapshot":
            res = snapshot_ledger(args.ledger, args.out)
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "generate":
            res = generate_crate(
                spec_path=args.spec,
                out_dir=args.out,
                ledger_path=args.ledger,
                force=args.force,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "craft":
            res = craft_crate(
                ledger_path=args.ledger,
                spec_path=args.spec,
                out_dir=args.out,
                force=args.force,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "packet":
            rendered = build_agent_packet(
                ledger_path=args.ledger,
                spec_path=args.spec,
                inspection_paths=args.inspection,
                out_path=args.out,
                output_format=args.format,
            )
            print(rendered)
            return 0

        if args.command == "smoke":
            res = run_smoke_check(args.workdir)
            print(json.dumps(res, indent=2))
            return 0

    except RustBridgeError as exc:
        print(f"error: {exc}", file=sys.stderr)
        return exc.returncode or 1
    except Exception as exc:
        print(f"error: {exc}", file=sys.stderr)
        return 1

    return 1
