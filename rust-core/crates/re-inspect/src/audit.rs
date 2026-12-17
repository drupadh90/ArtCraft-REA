//! Parallel Rust source audit verifying zero stubs, telemetry hygiene, and clean-room similarity/asset gates.

use crate::error::InspectError;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Individual hygiene, stub, or clean-room similarity finding inside a Rust crate.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditFinding {
    pub file: String,
    pub line: usize,
    pub kind: String,
    pub snippet: String,
}

/// Configuration for clean-room similarity and asset hash verification.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimilarityAuditConfig {
    /// Original product/company/brand names that must not appear in shipped expression.
    pub target_brands: Vec<String>,
    /// Verbatim strings, banners, help lines, or proprietary error messages extracted from the target.
    pub forbidden_strings: Vec<String>,
    /// Lowercase SHA-256 hex digests of target binaries/assets/icons/shaders that must not be copied.
    pub forbidden_asset_sha256: Vec<String>,
    /// Justified functional interoperability constants (e.g., magic tags, format IDs) explicitly exempted.
    pub allowed_interop_strings: Vec<String>,
}

/// Result of scanning a generated project for copied target strings, brand names, or asset hashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SimilarityAuditReport {
    pub crate_dir: String,
    pub files_scanned: usize,
    pub brands_checked: usize,
    pub strings_checked: usize,
    pub hashes_checked: usize,
    pub clean: bool,
    pub findings: Vec<AuditFinding>,
    pub exempted_interop_hits: Vec<AuditFinding>,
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
    let mut has_descriptor_stub_fn = false;
    let mut descriptor_line = 0usize;
    let mut descriptor_snippet = String::new();
    let mut has_executable_capability_fn = false;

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

        if code.contains("fn ") && code.contains("_descriptor(") && !has_descriptor_stub_fn {
            has_descriptor_stub_fn = true;
            descriptor_line = line_no;
            descriptor_snippet = code.to_string();
        }
        if code.contains("pub fn run_")
            || code.contains("pub fn execute_capability(")
            || code.contains("pub fn dispatch_capability(")
        {
            has_executable_capability_fn = true;
        }
    }

    if has_descriptor_stub_fn && !has_executable_capability_fn {
        findings.push(AuditFinding {
            file: rel,
            line: descriptor_line,
            kind: "descriptor_only_stub".to_string(),
            snippet: descriptor_snippet,
        });
    }

    Ok((line_count, findings))
}

/// Scans a generated project for copied target strings, brand/trademark terms, and forbidden asset hashes.
pub fn similarity_audit_crate(
    crate_dir: impl AsRef<Path>,
    config: &SimilarityAuditConfig,
) -> Result<SimilarityAuditReport, InspectError> {
    let root = crate_dir.as_ref();
    if !root.is_dir() {
        return Err(InspectError::InvalidParameter(format!(
            "crate directory '{}' does not exist",
            root.display()
        )));
    }

    let mut all_files = Vec::new();
    collect_project_files(root, &mut all_files)?;
    all_files.sort();

    let forbidden_hashes: Vec<String> = config
        .forbidden_asset_sha256
        .iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .filter(|h| !h.is_empty())
        .collect();
    let allowed_set: Vec<String> = config
        .allowed_interop_strings
        .iter()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    let per_file: Vec<(Vec<AuditFinding>, Vec<AuditFinding>)> = all_files
        .par_iter()
        .map(|path| scan_similarity_file(root, path, config, &forbidden_hashes, &allowed_set))
        .collect::<Result<Vec<_>, _>>()?;

    let mut findings = Vec::new();
    let mut exempted_interop_hits = Vec::new();
    for (mut f, mut e) in per_file {
        findings.append(&mut f);
        exempted_interop_hits.append(&mut e);
    }

    Ok(SimilarityAuditReport {
        crate_dir: root.to_string_lossy().to_string(),
        files_scanned: all_files.len(),
        brands_checked: config.target_brands.iter().filter(|b| !b.trim().is_empty()).count(),
        strings_checked: config
            .forbidden_strings
            .iter()
            .filter(|s| !s.trim().is_empty())
            .count(),
        hashes_checked: forbidden_hashes.len(),
        clean: findings.is_empty(),
        findings,
        exempted_interop_hits,
    })
}

fn collect_project_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), InspectError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if entry.file_type()?.is_dir() {
            if matches!(name_str.as_ref(), "target" | ".git" | "node_modules" | "__pycache__") {
                continue;
            }
            collect_project_files(&entry.path(), out)?;
        } else {
            out.push(entry.path());
        }
    }
    Ok(())
}

fn scan_similarity_file(
    root: &Path,
    path: &Path,
    config: &SimilarityAuditConfig,
    forbidden_hashes: &[String],
    allowed_set: &[String],
) -> Result<(Vec<AuditFinding>, Vec<AuditFinding>), InspectError> {
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/");

    let raw = fs::read(path)?;
    let mut findings = Vec::new();
    let mut exempted = Vec::new();

    if !forbidden_hashes.is_empty() {
        let digest = format!("{:x}", Sha256::digest(&raw));
        if forbidden_hashes.iter().any(|h| h == &digest) {
            findings.push(AuditFinding {
                file: rel.clone(),
                line: 0,
                kind: "copied_asset_hash".to_string(),
                snippet: digest,
            });
        }
    }

    // Only text files are scanned line-by-line for target strings and brands.
    let Ok(text) = std::str::from_utf8(&raw) else {
        return Ok((findings, exempted));
    };

    for (idx, line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let line_lower = line.to_ascii_lowercase();
        let is_readme_disclaimer = rel.eq_ignore_ascii_case("README.md")
            && line_lower.contains("not affiliated with");

        for brand in &config.target_brands {
            let trimmed = brand.trim();
            if trimmed.is_empty() || is_readme_disclaimer {
                continue;
            }
            if is_exempt_interop(trimmed, allowed_set) {
                continue;
            }
            if line_lower.contains(&trimmed.to_ascii_lowercase()) {
                findings.push(AuditFinding {
                    file: rel.clone(),
                    line: line_no,
                    kind: "target_brand_leak".to_string(),
                    snippet: format!("matched brand '{trimmed}' in: {}", line.trim()),
                });
            }
        }

        for needle in &config.forbidden_strings {
            let trimmed = needle.trim();
            if trimmed.is_empty() {
                continue;
            }
            let matched = if trimmed.len() >= 6 {
                line_lower.contains(&trimmed.to_ascii_lowercase())
            } else {
                line.contains(trimmed)
            };
            if matched {
                if is_exempt_interop(trimmed, allowed_set) {
                    exempted.push(AuditFinding {
                        file: rel.clone(),
                        line: line_no,
                        kind: "exempt_interop_constant".to_string(),
                        snippet: format!("allowed interop '{trimmed}'"),
                    });
                } else {
                    findings.push(AuditFinding {
                        file: rel.clone(),
                        line: line_no,
                        kind: "copied_target_string".to_string(),
                        snippet: format!("matched target string '{trimmed}' in: {}", line.trim()),
                    });
                }
            }
        }
    }

    Ok((findings, exempted))
}

fn is_exempt_interop(candidate: &str, allowed_set: &[String]) -> bool {
    allowed_set.iter().any(|allowed| allowed == candidate)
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
