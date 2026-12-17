"""Command-line entrypoint for the ArtCraft-REA Python orchestrator."""

from __future__ import annotations

import argparse
import json
import sys
from pathlib import Path

from artcraft_rea.runner import RustBridgeError, build_core_binaries, get_repo_paths
from artcraft_rea.workflow import (
    add_evidence,
    add_interop_justification,
    audit_rust_crate,
    bench_artifact,
    blend_specs_cli,
    build_agent_packet,
    craft_crate,
    diff_artifacts,
    diff_ledgers,
    generate_crate,
    get_spec_schema,
    infer_schema,
    init_project,
    inspect_artifact,
    log_phase,
    merge_ledgers,
    oracle_verify_crate,
    preview_verify_crate,
    read_offset,
    run_smoke_check,
    scan_artifact,
    set_provenance,
    similarity_audit_crate,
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
    p_add.add_argument("--source-target")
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

    p_merge = sub.add_parser("merge-ledgers", help="Merge multiple target evidence ledgers")
    p_merge.add_argument("--ledgers", nargs="+", type=Path, required=True)
    p_merge.add_argument("--project", required=True)
    p_merge.add_argument("--domain", required=True)
    p_merge.add_argument("--out", type=Path, required=True)

    p_audit = sub.add_parser("audit-crate", help="Audit a Rust crate for stubs and descriptor-only wrappers")
    p_audit.add_argument("--dir", type=Path, required=True)
    p_audit.add_argument("--out", type=Path)

    p_sim = sub.add_parser("similarity-audit", help="Scan generated crate for target brands, strings, and copied asset hashes")
    p_sim.add_argument("--dir", type=Path, required=True)
    p_sim.add_argument("--brand", action="append", default=[])
    p_sim.add_argument("--target-string", action="append", default=[])
    p_sim.add_argument("--target-strings-file", type=Path)
    p_sim.add_argument("--forbidden-hash", action="append", default=[])
    p_sim.add_argument("--allow-interop", action="append", default=[])
    p_sim.add_argument("--out", type=Path)

    p_prov = sub.add_parser("set-provenance", help="Record observer/builder separation metadata in ledger")
    p_prov.add_argument("--ledger", type=Path, required=True)
    p_prov.add_argument("--observer", required=True)
    p_prov.add_argument("--builder")
    p_prov.add_argument("--mode", choices=["separate_agents", "logged_phases"], default="logged_phases")
    p_prov.add_argument("--spec-sha256")
    p_prov.add_argument("--builder-only-spec", choices=["true", "false"])
    p_prov.add_argument("--handoff-notes")
    p_prov.add_argument("--transform-notes")

    p_phase = sub.add_parser("log-phase", help="Append an observer/builder/transformation phase event to ledger")
    p_phase.add_argument("--ledger", type=Path, required=True)
    p_phase.add_argument("--phase", required=True)
    p_phase.add_argument("--role", required=True)
    p_phase.add_argument("--actor", required=True)
    p_phase.add_argument("--input-ref", action="append", default=[])
    p_phase.add_argument("--output-ref", action="append", default=[])
    p_phase.add_argument("--timestamp")
    p_phase.add_argument("--notes", required=True)

    p_interop = sub.add_parser("add-interop", help="Justify a functional interoperability constant in ledger provenance")
    p_interop.add_argument("--ledger", type=Path, required=True)
    p_interop.add_argument("--artifact", required=True)
    p_interop.add_argument("--reason", required=True)
    p_interop.add_argument("--evidence")

    p_inspect = sub.add_parser("inspect", help="Inspect a file safely via Rust re-inspect")
    p_inspect.add_argument("--input", type=Path, required=True)
    p_inspect.add_argument("--out", type=Path)
    p_inspect.add_argument("--chunk-size", type=int, default=4096)
    p_inspect.add_argument("--min-string", type=int, default=3)
    p_inspect.add_argument("--hex-bytes", type=int, default=64)

    p_read = sub.add_parser("read-offset", help="Safely read a typed scalar or string at offset")
    p_read.add_argument("--input", type=Path, required=True)
    p_read.add_argument("--offset", type=int, required=True)
    p_read.add_argument("--type", required=True)
    p_read.add_argument("--max-str", type=int, default=256)
    p_read.add_argument("--out", type=Path)

    p_scan = sub.add_parser("scan", help="Scan bytes for hex patterns, ASCII strings, or TLV chunks")
    p_scan.add_argument("--input", type=Path, required=True)
    p_scan.add_argument("--pattern", help="Hex byte pattern (e.g. '50 46 ?? 4D') or 'ascii:<text>'")
    p_scan.add_argument("--ascii", help="Literal ASCII text substring to scan for")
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
        help="Validate strict gates, generate Rust crate, run stub & similarity audits, cargo check/test, oracle, and localhost preview",
    )
    p_craft.add_argument("--ledger", type=Path)
    p_craft.add_argument("--spec", type=Path, required=True)
    p_craft.add_argument("--out", type=Path, required=True)
    p_craft.add_argument("--force", action="store_true")
    p_craft.add_argument("--verify-preview", action="store_true")
    p_craft.add_argument("--preview-port", type=int)
    p_craft.add_argument("--oracle", type=Path)
    p_craft.add_argument("--brand", action="append", default=[])
    p_craft.add_argument("--target-string", action="append", default=[])
    p_craft.add_argument("--html-out", type=Path)

    p_schema = sub.add_parser("schema", help="Print or write the SpecManifest Draft 2020-12 JSON Schema")
    p_schema.add_argument("--out", type=Path)

    p_oracle = sub.add_parser("oracle-verify", help="Run built Rust CLI against real sample fixtures and oracle assertions")
    p_oracle.add_argument("--crate", type=Path, required=True)
    p_oracle.add_argument("--sample", action="append", type=Path, default=[])
    p_oracle.add_argument("--oracle", type=Path)

    p_blend = sub.add_parser(
        "blend",
        help="Blend 1+ SpecManifest targets and/or inject custom features into a unified spec",
    )
    p_blend.add_argument("--name", required=True)
    p_blend.add_argument(
        "--kind",
        choices=["library", "cli", "library_and_cli", "web_app"],
        default="web_app",
    )
    p_blend.add_argument("--description", required=True)
    p_blend.add_argument("--source", action="append", required=True)
    p_blend.add_argument("--ledger", action="append", type=Path, default=[])
    p_blend.add_argument("--merged-ledger", type=Path)
    p_blend.add_argument("--custom-features", type=Path)
    p_blend.add_argument("--custom-feature", action="append", default=[])
    p_blend.add_argument("--preview-title")
    p_blend.add_argument("--preview-port", type=int)
    p_blend.add_argument("--preview-marker", action="append", default=[])
    p_blend.add_argument("--out", type=Path, required=True)

    p_prev = sub.add_parser(
        "preview-verify",
        help="Self-verify stub audit, cargo test, live localhost HTTP preview, and optional standalone HTML",
    )
    p_prev.add_argument("--crate", type=Path, required=True)
    p_prev.add_argument("--port", type=int, default=8787)
    p_prev.add_argument("--marker", action="append", default=[])
    p_prev.add_argument("--inspect-hex")
    p_prev.add_argument("--state-event", action="append", default=[])
    p_prev.add_argument("--html-out", type=Path)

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
                source_target=args.source_target,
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

        if args.command == "merge-ledgers":
            res = merge_ledgers(
                ledgers=args.ledgers,
                project=args.project,
                domain=args.domain,
                out_path=args.out,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "audit-crate":
            res = audit_rust_crate(crate_dir=args.dir, out_path=args.out)
            print(json.dumps(res, indent=2))
            return 0 if res["clean"] else 2

        if args.command == "similarity-audit":
            res = similarity_audit_crate(
                crate_dir=args.dir,
                brands=args.brand,
                target_strings=args.target_string,
                target_strings_file=args.target_strings_file,
                forbidden_hashes=args.forbidden_hash,
                allowed_interop=args.allow_interop,
                out_path=args.out,
            )
            print(json.dumps(res, indent=2))
            return 0 if res["clean"] else 2

        if args.command == "set-provenance":
            only_spec = None if args.builder_only_spec is None else (args.builder_only_spec == "true")
            res = set_provenance(
                ledger_path=args.ledger,
                observer_id=args.observer,
                builder_id=args.builder,
                separation_mode=args.mode,
                spec_md_sha256=args.spec_sha256,
                builder_only_spec=only_spec,
                handoff_notes=args.handoff_notes,
                transformation_notes=args.transform_notes,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "log-phase":
            res = log_phase(
                ledger_path=args.ledger,
                phase=args.phase,
                role=args.role,
                actor_id=args.actor,
                input_refs=args.input_ref,
                output_refs=args.output_ref,
                timestamp=args.timestamp,
                notes=args.notes,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "add-interop":
            res = add_interop_justification(
                ledger_path=args.ledger,
                artifact=args.artifact,
                reason=args.reason,
                evidence_id=args.evidence,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "schema":
            res = get_spec_schema(out_path=args.out)
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "oracle-verify":
            res = oracle_verify_crate(
                crate_dir=args.crate,
                sample_fixtures=args.sample,
                oracle_path=args.oracle,
            )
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
                verify_preview=args.verify_preview,
                preview_port=args.preview_port,
                oracle_path=args.oracle,
                extra_brands=args.brand,
                extra_target_strings=args.target_string,
                html_out=args.html_out,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "blend":
            res = blend_specs_cli(
                name=args.name,
                kind=args.kind,
                description=args.description,
                sources=args.source,
                out_spec=args.out,
                ledgers=args.ledger,
                merged_ledger_out=args.merged_ledger,
                custom_features_file=args.custom_features,
                inline_custom_features=args.custom_feature,
                preview_title=args.preview_title,
                preview_port=args.preview_port,
                preview_markers=args.preview_marker,
            )
            print(json.dumps(res, indent=2))
            return 0

        if args.command == "preview-verify":
            res = preview_verify_crate(
                crate_dir=args.crate,
                port=args.port,
                expected_markers=args.marker,
                inspect_hex=args.inspect_hex,
                state_events=args.state_event,
                html_out=args.html_out,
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
