"""Skill workflow orchestration, differential/craft-to-completion loop, and agent report builders."""

from __future__ import annotations

import json
import re
import struct
import subprocess
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path
from typing import Any

from artcraft_rea.runner import (
    RepoPaths,
    build_core_binaries,
    build_rust_env,
    find_cargo_executable,
    get_repo_paths,
    run_command,
    run_rust_tool,
    run_rust_tool_json,
)


def init_project(
    project: str,
    domain: str,
    out_dir: Path,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Initializes a clean-room working directory with `evidence.json` and `scope.md`."""
    out_dir.mkdir(parents=True, exist_ok=True)
    ledger_path = out_dir / "evidence.json"
    _, ledger = run_rust_tool_json(
        "re-evidence",
        ["init", "--project", project, "--domain", domain, "--out", str(ledger_path)],
        paths=paths,
    )

    scope_path = out_dir / "scope.md"
    if not scope_path.exists():
        scope_path.write_text(
            f"# Clean-Room Scope & Target Contract: {project}\n\n"
            f"- **Target Domain**: `{domain}`\n"
            f"- **Clean-Room Rule**: Use only public specs, observable exports, and controlled black-box diffs.\n"
            f"- **Prohibited**: Proprietary source copying, DRM/licensing/anti-cheat bypass, telemetry.\n\n"
            f"## Expected Rust Deliverable\n- `library` / `cli` / `library_and_cli` crate verified by `cargo test`.\n\n"
            f"## Public References\n- _Add RFC/manual/CLI help citations here._\n\n"
            f"## Out of Scope / Unknowns Quarantine\n- _List excluded proprietary subsystems or unverified bytes here._\n",
            encoding="utf-8",
        )

    return {
        "ledger_path": str(ledger_path),
        "scope_path": str(scope_path),
        "ledger": ledger,
    }


def add_evidence(
    ledger_path: Path,
    evidence_id: str,
    title: str,
    source_type: str,
    source_ref: str,
    confidence: str,
    observations: list[str],
    falsification: str | None = None,
    unknowns: list[str] | None = None,
    sha256: str | None = None,
    offset: int | None = None,
    length: int | None = None,
    tags: list[str] | None = None,
    source_target: str | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Appends a validated evidence entry with falsification check and quarantined unknowns."""
    args = [
        "add",
        "--ledger",
        str(ledger_path),
        "--id",
        evidence_id,
        "--title",
        title,
        "--source-type",
        source_type,
        "--source-ref",
        source_ref,
        "--confidence",
        confidence,
    ]
    if source_target:
        args.extend(["--source-target", source_target])
    for obs in observations:
        args.extend(["--obs", obs])
    if falsification:
        args.extend(["--falsification", falsification])
    for unk in unknowns or []:
        args.extend(["--unknown", unk])
    if sha256:
        args.extend(["--sha256", sha256])
    if offset is not None and length is not None:
        args.extend(["--offset", str(offset), "--length", str(length)])
    for tag in tags or []:
        args.extend(["--tag", tag])

    _, report = run_rust_tool_json("re-evidence", args, paths=paths)
    return report


def diff_ledgers(
    left_ledger: Path,
    right_ledger: Path,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Compares two evidence ledgers via `re-evidence diff`."""
    args = ["diff", "--left", str(left_ledger), "--right", str(right_ledger)]
    if out_path is not None:
        args.extend(["--out", str(out_path)])
    _, report = run_rust_tool_json("re-evidence", args, paths=paths)
    return report


def merge_ledgers(
    ledgers: list[Path],
    project: str,
    domain: str,
    out_path: Path,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Merges multiple target evidence ledgers via `re-evidence merge`."""
    args = ["merge", "--ledgers", *(str(p) for p in ledgers), "--project", project, "--domain", domain, "--out", str(out_path)]
    _, report = run_rust_tool_json("re-evidence", args, paths=paths)
    return report


def audit_rust_crate(
    crate_dir: Path,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Audits a Rust crate for `todo!()`, `unimplemented!()`, or stub panics via `re-inspect audit-crate`."""
    args = ["audit-crate", "--dir", str(crate_dir)]
    if out_path is not None:
        args.extend(["--out", str(out_path)])
    _, report = run_rust_tool_json("re-inspect", args, paths=paths, allow_exit_codes=(0, 2))
    return report


def inspect_artifact(
    input_path: Path,
    out_path: Path | None = None,
    chunk_size: int = 4096,
    min_string: int = 3,
    hex_bytes: int = 64,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Delegates safe byte/header inspection to Rust `re-inspect`."""
    args = [
        "inspect",
        "--input",
        str(input_path),
        "--chunk-size",
        str(chunk_size),
        "--min-string",
        str(min_string),
        "--hex-bytes",
        str(hex_bytes),
    ]
    if out_path is not None:
        args.extend(["--out", str(out_path)])
    _, packet = run_rust_tool_json("re-inspect", args, paths=paths)
    return packet


def read_offset(
    input_path: Path,
    offset: int,
    read_type: str,
    max_str: int = 256,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Safely reads a typed scalar or string at `offset` via Rust `re-inspect read`."""
    args = [
        "read",
        "--input",
        str(input_path),
        "--offset",
        str(offset),
        "--type",
        read_type,
        "--max-str",
        str(max_str),
    ]
    if out_path is not None:
        args.extend(["--out", str(out_path)])
    _, res = run_rust_tool_json("re-inspect", args, paths=paths)
    return res


def scan_artifact(
    input_path: Path,
    pattern: str | None = None,
    ascii_text: str | None = None,
    chunks_from: int | None = None,
    endian: str = "little",
    max_hits: int = 64,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Scans bytes for hex/wildcard patterns, ASCII needles, or TLV chunks via Rust `re-inspect scan`."""
    args = ["scan", "--input", str(input_path), "--max-hits", str(max_hits)]
    if pattern is not None:
        args.extend(["--pattern", pattern])
    elif ascii_text is not None:
        args.extend(["--ascii", ascii_text])
    elif chunks_from is not None:
        args.extend(["--chunks-from", str(chunks_from), "--endian", endian])
    else:
        raise ValueError("Provide one of pattern, ascii_text, or chunks_from")
    if out_path is not None:
        args.extend(["--out", str(out_path)])
    _, res = run_rust_tool_json("re-inspect", args, paths=paths)
    return res


def infer_schema(
    inputs: list[Path] | None = None,
    dir_path: Path | None = None,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Runs parallel multi-sample schema inference via Rust `re-inspect infer`."""
    args = ["infer"]
    if inputs:
        args.append("--inputs")
        args.extend(str(p) for p in inputs)
    if dir_path is not None:
        args.extend(["--dir", str(dir_path)])
    if out_path is not None:
        args.extend(["--out", str(out_path)])
    _, report = run_rust_tool_json("re-inspect", args, paths=paths)
    return report


def diff_artifacts(
    left: Path,
    right: Path,
    max_regions: int = 64,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Runs byte-level and scalar-delta diffing via Rust `re-inspect diff`."""
    args = [
        "diff",
        "--left",
        str(left),
        "--right",
        str(right),
        "--max-regions",
        str(max_regions),
    ]
    if out_path is not None:
        args.extend(["--out", str(out_path)])
    _, report = run_rust_tool_json("re-inspect", args, paths=paths)
    return report


def bench_artifact(
    input_path: Path,
    iterations: int = 10,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Runs sequential vs `rayon` parallel throughput micro-benchmark via `re-inspect bench`."""
    _, report = run_rust_tool_json(
        "re-inspect",
        ["bench", "--input", str(input_path), "--iterations", str(iterations)],
        paths=paths,
    )
    return report


def validate_artifacts(
    ledger_path: Path,
    spec_path: Path | None = None,
    strict: bool = False,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Validates an evidence ledger and optional `SpecManifest`."""
    ev_args = ["validate", "--ledger", str(ledger_path)]
    if strict:
        ev_args.append("--strict")
    ev_code, ev_report = run_rust_tool_json(
        "re-evidence", ev_args, paths=paths, allow_exit_codes=(0, 2, 3)
    )

    spec_code = 0
    spec_report: dict[str, Any] | None = None
    if spec_path is not None:
        spec_code, spec_report = run_rust_tool_json(
            "re-codegen",
            ["validate-spec", "--spec", str(spec_path), "--ledger", str(ledger_path)],
            paths=paths,
            allow_exit_codes=(0, 2),
        )

    overall_ok = ev_code == 0 and spec_code == 0
    return {
        "ok": overall_ok,
        "evidence_exit_code": ev_code,
        "evidence_validation": ev_report,
        "spec_exit_code": spec_code if spec_path is not None else None,
        "spec_validation": spec_report,
    }


def snapshot_ledger(
    ledger_path: Path,
    out_path: Path,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Creates a deterministic SHA-256-sealed snapshot via `re-evidence snapshot`."""
    _, snap = run_rust_tool_json(
        "re-evidence",
        ["snapshot", "--ledger", str(ledger_path), "--out", str(out_path)],
        paths=paths,
    )
    return snap


def generate_crate(
    spec_path: Path,
    out_dir: Path,
    ledger_path: Path | None = None,
    force: bool = False,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Generates a 100% Rust target crate via `re-codegen generate`."""
    args = ["generate", "--spec", str(spec_path), "--out", str(out_dir)]
    if ledger_path is not None:
        args.extend(["--ledger", str(ledger_path)])
    if force:
        args.append("--force")
    _, report = run_rust_tool_json("re-codegen", args, paths=paths)
    return report


def blend_specs_cli(
    name: str,
    kind: str,
    description: str,
    sources: list[str],
    out_spec: Path,
    ledgers: list[Path] | None = None,
    merged_ledger_out: Path | None = None,
    custom_features_file: Path | None = None,
    inline_custom_features: list[str] | None = None,
    preview_title: str | None = None,
    preview_port: int | None = None,
    preview_markers: list[str] | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Blends 1+ clean-room targets and/or custom feature specs into a unified `SpecManifest`."""
    args = [
        "blend",
        "--name",
        name,
        "--kind",
        kind,
        "--description",
        description,
        "--out",
        str(out_spec),
    ]
    for src in sources:
        args.extend(["--source", src])
    for led in ledgers or []:
        args.extend(["--ledger", str(led)])
    if merged_ledger_out is not None:
        args.extend(["--merged-ledger", str(merged_ledger_out)])

    temp_custom_file: Path | None = None
    try:
        features_payload: list[dict[str, Any]] = []
        if custom_features_file is not None:
            loaded = json.loads(custom_features_file.read_text(encoding="utf-8"))
            if isinstance(loaded, list):
                features_payload.extend(loaded)
            else:
                features_payload.append(loaded)

        for idx, raw in enumerate(inline_custom_features or [], start=1):
            if ":" in raw:
                feat_name, feat_desc = raw.split(":", 1)
            else:
                feat_name, feat_desc = raw, f"Custom feature {raw}"
            feat_name = feat_name.strip()
            features_payload.append(
                {
                    "id": f"FEAT-CUSTOM-{idx:03d}",
                    "name": feat_name,
                    "description": feat_desc.strip(),
                    "ui_label": feat_name.replace("_", " ").title(),
                    "handler_summary": feat_desc.strip(),
                    "inputs": ["&str"],
                    "outputs": ["CustomFeatureOutput"],
                    "acceptance_checks": [f"POST /api/feature/{feat_name} returns 200 OK"],
                }
            )

        if features_payload:
            tmp = tempfile.NamedTemporaryFile(
                mode="w", suffix=".json", delete=False, encoding="utf-8"
            )
            json.dump(features_payload, tmp, indent=2)
            tmp.close()
            temp_custom_file = Path(tmp.name)
            args.extend(["--custom-features", str(temp_custom_file)])

        if preview_title:
            args.extend(["--preview-title", preview_title])
        if preview_port is not None:
            args.extend(["--preview-port", str(preview_port)])
        for marker in preview_markers or []:
            args.extend(["--preview-marker", marker])

        _, blended = run_rust_tool_json("re-codegen", args, paths=paths)
        return blended
    finally:
        if temp_custom_file is not None and temp_custom_file.exists():
            temp_custom_file.unlink()


def _http_call(url: str, method: str = "GET", body: bytes | None = None) -> tuple[int, str]:
    req = urllib.request.Request(url, data=body, method=method)
    try:
        with urllib.request.urlopen(req, timeout=3.0) as resp:
            return resp.status, resp.read().decode("utf-8", errors="replace")
    except urllib.error.HTTPError as err:
        return err.code, err.read().decode("utf-8", errors="replace")


def preview_verify_crate(
    crate_dir: Path,
    port: int = 8787,
    expected_markers: list[str] | None = None,
    inspect_hex: str | None = None,
    state_events: list[str] | None = None,
    timeout_sec: float = 20.0,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Self-verification gate: stub audit -> cargo check/test -> live `localhost` HTTP preview verification."""
    repo = paths or get_repo_paths()
    crate_dir = crate_dir.resolve()
    manifest = str(crate_dir / "Cargo.toml")

    audit = audit_rust_crate(crate_dir, paths=repo)
    if not audit["clean"]:
        raise RuntimeError(
            f"Self-verification failed stub audit: {json.dumps(audit['findings'], indent=2)}"
        )

    cargo = find_cargo_executable()
    env = build_rust_env()
    run_command([cargo, "check", "--manifest-path", manifest, "--all-targets"], cwd=repo.root, env=env)
    test_proc = run_command([cargo, "test", "--manifest-path", manifest], cwd=repo.root, env=env)

    cmd = [cargo, "run", "--quiet", "--manifest-path", manifest, "--", "serve", "--port", str(port)]
    proc = subprocess.Popen(
        cmd,
        cwd=str(crate_dir),
        env=env,
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
    )

    resolved_port = port
    deadline = time.monotonic() + timeout_sec
    health_data: dict[str, Any] | None = None
    diagnostics: list[str] = []

    try:
        while time.monotonic() < deadline:
            if proc.poll() is not None:
                stderr_out = proc.stderr.read() if proc.stderr else ""
                stdout_out = proc.stdout.read() if proc.stdout else ""
                raise RuntimeError(
                    f"localhost preview server exited early (code {proc.returncode}): {stderr_out or stdout_out}"
                )

            if resolved_port == 0 and proc.stdout is not None:
                line = proc.stdout.readline()
                match = re.search(r"http://(?:localhost|127\.0\.0\.1):(\d+)", line)
                if match:
                    resolved_port = int(match.group(1))

            if resolved_port > 0:
                try:
                    status, body = _http_call(f"http://127.0.0.1:{resolved_port}/health")
                    if status == 200:
                        health_data = json.loads(body)
                        break
                except Exception:
                    pass
            time.sleep(0.1)

        if health_data is None:
            raise RuntimeError(f"Timed out waiting for localhost preview on port {resolved_port}")

        localhost_url = f"http://localhost:{resolved_port}"
        loopback_url = f"http://127.0.0.1:{resolved_port}"

        status_html, html_body = _http_call(f"{loopback_url}/")
        if status_html != 200 or "<!doctype html>" not in html_body.lower():
            raise RuntimeError(f"GET / failed visual HTML check (status={status_html})")

        for unrendered in ("__PORT__", "__ZERO_TELEMETRY__", "__CAPS__", "__FEATS__", "__UNKS__"):
            if unrendered in html_body:
                raise RuntimeError(f"Unrendered UI placeholder found in HTML: {unrendered}")

        for marker in expected_markers or []:
            if marker not in html_body:
                raise RuntimeError(f"Expected UI marker '{marker}' missing from localhost HTML")

        status_man, manifest_body = _http_call(f"{loopback_url}/api/manifest")
        if status_man != 200:
            raise RuntimeError(f"GET /api/manifest failed (status={status_man})")
        manifest_json = json.loads(manifest_body)

        feature_checks: list[dict[str, Any]] = []
        for feat in manifest_json.get("custom_features", []):
            feat_name = feat["name"]
            f_status, f_body = _http_call(
                f"{loopback_url}/api/feature/{feat_name}",
                method="POST",
                body=b"self-verify",
            )
            f_json = json.loads(f_body)
            if f_status != 200 or not f_json.get("ok"):
                raise RuntimeError(f"POST /api/feature/{feat_name} failed: {f_body}")
            feature_checks.append({"feature": feat_name, "status": f_status, "ok": True})

        inspect_result: dict[str, Any] | None = None
        if inspect_hex is not None:
            i_status, i_body = _http_call(
                f"{loopback_url}/api/inspect",
                method="POST",
                body=json.dumps({"hex": inspect_hex}).encode("utf-8"),
            )
            inspect_result = json.loads(i_body)
            if i_status != 200 or not inspect_result.get("ok"):
                raise RuntimeError(f"POST /api/inspect failed: {i_body}")

        state_checks: list[dict[str, Any]] = []
        for ev in state_events or []:
            s_status, s_body = _http_call(
                f"{loopback_url}/api/state/{ev}",
                method="POST",
                body=b"",
            )
            s_json = json.loads(s_body)
            if s_status != 200 or not s_json.get("ok"):
                raise RuntimeError(f"POST /api/state/{ev} failed: {s_body}")
            state_checks.append({"event": ev, "state": s_json.get("state")})

        diagnostics.append(f"GET /health -> 200 OK (zero_telemetry={health_data.get('zero_telemetry')})")
        diagnostics.append(f"GET / -> 200 OK ({len(html_body)} bytes HTML)")
        diagnostics.append(f"GET /api/manifest -> 200 OK ({len(feature_checks)} custom feature routes verified)")

    finally:
        if proc.poll() is None:
            proc.terminate()
            try:
                proc.wait(timeout=5)
            except subprocess.TimeoutExpired:
                proc.kill()
                proc.wait(timeout=5)

    stderr_remaining = proc.stderr.read() if proc.stderr else ""
    if "panicked at" in stderr_remaining:
        raise RuntimeError(f"Runtime panic captured in localhost server stderr:\n{stderr_remaining}")

    return {
        "verified": True,
        "crate_dir": str(crate_dir),
        "localhost_url": f"http://localhost:{resolved_port}",
        "loopback_url": f"http://127.0.0.1:{resolved_port}",
        "start_command": f"cargo run --manifest-path {crate_dir / 'Cargo.toml'} -- serve --port {port or 8787}",
        "stop_command": "Ctrl+C (SIGINT)",
        "stub_audit_clean": audit["clean"],
        "files_audited": audit["files_scanned"],
        "cargo_test_ok": True,
        "health": health_data,
        "feature_checks": feature_checks,
        "inspect_check": inspect_result,
        "state_checks": state_checks,
        "diagnostics": diagnostics,
        "cargo_test_summary": test_proc.stdout.strip(),
    }


def craft_crate(
    ledger_path: Path | None,
    spec_path: Path,
    out_dir: Path,
    force: bool = True,
    verify_preview: bool = False,
    preview_port: int | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Craft-to-Completion loop: strict validation -> codegen -> audit -> cargo check/test -> localhost preview."""
    repo = paths or get_repo_paths()
    validation: dict[str, Any] | None = None
    if ledger_path is not None:
        validation = validate_artifacts(ledger_path, spec_path=spec_path, strict=True, paths=repo)
        if not validation["ok"]:
            raise RuntimeError(
                f"Validation gate failed before craft: {json.dumps(validation, indent=2)}"
            )

    codegen_report = generate_crate(
        spec_path=spec_path,
        out_dir=out_dir,
        ledger_path=ledger_path,
        force=force,
        paths=repo,
    )

    audit = audit_rust_crate(out_dir, paths=repo)
    if not audit["clean"]:
        raise RuntimeError(f"Generated crate failed stub audit: {json.dumps(audit, indent=2)}")

    cargo = find_cargo_executable()
    env = build_rust_env()
    manifest = str(out_dir / "Cargo.toml")

    run_command([cargo, "check", "--manifest-path", manifest, "--all-targets"], cwd=repo.root, env=env)
    test_proc = run_command([cargo, "test", "--manifest-path", manifest], cwd=repo.root, env=env)

    spec_data = json.loads(spec_path.read_text(encoding="utf-8"))
    has_preview = spec_data.get("preview") is not None or spec_data.get("crate_kind") == "web_app"
    preview_report: dict[str, Any] | None = None
    if verify_preview and has_preview:
        spec_preview = spec_data.get("preview") or {}
        target_port = preview_port if preview_port is not None else int(spec_preview.get("port", 8787))
        markers = list(spec_preview.get("expected_ui_markers", []))
        preview_report = preview_verify_crate(
            crate_dir=out_dir,
            port=target_port,
            expected_markers=markers,
            paths=repo,
        )

    return {
        "crafted": True,
        "crate_name": codegen_report["crate_name"],
        "output_dir": str(out_dir),
        "generated_files": codegen_report["generated_files"],
        "validation": validation or codegen_report["validation"],
        "stub_audit_clean": audit["clean"],
        "cargo_check_ok": True,
        "cargo_test_ok": True,
        "localhost_preview": preview_report,
        "cargo_test_summary": test_proc.stdout.strip(),
    }


def build_agent_packet(
    ledger_path: Path,
    spec_path: Path | None = None,
    inspection_paths: list[Path] | None = None,
    out_path: Path | None = None,
    output_format: str = "markdown",
    paths: RepoPaths | None = None,
) -> str:
    """Formats a clean-room Markdown or JSON handoff report for a coding agent."""
    validation = validate_artifacts(ledger_path, spec_path=spec_path, paths=paths)
    ledger_data = json.loads(ledger_path.read_text(encoding="utf-8"))
    spec_data = json.loads(spec_path.read_text(encoding="utf-8")) if spec_path else None
    inspections = [
        {"file": p.name, "packet": json.loads(p.read_text(encoding="utf-8"))}
        for p in (inspection_paths or [])
    ]

    if output_format == "json":
        payload = {
            "gate_passed": validation["ok"],
            "strict_ready": validation["evidence_validation"].get("strict_ready", False),
            "validation": validation,
            "ledger": ledger_data,
            "spec_manifest": spec_data,
            "inspections": inspections,
        }
        rendered = json.dumps(payload, indent=2) + "\n"
        if out_path is not None:
            out_path.parent.mkdir(parents=True, exist_ok=True)
            out_path.write_text(rendered, encoding="utf-8")
        return rendered

    md_proc = run_rust_tool(
        "re-evidence",
        ["report", "--ledger", str(ledger_path), "--format", "markdown"],
        paths=paths,
    )

    sections = [
        "# ArtCraft-REA Clean-Room Builder Packet\n",
        "> **Firewall Rule**: Implement ONLY from the verified `SpecManifest` and clean-room "
        "evidence below. Do not inspect or copy proprietary source code, do not bypass DRM/licensing, "
        "never emit `todo!()` stubs, and keep all generated code 100% Rust with zero telemetry.\n",
        f"- **Gate Status**: `{'PASS' if validation['ok'] else 'FAIL'}`",
        f"- **Strict Readiness**: `{validation['evidence_validation'].get('strict_ready', False)}`\n",
        md_proc.stdout.strip(),
    ]

    if spec_data is not None:
        sections.append("\n## Target Rust `SpecManifest` Summary\n")
        sections.append(f"- **Crate**: `{spec_data.get('crate_name')}` (`{spec_data.get('crate_kind')}`)")
        sections.append(f"- **Use Rayon**: `{spec_data.get('use_rayon', False)}`")
        sections.append(
            f"- **Required Evidence IDs**: `{', '.join(spec_data.get('required_evidence_ids', []))}`"
        )
        fmt = spec_data.get("format")
        if fmt:
            sections.append(
                f"- **Format**: `{fmt.get('format_name')}` (endianness=`{fmt.get('endianness')}`, has_chunks=`{fmt.get('has_chunks')}`)"
            )
        unknowns = spec_data.get("unknowns", spec_data.get("unresolved_unknowns", []))
        if unknowns:
            sections.append("- **Spec Quarantined Unknowns**:")
            for unk in unknowns:
                sections.append(f"  - {unk}")

    if inspections:
        sections.append("\n## Safe Inspection Highlights\n")
        for item in inspections:
            pkt = item["packet"]
            sigs = ", ".join(s["name"] for s in pkt.get("detected_signatures", [])) or "custom/unknown"
            ent = pkt.get("entropy", {})
            sections.append(
                f"- `{item['file']}`: size={pkt.get('size_bytes')}B, sha256=`{pkt.get('sha256')}`, "
                f"signatures=`{sigs}`, classification=`{ent.get('classification')}`, "
                f"entropy={ent.get('overall_entropy')}"
            )

    sections.append(
        "\n## Builder Craft-to-Completion Checklist\n"
        "1. Preserve clear module boundaries (`error.rs`, `format.rs`, `capabilities.rs`, `lib.rs`).\n"
        "2. Ensure `cargo check --all-targets` and `cargo test` pass with zero stubs (`todo!()`).\n"
        "3. Keep telemetry disabled (`ZERO_TELEMETRY == true`) and preserve `QUARANTINED_UNKNOWNS`.\n"
    )

    packet_md = "\n".join(sections).rstrip() + "\n"
    if out_path is not None:
        out_path.parent.mkdir(parents=True, exist_ok=True)
        out_path.write_text(packet_md, encoding="utf-8")
    return packet_md


def _make_sample_pfrm(version: int, flags: int, chunks: list[tuple[bytes, bytes]]) -> bytes:
    header = bytearray()
    header.extend(b"PFRM")
    header.extend(struct.pack("<HH", version, flags))
    body = bytearray()
    for tag, payload in chunks:
        body.extend(tag)
        body.extend(struct.pack("<I", len(payload)))
        body.extend(payload)
    total_len = 16 + len(body)
    header.extend(struct.pack("<II", total_len, len(chunks)))
    return bytes(header) + bytes(body)


def run_smoke_check(workdir: Path, paths: RepoPaths | None = None) -> dict[str, Any]:
    """Runs an end-to-end clean-room workflow smoke check covering Rust tools + crafted crate."""
    repo = paths or get_repo_paths()
    build_core_binaries(repo)

    workdir = workdir.resolve()
    fixtures_dir = workdir / "fixtures"
    fixtures_dir.mkdir(parents=True, exist_ok=True)

    sample_a_path = fixtures_dir / "sample_a.pfrm"
    sample_b_path = fixtures_dir / "sample_b.pfrm"
    sample_a_path.write_bytes(
        _make_sample_pfrm(1, 0, [(b"META", b"rate=48000"), (b"DATA", b"\x01\x02\x03\x04")])
    )
    sample_b_path.write_bytes(
        _make_sample_pfrm(1, 2, [(b"META", b"rate=96000"), (b"DATA", b"\x10\x20\x30\x40\x50\x60")])
    )

    pkt_a_path = workdir / "inspect_a.json"
    pkt_a = inspect_artifact(sample_a_path, out_path=pkt_a_path, paths=repo)
    version_read = read_offset(sample_a_path, offset=4, read_type="u16le", paths=repo)
    chunk_scan = scan_artifact(sample_b_path, chunks_from=16, endian="little", paths=repo)
    infer_report = infer_schema(dir_path=fixtures_dir, out_path=workdir / "infer.json", paths=repo)
    diff_report = diff_artifacts(sample_a_path, sample_b_path, out_path=workdir / "diff.json", paths=repo)
    bench_report = bench_artifact(sample_b_path, iterations=5, paths=repo)

    init_info = init_project("smoke-pulse", "binary-container", workdir, paths=repo)
    ledger_path = Path(init_info["ledger_path"])

    add_evidence(
        ledger_path=ledger_path,
        evidence_id="EV-001",
        title="Fixed 4-byte ASCII magic 'PFRM', version=1, and u16 LE flags",
        source_type="binary_fixture",
        source_ref=f"{sample_a_path.name}#0..8",
        confidence="high",
        observations=["Bytes 0..4 decode as ASCII 'PFRM'", "Bytes 4..6 decode as u16 LE version=1"],
        falsification="Flip byte 0 and verify parser returns CleanRoomError::InvalidMagic",
        sha256=pkt_a["sha256"],
        offset=0,
        length=8,
        tags=["header", "magic"],
        paths=repo,
    )
    add_evidence(
        ledger_path=ledger_path,
        evidence_id="EV-002",
        title="Declared byte size field at offset 8 and chunk count at offset 12",
        source_type="differential_test",
        source_ref="re-inspect infer across sample_a.pfrm and sample_b.pfrm",
        confidence="high",
        observations=["u32 LE at offset 8 matches file size across all samples"],
        falsification="Append 1 byte without updating offset 8 and verify SizeMismatch",
        offset=8,
        length=8,
        tags=["header", "length"],
        paths=repo,
    )
    add_evidence(
        ledger_path=ledger_path,
        evidence_id="EV-003",
        title="FourCC + u32 LE TLV chunks starting at offset 16",
        source_type="differential_test",
        source_ref="re-inspect scan --chunks-from 16",
        confidence="medium",
        observations=["META and DATA chunks terminate cleanly at EOF"],
        falsification="Corrupt chunk length beyond EOF and verify ChunkOutOfBounds",
        unknowns=["Optional trailer checksum chunk behavior not observed in minimal samples"],
        offset=16,
        length=8,
        tags=["chunks", "tlv"],
        paths=repo,
    )

    snapshot_path = workdir / "snapshot.json"
    snap = snapshot_ledger(ledger_path, snapshot_path, paths=repo)

    spec_path = workdir / "spec.json"
    spec_payload = {
        "spec_version": "1.0",
        "crate_name": "smoke-pulseframe",
        "crate_kind": "library_and_cli",
        "description": "Clean-room PulseFrame smoke crate generated by ArtCraft-REA",
        "evidence_ledger_sha256": snap["ledger_sha256"],
        "required_evidence_ids": ["EV-001", "EV-002", "EV-003"],
        "clean_room": {
            "clean_room_only": True,
            "no_proprietary_source": True,
            "no_drm_bypass": True,
            "zero_telemetry": True,
        },
        "use_rayon": False,
        "format": {
            "format_name": "PulseFrame",
            "magic_ascii": "PFRM",
            "endianness": "little",
            "expected_total_size_field": "declared_total_bytes",
            "expected_chunk_count_field": "chunk_count",
            "header_fields": [
                {
                    "name": "version",
                    "kind": "u16",
                    "expected_const": 1,
                    "description": "Format version",
                    "evidence_id": "EV-001",
                },
                {
                    "name": "flags",
                    "kind": "u16",
                    "description": "Header flags",
                    "evidence_id": "EV-001",
                },
                {
                    "name": "declared_total_bytes",
                    "kind": "u32",
                    "description": "Declared total file length",
                    "evidence_id": "EV-002",
                },
                {
                    "name": "chunk_count",
                    "kind": "u32",
                    "description": "Number of TLV chunks following header",
                    "evidence_id": "EV-002",
                },
            ],
            "has_chunks": True,
            "flag_bits": [
                {
                    "name": "stereo_96k",
                    "field_name": "flags",
                    "bit": 1,
                    "description": "Marks 96 kHz stereo variant",
                    "evidence_id": "EV-001",
                }
            ],
        },
        "capabilities": [
            {
                "id": "CAP-001",
                "name": "parse_pulseframe",
                "description": "Decode PulseFrame headers and TLV chunks with strict bounds checks",
                "evidence_ids": ["EV-001", "EV-002", "EV-003"],
                "inputs": ["&[u8]"],
                "outputs": ["Document"],
                "unknowns": ["Optional trailer checksum semantics"],
            }
        ],
        "unknowns": ["Optional trailer checksum chunk semantics remain unverified"],
    }
    spec_path.write_text(json.dumps(spec_payload, indent=2) + "\n", encoding="utf-8")

    generated_dir = workdir / "generated-crate"
    craft_report = craft_crate(
        ledger_path=ledger_path,
        spec_path=spec_path,
        out_dir=generated_dir,
        force=True,
        paths=repo,
    )

    cargo = find_cargo_executable()
    env = build_rust_env()
    cli_proc = run_command(
        [
            cargo,
            "run",
            "--quiet",
            "--manifest-path",
            str(generated_dir / "Cargo.toml"),
            "--",
            "inspect",
            str(sample_a_path),
        ],
        cwd=repo.root,
        env=env,
    )

    packet_path = workdir / "agent_packet.md"
    build_agent_packet(
        ledger_path=ledger_path,
        spec_path=spec_path,
        inspection_paths=[pkt_a_path],
        out_path=packet_path,
        paths=repo,
    )

    return {
        "smoke_passed": True,
        "workdir": str(workdir),
        "ledger_sha256": snap["ledger_sha256"],
        "version_at_offset_4": version_read["decoded"]["value"],
        "scanned_chunks": chunk_scan["chunk_count"],
        "inferred_prefix": infer_report["common_prefix_ascii"],
        "diff_regions": len(diff_report["regions"]),
        "bench_parallel_mb_per_sec": bench_report["parallel_mb_per_sec"],
        "generated_crate": craft_report["crate_name"],
        "generated_cli_inspect_output": cli_proc.stdout.strip(),
        "agent_packet_path": str(packet_path),
    }
