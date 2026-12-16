"""Process runner locating `cargo` and the compiled `rust-core` binaries."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
from dataclasses import dataclass
from pathlib import Path
from typing import Any


class RustBridgeError(RuntimeError):
    """Raised when locating or invoking `cargo` or a `rust-core` binary fails."""

    def __init__(self, message: str, returncode: int = 1, stdout: str = "", stderr: str = "") -> None:
        super().__init__(message)
        self.returncode = returncode
        self.stdout = stdout
        self.stderr = stderr


@dataclass(frozen=True)
class RepoPaths:
    root: Path
    rust_core: Path
    manifest_path: Path
    target_dir: Path


def find_repo_root(start: Path | None = None) -> Path:
    """Finds the repository root containing `rust-core/Cargo.toml`."""
    env_root = os.environ.get("ARTCRAFT_REA_ROOT")
    if env_root:
        candidate = Path(env_root).resolve()
        if (candidate / "rust-core" / "Cargo.toml").is_file():
            return candidate

    probes = []
    if start is not None:
        probes.append(start.resolve())
    probes.append(Path.cwd().resolve())
    probes.append(Path(__file__).resolve().parent)

    for probe in probes:
        for directory in (probe, *probe.parents):
            if (directory / "rust-core" / "Cargo.toml").is_file():
                return directory

    raise RustBridgeError(
        "Could not locate rust-core/Cargo.toml. Run inside the ArtCraft-REA repo or set ARTCRAFT_REA_ROOT."
    )


def get_repo_paths(root: Path | None = None) -> RepoPaths:
    resolved = find_repo_root(root)
    rust_core = resolved / "rust-core"
    return RepoPaths(
        root=resolved,
        rust_core=rust_core,
        manifest_path=rust_core / "Cargo.toml",
        target_dir=rust_core / "target",
    )


def find_cargo_executable() -> str:
    """Resolves `cargo` from PATH or standard CARGO_HOME / user locations."""
    direct = shutil.which("cargo")
    if direct:
        return direct

    exe_name = "cargo.exe" if os.name == "nt" else "cargo"
    candidates: list[Path] = []
    cargo_home = os.environ.get("CARGO_HOME")
    if cargo_home:
        candidates.append(Path(cargo_home) / "bin" / exe_name)
    candidates.append(Path.home() / ".cargo" / "bin" / exe_name)
    if os.name == "nt":
        candidates.append(Path("D:/rust/cargo/bin") / exe_name)

    for candidate in candidates:
        if candidate.is_file():
            return str(candidate)

    raise RustBridgeError(
        "Could not find `cargo` executable on PATH or in CARGO_HOME/bin."
    )


def build_rust_env() -> dict[str, str]:
    """Builds subprocess environment preserving or supplying Cargo bin paths."""
    env = os.environ.copy()
    cargo_exe = Path(find_cargo_executable())
    bin_dir = str(cargo_exe.parent)
    current_path = env.get("PATH", "")
    if bin_dir not in current_path.split(os.pathsep):
        env["PATH"] = f"{bin_dir}{os.pathsep}{current_path}" if current_path else bin_dir

    if "CARGO_HOME" not in env and cargo_exe.parent.name == "bin":
        parent = cargo_exe.parent.parent
        if (parent.parent / "rustup").is_dir() or parent.name == "cargo":
            env["CARGO_HOME"] = str(parent)
            if "RUSTUP_HOME" not in env and (parent.parent / "rustup").is_dir():
                env["RUSTUP_HOME"] = str(parent.parent / "rustup")
    return env


def binary_path(paths: RepoPaths, bin_name: str, release: bool = False) -> Path:
    profile = "release" if release else "debug"
    suffix = ".exe" if os.name == "nt" else ""
    return paths.target_dir / profile / f"{bin_name}{suffix}"


def build_core_binaries(paths: RepoPaths, release: bool = False) -> None:
    """Compiles `re-evidence`, `re-inspect`, and `re-codegen` binaries."""
    cargo = find_cargo_executable()
    cmd = [cargo, "build", "--manifest-path", str(paths.manifest_path), "--bins"]
    if release:
        cmd.append("--release")
    run_command(cmd, cwd=paths.root, env=build_rust_env())


def run_rust_tool(
    bin_name: str,
    args: list[str],
    paths: RepoPaths | None = None,
    release: bool = False,
    allow_exit_codes: tuple[int, ...] = (0,),
) -> subprocess.CompletedProcess[str]:
    """Runs one of the compiled Rust tools, building the workspace if needed."""
    repo = paths or get_repo_paths()
    exe = binary_path(repo, bin_name, release=release)
    if not exe.is_file():
        build_core_binaries(repo, release=release)
    if not exe.is_file():
        raise RustBridgeError(f"Expected compiled binary at {exe}")

    return run_command(
        [str(exe), *args],
        cwd=Path.cwd(),
        env=build_rust_env(),
        allow_exit_codes=allow_exit_codes,
    )


def run_rust_tool_json(
    bin_name: str,
    args: list[str],
    paths: RepoPaths | None = None,
    release: bool = False,
    allow_exit_codes: tuple[int, ...] = (0,),
) -> tuple[int, Any]:
    """Runs a Rust tool and parses its JSON stdout."""
    proc = run_rust_tool(
        bin_name,
        args,
        paths=paths,
        release=release,
        allow_exit_codes=allow_exit_codes,
    )
    try:
        parsed = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        raise RustBridgeError(
            f"{bin_name} produced non-JSON output: {exc}\nstdout: {proc.stdout}\nstderr: {proc.stderr}",
            returncode=proc.returncode,
            stdout=proc.stdout,
            stderr=proc.stderr,
        ) from exc
    return proc.returncode, parsed


def run_command(
    cmd: list[str],
    cwd: Path | None = None,
    env: dict[str, str] | None = None,
    allow_exit_codes: tuple[int, ...] = (0,),
) -> subprocess.CompletedProcess[str]:
    proc = subprocess.run(
        cmd,
        cwd=str(cwd) if cwd else None,
        env=env,
        text=True,
        capture_output=True,
        check=False,
    )
    if proc.returncode not in allow_exit_codes:
        raise RustBridgeError(
            f"Command failed (exit {proc.returncode}): {' '.join(cmd)}\n{proc.stderr.strip() or proc.stdout.strip()}",
            returncode=proc.returncode,
            stdout=proc.stdout,
            stderr=proc.stderr,
        )
    return proc
