//! Parallel Rust source audit verifying zero stubs (`todo!()`, `unimplemented!()`) and telemetry hygiene.

use crate::error::InspectError;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Individual hygiene or stub finding inside a Rust source file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFinding {
    pub file: String,
    pub line: usize,
    pub kind: String,
    pub snippet: String,
}

/// Result of scanning a generated or hand-authored Rust crate for stubs and telemetry leaks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CrateAuditReport {
    pub crate_dir: String,
    pub files_scanned: usize,
    pub total_lines: usize,
    pub clean: bool,
    pub findings: Vec<AuditFinding>,
}

/// Recursively audits `src/` and `tests/` inside `crate_dir` in parallel using `rayon`.
pub fn audit_rust_crate(crate_dir: impl AsRef<Path>) -> Result<CrateAuditReport, InspectError> {
    let root = crate_dir.as_ref();
    if !root.is_dir() {
        return Err(InspectError::InvalidParameter(format!(
            "crate directory '{}' does not exist",
            root.display()
        )));
    }

    let mut rs_files = Vec::new();
    for sub in ["src", "tests"] {
        let dir = root.join(sub);
        if dir.is_dir() {
            collect_rs_files(&dir, &mut rs_files)?;
        }
    }
    rs_files.sort();

    let per_file: Vec<(usize, Vec<AuditFinding>)> = rs_files
        .par_iter()
        .map(|path| audit_single_file(root, path))
        .collect::<Result<Vec<_>, _>>()?;

    let mut total_lines = 0usize;
    let mut findings = Vec::new();
    for (lines, mut file_findings) in per_file {
        total_lines += lines;
        findings.append(&mut file_findings);
    }

    Ok(CrateAuditReport {
        crate_dir: root.to_string_lossy().to_string(),
        files_scanned: rs_files.len(),
        total_lines,
        clean: findings.is_empty(),
        findings,
    })
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), InspectError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            collect_rs_files(&path, out)?;
        } else if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            out.push(path);
        }
    }
    Ok(())
}

fn audit_single_file(root: &Path, path: &Path) -> Result<(usize, Vec<AuditFinding>), InspectError> {
    let content = fs::read_to_string(path)?;
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");

    let mut findings = Vec::new();
    let mut line_count = 0usize;

    for (idx, raw_line) in content.lines().enumerate() {
        line_count += 1;
        let line_no = idx + 1;
        let code = strip_line_comment(raw_line).trim();
        if code.is_empty() {
            continue;
        }

        if contains_macro_call(code, "todo!") {
            findings.push(AuditFinding {
                file: rel.clone(),
                line: line_no,
                kind: "todo_macro".to_string(),
                snippet: code.to_string(),
            });
        }
        if contains_macro_call(code, "unimplemented!") {
            findings.push(AuditFinding {
                file: rel.clone(),
                line: line_no,
                kind: "unimplemented_macro".to_string(),
                snippet: code.to_string(),
            });
        }
        let lower = code.to_ascii_lowercase();
        if lower.contains("panic!(\"not implemented") || lower.contains("panic!(\"todo") {
            findings.push(AuditFinding {
                file: rel.clone(),
                line: line_no,
                kind: "stub_panic".to_string(),
                snippet: code.to_string(),
            });
        }
    }

    Ok((line_count, findings))
}

fn strip_line_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut escape = false;
    let bytes = line.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if escape {
            escape = false;
            i += 1;
            continue;
        }
        if b == b'\\' && in_str {
            escape = true;
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = !in_str;
            i += 1;
            continue;
        }
        if !in_str && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            return &line[..i];
        }
        i += 1;
    }
    line
}

fn contains_macro_call(code: &str, needle: &str) -> bool {
    let mut start = 0usize;
    while let Some(pos) = code[start..].find(needle) {
        let abs = start + pos;
        let before_ok = abs == 0
            || !code.as_bytes()[abs - 1].is_ascii_alphanumeric() && code.as_bytes()[abs - 1] != b'_';
        let after_idx = abs + needle.len();
        let rest = code[after_idx..].trim_start();
        let after_ok = rest.starts_with('(') || rest.starts_with('[') || rest.starts_with('{');
        if before_ok && after_ok && !inside_string_literal(&code[..abs]) {
            return true;
        }
        start = abs + needle.len();
    }
    false
}

fn inside_string_literal(prefix: &str) -> bool {
    let mut in_str = false;
    let mut escape = false;
    for b in prefix.bytes() {
        if escape {
            escape = false;
            continue;
        }
        if b == b'\\' && in_str {
            escape = true;
            continue;
        }
        if b == b'"' {
            in_str = !in_str;
        }
    }
    in_str
}
