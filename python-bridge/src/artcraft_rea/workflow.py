"""Skill workflow orchestration, differential/craft-to-completion loop, and agent report builders."""

from __future__ import annotations

import difflib
import html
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
    out_dir = out_dir.resolve()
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
    ledger_path = ledger_path.resolve()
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


def set_provenance(
    ledger_path: Path,
    observer_id: str,
    builder_id: str | None = None,
    separation_mode: str = "logged_phases",
    spec_md_sha256: str | None = None,
    builder_only_spec: bool | None = None,
    handoff_notes: str | None = None,
    transformation_notes: str | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Records observer/builder separation provenance on an existing `EvidenceLedger`."""
    ledger_path = ledger_path.resolve()
    args = [
        "set-provenance",
        "--ledger",
        str(ledger_path),
        "--observer",
        observer_id,
        "--mode",
        separation_mode,
    ]
    if builder_id:
        args.extend(["--builder", builder_id])
    if spec_md_sha256:
        args.extend(["--spec-sha256", spec_md_sha256])
    if builder_only_spec is not None:
        args.extend(["--builder-only-spec", "true" if builder_only_spec else "false"])
    if handoff_notes is not None:
        args.extend(["--handoff-notes", handoff_notes])
    if transformation_notes is not None:
        args.extend(["--transform-notes", transformation_notes])
    _, report = run_rust_tool_json("re-evidence", args, paths=paths)
    return report


def log_phase(
    ledger_path: Path,
    phase: str,
    role: str,
    actor_id: str,
    notes: str,
    input_refs: list[str] | None = None,
    output_refs: list[str] | None = None,
    timestamp: str | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Appends a clean-room phase log event proving observer/builder separation."""
    ledger_path = ledger_path.resolve()
    args = [
        "log-phase",
        "--ledger",
        str(ledger_path),
        "--phase",
        phase,
        "--role",
        role,
        "--actor",
        actor_id,
        "--notes",
        notes,
    ]
    for r in input_refs or []:
        args.extend(["--input-ref", r])
    for r in output_refs or []:
        args.extend(["--output-ref", r])
    if timestamp:
        args.extend(["--timestamp", timestamp])
    _, report = run_rust_tool_json("re-evidence", args, paths=paths)
    return report


def add_interop_justification(
    ledger_path: Path,
    artifact: str,
    reason: str,
    evidence_id: str | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Records a justified functional interoperability constant across the clean-room wall."""
    ledger_path = ledger_path.resolve()
    args = [
        "add-interop",
        "--ledger",
        str(ledger_path),
        "--artifact",
        artifact,
        "--reason",
        reason,
    ]
    if evidence_id:
        args.extend(["--evidence", evidence_id])
    _, report = run_rust_tool_json("re-evidence", args, paths=paths)
    return report


def diff_ledgers(
    left_ledger: Path,
    right_ledger: Path,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Compares two evidence ledgers via `re-evidence diff`."""
    args = ["diff", "--left", str(left_ledger.resolve()), "--right", str(right_ledger.resolve())]
    if out_path is not None:
        args.extend(["--out", str(out_path.resolve())])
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
    args = [
        "merge",
        "--ledgers",
        *(str(p.resolve()) for p in ledgers),
        "--project",
        project,
        "--domain",
        domain,
        "--out",
        str(out_path.resolve()),
    ]
    _, report = run_rust_tool_json("re-evidence", args, paths=paths)
    return report


def audit_rust_crate(
    crate_dir: Path,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Audits a Rust crate for stubs (`todo!()`, `unimplemented!()`, descriptor-only stubs)."""
    args = ["audit-crate", "--dir", str(crate_dir.resolve())]
    if out_path is not None:
        args.extend(["--out", str(out_path.resolve())])
    _, report = run_rust_tool_json("re-inspect", args, paths=paths, allow_exit_codes=(0, 2))
    return report


def similarity_audit_crate(
    crate_dir: Path,
    brands: list[str] | None = None,
    target_strings: list[str] | None = None,
    target_strings_file: Path | None = None,
    forbidden_hashes: list[str] | None = None,
    allowed_interop: list[str] | None = None,
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Scans a generated project for copied target strings, brand names, and asset hashes."""
    args = ["similarity-audit", "--dir", str(crate_dir.resolve())]
    for b in brands or []:
        args.extend(["--brand", b])
    for s in target_strings or []:
        args.extend(["--target-string", s])
    if target_strings_file is not None:
        args.extend(["--target-strings-file", str(target_strings_file.resolve())])
    for h in forbidden_hashes or []:
        args.extend(["--forbidden-hash", h])
    for a in allowed_interop or []:
        args.extend(["--allow-interop", a])
    if out_path is not None:
        args.extend(["--out", str(out_path.resolve())])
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
    ledger_path = ledger_path.resolve()
    ev_args = ["validate", "--ledger", str(ledger_path)]
    if strict:
        ev_args.append("--strict")
    ev_code, ev_report = run_rust_tool_json(
        "re-evidence", ev_args, paths=paths, allow_exit_codes=(0, 2, 3)
    )

    spec_code = 0
    spec_report: dict[str, Any] | None = None
    if spec_path is not None:
        spec_path = spec_path.resolve()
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
        ["snapshot", "--ledger", str(ledger_path.resolve()), "--out", str(out_path.resolve())],
        paths=paths,
    )
    return snap


def get_spec_schema(
    out_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Emits the Draft 2020-12 JSON Schema for `SpecManifest` via `re-codegen schema`."""
    args = ["schema"]
    if out_path is not None:
        args.extend(["--out", str(out_path.resolve())])
    _, schema = run_rust_tool_json("re-codegen", args, paths=paths)
    return schema


def generate_crate(
    spec_path: Path,
    out_dir: Path,
    ledger_path: Path | None = None,
    force: bool = False,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Generates a 100% Rust target crate via `re-codegen generate`."""
    args = ["generate", "--spec", str(spec_path.resolve()), "--out", str(out_dir.resolve())]
    if ledger_path is not None:
        args.extend(["--ledger", str(ledger_path.resolve())])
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
        str(out_spec.resolve()),
    ]
    for src in sources:
        if ":" in src and not (len(src) >= 2 and src[1] == ":" and src.count(":") == 1):
            split_idx = src.rfind(":")
            spec_p = Path(src[:split_idx]).resolve()
            args.extend(["--source", f"{spec_p}:{src[split_idx + 1:]}"])
        else:
            args.extend(["--source", str(Path(src).resolve())])
    for led in ledgers or []:
        args.extend(["--ledger", str(led.resolve())])
    if merged_ledger_out is not None:
        args.extend(["--merged-ledger", str(merged_ledger_out.resolve())])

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
    html_out: Path | None = None,
    timeout_sec: float = 20.0,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Self-verification gate: stub audit -> cargo check/test -> live `localhost` HTTP preview + optional standalone HTML."""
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
    run_command([cargo, "check", "--manifest-path", manifest, "--all-targets"], cwd=crate_dir, env=env)
    test_proc = run_command([cargo, "test", "--manifest-path", manifest], cwd=crate_dir, env=env)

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

    standalone_html_path: str | None = None
    if html_out is not None:
        html_out = html_out.resolve()
        html_out.parent.mkdir(parents=True, exist_ok=True)
        standalone_html = _render_standalone_preview_html(
            crate_name=str(health_data.get("crate", crate_dir.name)),
            localhost_url=f"http://localhost:{resolved_port}",
            live_html=html_body,
            health_data=health_data,
            manifest_json=manifest_json,
            feature_checks=feature_checks,
            inspect_result=inspect_result,
            state_checks=state_checks,
        )
        html_out.write_text(standalone_html, encoding="utf-8")
        standalone_html_path = str(html_out)

    return {
        "verified": True,
        "crate_dir": str(crate_dir),
        "localhost_url": f"http://localhost:{resolved_port}",
        "loopback_url": f"http://127.0.0.1:{resolved_port}",
        "standalone_html_path": standalone_html_path,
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


def _render_standalone_preview_html(
    crate_name: str,
    localhost_url: str,
    live_html: str,
    health_data: dict[str, Any],
    manifest_json: dict[str, Any],
    feature_checks: list[dict[str, Any]],
    inspect_result: dict[str, Any] | None,
    state_checks: list[dict[str, Any]],
) -> str:
    """Renders a portable, phone-friendly standalone HTML snapshot driven by builder output."""
    rows: list[str] = []
    for cap in manifest_json.get("capabilities", []):
        obs = "Observed in live /api/manifest & cargo test"
        rows.append(
            f"<tr><td>Capability: <code>{html.escape(str(cap.get('name')))}</code></td>"
            f"<td>Registered ({html.escape(str(cap.get('id')))})</td><td>{obs}</td><td>PASS</td></tr>"
        )
    for fc in feature_checks:
        rows.append(
            f"<tr><td>Custom Feature: <code>{html.escape(str(fc.get('feature')))}</code></td>"
            f"<td>HTTP 200 ok=true</td><td>HTTP {fc.get('status')} ok={fc.get('ok')}</td><td>PASS</td></tr>"
        )
    if inspect_result is not None:
        rows.append(
            f"<tr><td>Live Byte Inspect</td><td>ok=true</td>"
            f"<td><code>{html.escape(json.dumps(inspect_result))}</code></td><td>PASS</td></tr>"
        )
    for sc in state_checks:
        rows.append(
            f"<tr><td>State Transition: <code>{html.escape(str(sc.get('event')))}</code></td>"
            f"<td>Valid transition</td><td>state=<code>{html.escape(str(sc.get('state')))}</code></td><td>PASS</td></tr>"
        )

    unks_html = "".join(
        f"<li>{html.escape(str(u))}</li>" for u in manifest_json.get("unknowns", [])
    ) or "<li>None recorded</li>"

    return (
        "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n"
        "<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n"
        f"<title>{html.escape(crate_name)} — Clean-Room Preview Snapshot</title>\n"
        "<style>"
        "body{font-family:system-ui,-apple-system,sans-serif;background:#0b1120;color:#e2e8f0;margin:0;padding:1rem;line-height:1.5}"
        ".wrap{max-width:780px;margin:0 auto}"
        ".card{background:#111827;border:1px solid #334155;border-radius:12px;padding:1rem;margin-bottom:1rem}"
        "table{width:100%;border-collapse:collapse;font-size:0.9rem;overflow-x:auto;display:block}"
        "th,td{border-bottom:1px solid #1f2937;padding:0.5rem;text-align:left}"
        ".pill{display:inline-block;background:#065f46;color:#d1fae5;padding:0.2rem 0.6rem;border-radius:999px;font-size:0.8rem}"
        "</style>\n</head>\n<body>\n<div class=\"wrap\">\n"
        f"<h1>{html.escape(crate_name)} — Standalone Mobile Preview</h1>\n"
        f"<p><span class=\"pill\">localhost: {html.escape(localhost_url)}</span> "
        f"<span class=\"pill\">zero_telemetry={html.escape(str(health_data.get('zero_telemetry')))}</span></p>\n"
        "<div class=\"card\"><h2>Claimed vs. Observed Oracle Table</h2>"
        "<table><thead><tr><th>Check</th><th>Claimed</th><th>Observed</th><th>Status</th></tr></thead>"
        f"<tbody>{''.join(rows)}</tbody></table></div>\n"
        f"<div class=\"card\"><h2>Mistakes, Gaps &amp; Quarantined Unknowns</h2><ul>{unks_html}</ul></div>\n"
        "<div class=\"card\"><h2>Captured Live Localhost UI Output</h2>"
        f"<div>{live_html}</div></div>\n"
        "</div>\n</body>\n</html>\n"
    )


def oracle_verify_crate(
    crate_dir: Path,
    sample_fixtures: list[Path] | None = None,
    oracle_path: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Composite end-to-end oracle: runs built Rust CLI on real samples and diffs output against expected assertions."""
    _ = paths
    crate_dir = crate_dir.resolve()
    manifest = str(crate_dir / "Cargo.toml")
    cargo = find_cargo_executable()
    env = build_rust_env()

    sample_results: list[dict[str, Any]] = []
    for sample in sample_fixtures or []:
        sample_abs = sample.resolve()
        if not sample_abs.is_file():
            raise RuntimeError(f"Oracle sample fixture does not exist: {sample_abs}")
        proc = run_command(
            [cargo, "run", "--quiet", "--manifest-path", manifest, "--", "inspect", str(sample_abs)],
            cwd=crate_dir,
            env=env,
        )
        if "Valid document:" not in proc.stdout:
            raise RuntimeError(
                f"Oracle CLI inspect failed on {sample_abs}: {proc.stdout}\n{proc.stderr}"
            )
        sample_results.append(
            {"fixture": str(sample_abs), "ok": True, "stdout": proc.stdout.strip()}
        )

    case_results: list[dict[str, Any]] = []
    if oracle_path is not None:
        oracle_abs = oracle_path.resolve()
        oracle_data = json.loads(oracle_abs.read_text(encoding="utf-8"))
        cases = oracle_data.get("cases", oracle_data if isinstance(oracle_data, list) else [])
        base_dir = oracle_abs.parent
        for idx, case in enumerate(cases):
            args = [str(a) for a in case.get("command", [])]
            if not args:
                raise RuntimeError(f"Oracle case {idx} missing non-empty 'command'")
            resolved_args = []
            for a in args:
                cand = base_dir / a
                resolved_args.append(str(cand.resolve()) if cand.exists() else a)
            expected_rc = int(case.get("expected_exit_code", 0))
            proc = subprocess.run(
                [cargo, "run", "--quiet", "--manifest-path", manifest, "--", *resolved_args],
                cwd=str(crate_dir),
                env=env,
                text=True,
                capture_output=True,
                check=False,
            )
            if proc.returncode != expected_rc:
                raise RuntimeError(
                    f"Oracle case {idx} exit code {proc.returncode} != expected {expected_rc}\nstderr:\n{proc.stderr}"
                )
            for needle in case.get("expected_stdout_contains", []):
                if needle not in proc.stdout:
                    raise RuntimeError(
                        f"Oracle case {idx} missing expected output substring '{needle}'.\nActual stdout:\n{proc.stdout}"
                    )
            expected_exact = case.get("expected_exact_stdout")
            if expected_exact is not None and proc.stdout.strip() != str(expected_exact).strip():
                diff = "\n".join(
                    difflib.unified_diff(
                        str(expected_exact).strip().splitlines(),
                        proc.stdout.strip().splitlines(),
                        fromfile="expected",
                        tofile="actual",
                        lineterm="",
                    )
                )
                raise RuntimeError(f"Oracle case {idx} output mismatch:\n{diff}")
            case_results.append(
                {
                    "case": idx,
                    "command": args,
                    "exit_code": proc.returncode,
                    "ok": True,
                }
            )

    return {
        "oracle_passed": True,
        "crate_dir": str(crate_dir),
        "sample_count": len(sample_results),
        "samples": sample_results,
        "case_count": len(case_results),
        "cases": case_results,
    }


def craft_crate(
    ledger_path: Path | None,
    spec_path: Path,
    out_dir: Path,
    force: bool = True,
    verify_preview: bool = False,
    preview_port: int | None = None,
    oracle_path: Path | None = None,
    extra_brands: list[str] | None = None,
    extra_target_strings: list[str] | None = None,
    html_out: Path | None = None,
    paths: RepoPaths | None = None,
) -> dict[str, Any]:
    """Craft-to-Completion loop: strict validation -> codegen -> stub + similarity audit -> cargo check/test -> oracle -> localhost preview."""
    repo = paths or get_repo_paths()
    spec_path = spec_path.resolve()
    out_dir = out_dir.resolve()
    ledger_resolved = ledger_path.resolve() if ledger_path is not None else None

    validation: dict[str, Any] | None = None
    if ledger_resolved is not None:
        validation = validate_artifacts(ledger_resolved, spec_path=spec_path, strict=True, paths=repo)
        if not validation["ok"]:
            raise RuntimeError(
                f"Validation gate failed before craft: {json.dumps(validation, indent=2)}"
            )

    codegen_report = generate_crate(
        spec_path=spec_path,
        out_dir=out_dir,
        ledger_path=ledger_resolved,
        force=force,
        paths=repo,
    )

    audit = audit_rust_crate(out_dir, paths=repo)
    if not audit["clean"]:
        raise RuntimeError(f"Generated crate failed stub audit: {json.dumps(audit, indent=2)}")

    spec_data = json.loads(spec_path.read_text(encoding="utf-8"))
    trans = spec_data.get("transformation") or {}
    brands = list(trans.get("excluded_target_brands", []))
    if extra_brands:
        brands.extend(extra_brands)
    target_strings = list(trans.get("forbidden_target_strings", []))
    if extra_target_strings:
        target_strings.extend(extra_target_strings)
    forbidden_hashes = list(trans.get("forbidden_asset_sha256", []))
    allowed_interop = list(trans.get("allowed_interop_constants", []))

    if ledger_resolved is not None and ledger_resolved.is_file():
        ledger_data = json.loads(ledger_resolved.read_text(encoding="utf-8"))
        prov = ledger_data.get("provenance") or {}
        for ij in prov.get("interop_justifications", []):
            art = ij.get("artifact_or_constant")
            if art and art not in allowed_interop:
                allowed_interop.append(art)

    sim_audit: dict[str, Any] | None = None
    if brands or target_strings or forbidden_hashes:
        sim_audit = similarity_audit_crate(
            out_dir,
            brands=brands,
            target_strings=target_strings,
            forbidden_hashes=forbidden_hashes,
            allowed_interop=allowed_interop,
            paths=repo,
        )
        if not sim_audit["clean"]:
            raise RuntimeError(
                f"Clean-room similarity audit failed: {json.dumps(sim_audit, indent=2)}"
            )

    cargo = find_cargo_executable()
    env = build_rust_env()
    manifest = str(out_dir / "Cargo.toml")

    run_command([cargo, "check", "--manifest-path", manifest, "--all-targets"], cwd=out_dir, env=env)
    test_proc = run_command([cargo, "test", "--manifest-path", manifest], cwd=out_dir, env=env)

    resolved_samples: list[Path] = []
    for raw_fix in spec_data.get("sample_fixtures", []):
        p = Path(raw_fix)
        if p.is_file():
            resolved_samples.append(p)
        elif (spec_path.parent / p).is_file():
            resolved_samples.append(spec_path.parent / p)
        elif (out_dir / p).is_file():
            resolved_samples.append(out_dir / p)

    oracle_report: dict[str, Any] | None = None
    if resolved_samples or oracle_path is not None:
        oracle_report = oracle_verify_crate(
            out_dir,
            sample_fixtures=resolved_samples,
            oracle_path=oracle_path,
            paths=repo,
        )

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
            html_out=html_out,
            paths=repo,
        )

    return {
        "crafted": True,
        "crate_name": codegen_report["crate_name"],
        "output_dir": str(out_dir),
        "generated_files": codegen_report["generated_files"],
        "validation": validation or codegen_report["validation"],
        "stub_audit_clean": audit["clean"],
        "similarity_audit": sim_audit,
        "cargo_check_ok": True,
        "cargo_test_ok": True,
        "oracle_report": oracle_report,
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
