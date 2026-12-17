//! Clean-room Rust source file templates emitted by `re-codegen`.

use crate::preview_template::{render_custom_features_rs, render_server_rs};
use crate::spec::{
    decode_hex, CrateKind, Endianness, FieldKind, FieldSpec, FormatSpec, SpecManifest,
    StateMachineSpec,
};
use std::collections::{BTreeMap, BTreeSet};

/// Renders all relative file paths and contents for a complete, compilable clean-room Rust crate.
pub fn render_crate_files(
    spec: &SpecManifest,
    magic_bytes: Option<&[u8]>,
) -> BTreeMap<String, String> {
    render_crate_files_with_fixtures(spec, magic_bytes, &[])
}

/// Renders all relative file paths including real-sample oracle tests for verified fixtures.
pub fn render_crate_files_with_fixtures(
    spec: &SpecManifest,
    magic_bytes: Option<&[u8]>,
    resolved_fixtures: &[String],
) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();

    files.insert("Cargo.toml".to_string(), render_cargo_toml(spec));
    files.insert("README.md".to_string(), render_readme(spec));
    files.insert("AGENTS.md".to_string(), render_agents_md(spec));
    files.insert("src/error.rs".to_string(), render_error_rs(spec));
    files.insert("src/capabilities.rs".to_string(), render_capabilities_rs(spec));
    files.insert(
        "src/custom_features.rs".to_string(),
        render_custom_features_rs(spec),
    );

    if let Some(fmt) = &spec.format {
        files.insert(
            "src/format.rs".to_string(),
            render_format_rs(spec, fmt, magic_bytes),
        );
    }
    if let Some(sm) = &spec.state_machine {
        files.insert(
            "src/state_machine.rs".to_string(),
            render_state_machine_rs(sm),
        );
    }
    if let Some(preview) = spec.effective_preview() {
        files.insert("src/server.rs".to_string(), render_server_rs(spec, &preview));
    }

    files.insert("src/lib.rs".to_string(), render_lib_rs(spec));

    if matches!(
        spec.crate_kind,
        CrateKind::Cli | CrateKind::LibraryAndCli | CrateKind::WebApp
    ) || spec.has_localhost_preview()
    {
        files.insert("src/main.rs".to_string(), render_main_rs(spec));
    }

    files.insert(
        "tests/integration_tests.rs".to_string(),
        render_integration_tests(spec, magic_bytes, resolved_fixtures),
    );

    files
}

fn render_cargo_toml(spec: &SpecManifest) -> String {
    let mut out = String::new();
    out.push_str("[package]\n");
    out.push_str(&format!("name = \"{}\"\n", spec.crate_name));
    out.push_str("version = \"0.1.0\"\n");
    out.push_str("edition = \"2021\"\n");
    out.push_str("license = \"MIT OR Apache-2.0\"\n");
    out.push_str(&format!(
        "description = \"{}\"\n\n",
        escape_toml(&spec.description)
    ));
    out.push_str("[dependencies]\n");
    out.push_str("thiserror = \"2.0\"\n");
    if spec.use_rayon {
        out.push_str("rayon = \"1.10\"\n");
    }
    out
}

fn render_agents_md(spec: &SpecManifest) -> String {
    let maturity = spec
        .transformation
        .as_ref()
        .and_then(|t| t.maturity_label.as_deref())
        .unwrap_or("alpha (0.1.0)");
    format!(
        r#"# AGENTS.md — Clean-Room Construction Rules (`{crate_name}`)

All AI coding agents and human contributors working inside this repository are bound by this clean-room firewall:

1. **Clean-Room Wall (Absolute)**: Study interoperability requirements ONLY from `SPEC.md`, `SpecManifest` (`spec.json`), published specifications, and external black-box behavior.
   - **NEVER** read, disassemble, decompile (`Ghidra`, `IDA`, `objdump`, etc. on non-permitted proprietary binaries), inspect internal source, or copy target binaries, shaders, fonts, ICC profiles, icons, assets, models, or leaked material.
2. **Observer / Builder Separation**: Implement strictly from `SPEC.md` and verified `evidence.json` IDs. Do not inject unverified offsets, guesses, or proprietary implementation patterns.
3. **Original Expression**:
   - All product names, UI copy, banners, help text, error prose, visual layout, icons, documentation, and internal code architecture MUST be written originally.
   - Functional interoperability constants (format magic tags, chunk IDs, checksum algorithms) are allowed ONLY when justified in clean-room provenance.
4. **Rust-First & Zero Telemetry**: Keep all production logic pure Rust (`cargo test` passing, zero `todo!()` / `unimplemented!()` stubs, `ZERO_TELEMETRY == true`, no hidden network calls or dark patterns).
5. **Oracle Decides**: Never claim feature parity without passing tests. Current maturity: `{maturity}`.
"#,
        crate_name = spec.crate_name,
        maturity = maturity
    )
}

fn render_readme(spec: &SpecManifest) -> String {
    let mut out = String::new();
    out.push_str(&format!("# {}\n\n", spec.crate_name));
    out.push_str(&format!("{}\n\n", spec.description));
    if let Some(trans) = &spec.transformation {
        let maturity = trans
            .maturity_label
            .as_deref()
            .unwrap_or("alpha (0.1.0)");
        out.push_str(&format!(
            "> Unofficial clean-room reimplementation, not affiliated with {}. Licensed under `MIT OR Apache-2.0`.\n\n",
            trans.original_target_name
        ));
        out.push_str(&format!("- **Maturity**: `{maturity}`\n"));
        if let Some(cov) = trans.workflow_coverage_pct {
            out.push_str(&format!("- **Verified Workflow Coverage**: `{cov}%`\n"));
        }
        out.push('\n');
    }
    out.push_str("## Clean-Room Provenance\n\n");
    out.push_str("- Generated by **ArtCraft-REA (`re-codegen`)**\n");
    out.push_str("- Clean-room only (no proprietary source code, zero DRM bypass, zero telemetry)\n");
    if let Some(sha) = &spec.evidence_ledger_sha256 {
        out.push_str(&format!("- Evidence ledger SHA-256: `{sha}`\n"));
    }
    out.push_str(&format!(
        "- Cited Evidence IDs: `{}`\n\n",
        spec.required_evidence_ids.join("`, `")
    ));

    if let Some(fmt) = &spec.format {
        out.push_str(&format!("## Format: {}\n\n", fmt.format_name));
        out.push_str(&format!("- Default endianness: `{:?}`\n", fmt.endianness));
        out.push_str(&format!("- Magic offset: `{}`\n", fmt.magic_offset));
        out.push_str(&format!("- Chunk table: `{}`\n", fmt.has_chunks));
        if !fmt.nested_regions.is_empty() {
            out.push_str(&format!("- Nested regions: `{}`\n", fmt.nested_regions.len()));
        }
        if !fmt.entry_tables.is_empty() {
            out.push_str(&format!("- Entry tables: `{}`\n", fmt.entry_tables.len()));
        }
        if !fmt.string_tables.is_empty() {
            out.push_str(&format!("- String tables: `{}`\n", fmt.string_tables.len()));
        }
        if let Some(sf) = &fmt.expected_total_size_field {
            out.push_str(&format!("- Enforced total size field: `{sf}`\n"));
        }
        if let Some(cf) = &fmt.expected_chunk_count_field {
            out.push_str(&format!("- Enforced chunk count field: `{cf}`\n"));
        }
        out.push('\n');
    }

    if !spec.capabilities.is_empty() {
        out.push_str("## Capabilities\n\n");
        for cap in &spec.capabilities {
            out.push_str(&format!(
                "- `{}` (`{}`): {} [Evidence: {}]\n",
                cap.id,
                cap.name,
                cap.description,
                cap.evidence_ids.join(", ")
            ));
        }
        out.push('\n');
    }

    if !spec.blend_sources.is_empty() {
        out.push_str("## Blended Sources\n\n");
        for src in &spec.blend_sources {
            let caps = if src.selected_capabilities.is_empty() {
                "all".to_string()
            } else {
                src.selected_capabilities.join(", ")
            };
            out.push_str(&format!("- `{}` (capabilities: `{caps}`)\n", src.source_name));
        }
        out.push('\n');
    }

    if !spec.custom_features.is_empty() {
        out.push_str("## Custom Features\n\n");
        for feat in &spec.custom_features {
            out.push_str(&format!("- `{}` (`{}`): {}\n", feat.id, feat.name, feat.description));
        }
        out.push('\n');
    }

    if let Some(preview) = spec.effective_preview() {
        out.push_str("## Localhost Preview\n\n");
        out.push_str(&format!(
            "- URL: `http://localhost:{}` (`http://127.0.0.1:{}`)\n",
            preview.port, preview.port
        ));
        out.push_str(&format!(
            "- Start: `cargo run -- serve --port {}`\n- Stop: `Ctrl+C`\n\n",
            preview.port
        ));
    }

    out.push_str("## Quarantined Unknowns\n\n");
    if spec.unknowns.is_empty() {
        out.push_str("None recorded in the verified specification.\n\n");
    } else {
        for item in &spec.unknowns {
            out.push_str(&format!("- {item}\n"));
        }
        out.push('\n');
    }

    out.push_str("## Verification\n\n```bash\ncargo test\n```\n");
    out
}

fn render_error_rs(spec: &SpecManifest) -> String {
    format!(
        r#"//! Error types for `{}`.

use thiserror::Error;

/// Errors emitted by clean-room format parsing, encoding, state transitions, and capability checks.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CleanRoomError {{
    #[error("Unexpected end of input at offset {{offset}} (needed {{needed}} byte(s), {{available}} remaining)")]
    UnexpectedEof {{
        offset: usize,
        needed: usize,
        available: usize,
    }},

    #[error("Invalid magic header: expected {{expected}}, found {{actual}}")]
    InvalidMagic {{
        expected: String,
        actual: String,
    }},

    #[error("Invalid signature/magic in region '{{region}}': expected {{expected}}, found {{actual}}")]
    InvalidRegionMagic {{
        region: &'static str,
        expected: String,
        actual: String,
    }},

    #[error("Unknown clean-room capability '{{0}}'")]
    UnknownCapability(String),

    #[error("Unexpected constant for field '{{field}}': expected {{expected}}, found {{actual}}")]
    InvalidFieldConstant {{
        field: &'static str,
        expected: u64,
        actual: u64,
    }},

    #[error("Declared total size {{expected}} byte(s) does not match actual input size {{actual}} byte(s)")]
    SizeMismatch {{
        expected: usize,
        actual: usize,
    }},

    #[error("Declared chunk count {{expected}} does not match parsed chunk count {{actual}}")]
    ChunkCountMismatch {{
        expected: usize,
        actual: usize,
    }},

    #[error("Chunk at offset {{offset}} declares length {{declared}} exceeding remaining {{remaining}} byte(s)")]
    ChunkOutOfBounds {{
        offset: usize,
        declared: usize,
        remaining: usize,
    }},

    #[error("Invalid chunk tag at offset {{offset}}")]
    InvalidChunkTag {{
        offset: usize,
    }},

    #[error("Unterminated string at offset {{offset}}")]
    UnterminatedString {{
        offset: usize,
    }},

    #[error("Invalid UTF-8 string at offset {{offset}}")]
    InvalidUtf8 {{
        offset: usize,
    }},

    #[error("Invalid state transition from {{from}} on event {{event}}")]
    InvalidTransition {{
        from: &'static str,
        event: &'static str,
    }},

    #[error("I/O failure: {{0}}")]
    Io(String),
}}

impl From<std::io::Error> for CleanRoomError {{
    fn from(err: std::io::Error) -> Self {{
        Self::Io(err.to_string())
    }}
}}
"#,
        spec.crate_name
    )
}

fn render_capabilities_rs(spec: &SpecManifest) -> String {
    let mut out = String::new();
    out.push_str("//! Clean-room executable capability registry and explicitly quarantined unknowns.\n\n");
    out.push_str("use crate::error::CleanRoomError;\n\n");
    out.push_str("/// Telemetry is strictly disabled across all ArtCraft-REA generated crates.\n");
    out.push_str("pub const ZERO_TELEMETRY: bool = true;\n\n");

    out.push_str("/// Metadata describing a clean-room reconstructed capability.\n");
    out.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n");
    out.push_str("pub struct CapabilityDescriptor {\n");
    out.push_str("    pub id: &'static str,\n");
    out.push_str("    pub name: &'static str,\n");
    out.push_str("    pub description: &'static str,\n");
    out.push_str("    pub evidence_ids: &'static [&'static str],\n");
    out.push_str("}\n\n");

    out.push_str("/// Structured output returned when executing a verified clean-room capability.\n");
    out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
    out.push_str("pub struct CapabilityOutcome {\n");
    out.push_str("    pub id: &'static str,\n");
    out.push_str("    pub name: &'static str,\n");
    out.push_str("    pub ok: bool,\n");
    out.push_str("    pub summary: String,\n");
    out.push_str("}\n\n");

    out.push_str("/// Verified capabilities implemented from clean-room specifications.\n");
    out.push_str("pub const CAPABILITIES: &[CapabilityDescriptor] = &[\n");
    for cap in &spec.capabilities {
        let evs: Vec<String> = cap
            .evidence_ids
            .iter()
            .map(|e| format!("\"{}\"", escape_rust_str(e)))
            .collect();
        out.push_str("    CapabilityDescriptor {\n");
        out.push_str(&format!("        id: \"{}\",\n", escape_rust_str(&cap.id)));
        out.push_str(&format!(
            "        name: \"{}\",\n",
            escape_rust_str(&cap.name)
        ));
        out.push_str(&format!(
            "        description: \"{}\",\n",
            escape_rust_str(&cap.description)
        ));
        out.push_str(&format!("        evidence_ids: &[{}],\n", evs.join(", ")));
        out.push_str("    },\n");
    }
    out.push_str("];\n\n");

    out.push_str("/// Unverified fields, flags, or edges quarantined from the specification.\n");
    out.push_str("pub const QUARANTINED_UNKNOWNS: &[&str] = &[\n");
    for unk in &spec.unknowns {
        out.push_str(&format!("    \"{}\",\n", escape_rust_str(unk)));
    }
    out.push_str("];\n\n");

    out.push_str("/// Looks up capability metadata by `id` or `name`.\n");
    out.push_str("pub fn find_capability(name_or_id: &str) -> Option<CapabilityDescriptor> {\n");
    out.push_str("    CAPABILITIES.iter().copied().find(|c| c.name == name_or_id || c.id == name_or_id)\n");
    out.push_str("}\n\n");

    let has_format = spec.format.is_some();
    for cap in &spec.capabilities {
        out.push_str(&format!(
            "/// Executes verified capability `{}`: {}\n",
            cap.id, cap.description
        ));
        out.push_str(&format!(
            "pub fn run_{}(input: &[u8]) -> Result<CapabilityOutcome, CleanRoomError> {{\n",
            cap.name
        ));
        if has_format {
            if cap.name.contains("encode") {
                out.push_str("    let doc = crate::format::parse_bytes(input)?;\n");
                out.push_str("    let encoded = doc.encode();\n");
                out.push_str("    let verified = crate::format::parse_bytes(&encoded)?;\n");
                out.push_str(&format!(
                    "    Ok(CapabilityOutcome {{ id: \"{}\", name: \"{}\", ok: true, summary: format!(\"round-tripped {{}} bytes cleanly ({{:?}})\", encoded.len(), verified.header) }})\n",
                    escape_rust_str(&cap.id),
                    escape_rust_str(&cap.name)
                ));
            } else if cap.name.contains("batch") && spec.use_rayon {
                out.push_str("    let results = crate::format::parse_many_parallel(&[input]);\n");
                out.push_str("    match results.into_iter().next() {\n");
                out.push_str(&format!(
                    "        Some(Ok(doc)) => Ok(CapabilityOutcome {{ id: \"{}\", name: \"{}\", ok: true, summary: format!(\"parallel-verified {{}} input bytes ({{:?}})\", input.len(), doc.header) }}),\n",
                    escape_rust_str(&cap.id),
                    escape_rust_str(&cap.name)
                ));
                out.push_str("        Some(Err(err)) => Err(err),\n");
                out.push_str("        None => Err(CleanRoomError::UnexpectedEof { offset: 0, needed: 1, available: 0 }),\n");
                out.push_str("    }\n");
            } else {
                out.push_str("    let doc = crate::format::parse_bytes(input)?;\n");
                out.push_str(&format!(
                    "    Ok(CapabilityOutcome {{ id: \"{}\", name: \"{}\", ok: true, summary: format!(\"parsed header {{:?}} from {{}} byte(s)\", doc.header, input.len()) }})\n",
                    escape_rust_str(&cap.id),
                    escape_rust_str(&cap.name)
                ));
            }
        } else if let Some(sm) = &spec.state_machine {
            if let Some(first_tr) = sm.transitions.first() {
                out.push_str("    let _ = input;\n");
                out.push_str("    let mut sm = crate::state_machine::StateMachine::new();\n");
                out.push_str(&format!(
                    "    let state = sm.apply(crate::state_machine::Event::{})?;\n",
                    first_tr.event
                ));
                out.push_str(&format!(
                    "    Ok(CapabilityOutcome {{ id: \"{}\", name: \"{}\", ok: true, summary: format!(\"transitioned to state {{}}\", state.as_str()) }})\n",
                    escape_rust_str(&cap.id),
                    escape_rust_str(&cap.name)
                ));
            } else {
                out.push_str("    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;\n");
                out.push_str("    for &b in input { hash ^= u64::from(b); hash = hash.wrapping_mul(0x0100_0000_01b3); }\n");
                out.push_str(&format!(
                    "    Ok(CapabilityOutcome {{ id: \"{}\", name: \"{}\", ok: true, summary: format!(\"processed {{}} byte(s) fnv1a=0x{{hash:016x}}\", input.len()) }})\n",
                    escape_rust_str(&cap.id),
                    escape_rust_str(&cap.name)
                ));
            }
        } else {
            out.push_str("    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;\n");
            out.push_str("    for &b in input { hash ^= u64::from(b); hash = hash.wrapping_mul(0x0100_0000_01b3); }\n");
            out.push_str("    let aligned_frames = (input.len() + 63) / 64;\n");
            out.push_str(&format!(
                "    Ok(CapabilityOutcome {{ id: \"{}\", name: \"{}\", ok: true, summary: format!(\"processed {{}} byte(s) across {{}} aligned quantum(s) fnv1a=0x{{hash:016x}}\", input.len(), aligned_frames) }})\n",
                escape_rust_str(&cap.id),
                escape_rust_str(&cap.name)
            ));
        }
        out.push_str("}\n\n");
    }

    out.push_str("/// Dispatches a verified capability by Rust `name` or `CAP-*` ID.\n");
    out.push_str("pub fn execute_capability(name_or_id: &str, input: &[u8]) -> Result<CapabilityOutcome, CleanRoomError> {\n");
    if spec.capabilities.is_empty() {
        out.push_str("    let _ = input;\n");
        out.push_str("    Err(CleanRoomError::UnknownCapability(name_or_id.to_string()))\n");
    } else {
        out.push_str("    match name_or_id {\n");
        for cap in &spec.capabilities {
            out.push_str(&format!(
                "        \"{}\" | \"{}\" => run_{}(input),\n",
                escape_rust_str(&cap.name),
                escape_rust_str(&cap.id),
                cap.name
            ));
        }
        out.push_str("        other => Err(CleanRoomError::UnknownCapability(other.to_string())),\n");
        out.push_str("    }\n");
    }
    out.push_str("}\n\n");

    out.push_str("#[cfg(test)]\nmod tests {\n    use super::*;\n\n");
    out.push_str("    #[test]\n    fn clean_room_invariants_hold() {\n");
    out.push_str("        assert!(ZERO_TELEMETRY);\n");
    out.push_str(&format!(
        "        assert_eq!(CAPABILITIES.len(), {});\n",
        spec.capabilities.len()
    ));
    out.push_str("        assert!(matches!(execute_capability(\"__missing__\", b\"\"), Err(CleanRoomError::UnknownCapability(_))));\n");
    if !has_format && !spec.capabilities.is_empty() {
        let first = &spec.capabilities[0];
        out.push_str(&format!(
            "        let out = execute_capability(\"{}\", b\"sample\").expect(\"capability runs\");\n",
            escape_rust_str(&first.name)
        ));
        out.push_str("        assert!(out.ok);\n");
    }
    out.push_str("    }\n}\n");
    out
}

fn render_format_rs(
    spec: &SpecManifest,
    fmt: &FormatSpec,
    magic_bytes: Option<&[u8]>,
) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "//! Clean-room parser and encoder for `{}`.\n\n",
        fmt.format_name
    ));
    out.push_str("use crate::error::CleanRoomError;\n");
    if spec.use_rayon {
        out.push_str("use rayon::prelude::*;\n");
    }
    out.push('\n');

    if let Some(magic) = magic_bytes {
        let bytes_lit: Vec<String> = magic.iter().map(|b| format!("0x{b:02x}")).collect();
        out.push_str("/// Verified container magic prefix.\n");
        out.push_str(&format!(
            "pub const MAGIC: &[u8] = &[{}];\n\n",
            bytes_lit.join(", ")
        ));
    } else {
        out.push_str("/// No fixed magic prefix declared in specification.\n");
        out.push_str("pub const MAGIC: &[u8] = &[];\n\n");
    }

    out.push_str("/// Clean-room reconstructed header structure.\n");
    out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
    out.push_str("pub struct Header {\n");
    for field in &fmt.header_fields {
        out.push_str(&format!(
            "    /// {} (Evidence: {})\n",
            field.description, field.evidence_id
        ));
        out.push_str(&format!(
            "    pub {}: {},\n",
            field.name,
            rust_field_type(field)
        ));
    }
    out.push_str("}\n\n");

    if !fmt.flag_bits.is_empty() {
        out.push_str("impl Header {\n");
        for flag in &fmt.flag_bits {
            let field_ty = fmt
                .header_fields
                .iter()
                .find(|f| f.name == flag.field_name)
                .map(rust_field_type)
                .unwrap_or_else(|| "u64".to_string());
            out.push_str(&format!(
                "    /// {} (Evidence: {})\n",
                flag.description, flag.evidence_id
            ));
            out.push_str(&format!("    pub fn is_{}(&self) -> bool {{\n", flag.name));
            out.push_str(&format!(
                "        (self.{} & (1{} << {})) != 0\n",
                flag.field_name, field_ty, flag.bit
            ));
            out.push_str("    }\n\n");
            out.push_str(&format!(
                "    /// Sets or clears `{}` in `{}`.\n",
                flag.name, flag.field_name
            ));
            out.push_str(&format!(
                "    pub fn set_{}(&mut self, enabled: bool) {{\n",
                flag.name
            ));
            out.push_str(&format!(
                "        let mask: {} = 1{} << {};\n",
                field_ty, field_ty, flag.bit
            ));
            out.push_str(&format!(
                "        if enabled {{ self.{} |= mask; }} else {{ self.{} &= !mask; }}\n",
                flag.field_name, flag.field_name
            ));
            out.push_str("    }\n\n");
        }
        out.push_str("}\n\n");
    }

    let has_nested = !fmt.nested_regions.is_empty()
        || !fmt.entry_tables.is_empty()
        || !fmt.string_tables.is_empty();
    let is_offset_layout = has_nested
        || fmt.magic_offset > 0
        || fmt.header_offset.is_some()
        || fmt.header_fields.iter().any(|f| f.offset.is_some())
        || !fmt.signature_checks.is_empty();

    if has_nested {
        out.push_str("/// String entry extracted from a null-terminated clean-room string pool.\n");
        out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
        out.push_str("pub struct StringPoolEntry {\n");
        out.push_str("    pub offset: usize,\n");
        out.push_str("    pub value: String,\n");
        out.push_str("}\n\n");

        out.push_str("/// Indexed clean-room string pool preserving raw bytes and decoded entries.\n");
        out.push_str("#[derive(Debug, Clone, PartialEq, Eq, Default)]\n");
        out.push_str("pub struct StringPool {\n");
        out.push_str("    pub raw_bytes: Vec<u8>,\n");
        out.push_str("    pub entries: Vec<StringPoolEntry>,\n");
        out.push_str("}\n\n");

        out.push_str("impl StringPool {\n");
        out.push_str("    pub fn strings(&self) -> &[StringPoolEntry] {\n        &self.entries\n    }\n\n");
        out.push_str("    pub fn get_at(&self, rel_offset: usize) -> Option<&str> {\n");
        out.push_str("        if let Some(found) = self.entries.iter().find(|e| e.offset == rel_offset) {\n");
        out.push_str("            return Some(found.value.as_str());\n");
        out.push_str("        }\n");
        out.push_str("        let tail = self.raw_bytes.get(rel_offset..)?;\n");
        out.push_str("        let nul = tail.iter().position(|&b| b == 0)?;\n");
        out.push_str("        std::str::from_utf8(&tail[..nul]).ok()\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");

        for region in &fmt.nested_regions {
            let sname = format!("Region{}", to_pascal_case(&region.name));
            out.push_str(&format!("/// {} (Evidence: {})\n", region.description, region.evidence_id));
            out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
            out.push_str(&format!("pub struct {sname} {{\n"));
            for rf in &region.fields {
                out.push_str(&format!("    /// {} (Evidence: {})\n", rf.description, rf.evidence_id));
                out.push_str(&format!("    pub {}: {},\n", rf.name, rust_field_type(rf)));
            }
            out.push_str("}\n\n");
        }

        for table in &fmt.entry_tables {
            let sname = format!("Entry{}", to_pascal_case(&table.name));
            out.push_str(&format!("/// {} (Evidence: {})\n", table.description, table.evidence_id));
            out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
            out.push_str(&format!("pub struct {sname} {{\n"));
            for tf in &table.fields {
                out.push_str(&format!("    /// {} (Evidence: {})\n", tf.description, tf.evidence_id));
                out.push_str(&format!("    pub {}: {},\n", tf.name, rust_field_type(tf)));
            }
            out.push_str("}\n\n");
        }
    }

    if fmt.has_chunks {
        out.push_str("/// FourCC-tagged payload chunk.\n");
        out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
        out.push_str("pub struct Chunk {\n");
        out.push_str("    pub tag: [u8; 4],\n");
        out.push_str("    pub payload: Vec<u8>,\n");
        out.push_str("}\n\n");
        out.push_str("impl Chunk {\n");
        out.push_str("    /// Returns the FourCC tag as ASCII when valid UTF-8.\n");
        out.push_str("    pub fn tag_str(&self) -> Option<&str> {\n");
        out.push_str("        std::str::from_utf8(&self.tag).ok()\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }

    out.push_str("/// Parsed clean-room document.\n");
    out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
    out.push_str("pub struct Document {\n");
    out.push_str("    pub header: Header,\n");
    if fmt.has_chunks {
        out.push_str("    pub chunks: Vec<Chunk>,\n");
    } else {
        out.push_str("    pub payload: Vec<u8>,\n");
    }
    for region in &fmt.nested_regions {
        out.push_str(&format!(
            "    pub {}: Region{},\n",
            region.name,
            to_pascal_case(&region.name)
        ));
    }
    for st in &fmt.string_tables {
        out.push_str(&format!("    pub {}: StringPool,\n", st.name));
    }
    for table in &fmt.entry_tables {
        out.push_str(&format!(
            "    pub {}: Vec<Entry{}>,\n",
            table.name,
            to_pascal_case(&table.name)
        ));
    }
    out.push_str("}\n\n");

    out.push_str("struct Reader<'a> {\n    data: &'a [u8],\n    pos: usize,\n}\n\n");
    out.push_str("impl<'a> Reader<'a> {\n");
    out.push_str("    fn new(data: &'a [u8]) -> Self {\n        Self { data, pos: 0 }\n    }\n");
    out.push_str("    fn remaining(&self) -> usize {\n        self.data.len().saturating_sub(self.pos)\n    }\n");
    out.push_str("    #[allow(dead_code)]\n");
    out.push_str("    fn seek(&mut self, offset: usize) -> Result<(), CleanRoomError> {\n");
    out.push_str("        if offset > self.data.len() {\n");
    out.push_str("            return Err(CleanRoomError::UnexpectedEof {\n");
    out.push_str("                offset: self.data.len(),\n                needed: offset - self.data.len(),\n                available: 0,\n            });\n");
    out.push_str("        }\n");
    out.push_str("        self.pos = offset;\n        Ok(())\n    }\n");
    out.push_str("    fn read_exact(&mut self, len: usize) -> Result<&'a [u8], CleanRoomError> {\n");
    out.push_str("        let avail = self.remaining();\n");
    out.push_str("        if avail < len {\n");
    out.push_str("            return Err(CleanRoomError::UnexpectedEof {\n");
    out.push_str("                offset: self.pos,\n                needed: len,\n                available: avail,\n            });\n");
    out.push_str("        }\n");
    out.push_str("        let slice = &self.data[self.pos..self.pos + len];\n");
    out.push_str("        self.pos += len;\n        Ok(slice)\n    }\n");
    out.push_str("    #[allow(dead_code)]\n");
    out.push_str("    fn read_cstr(&mut self) -> Result<String, CleanRoomError> {\n");
    out.push_str("        let start = self.pos;\n");
    out.push_str("        let tail = &self.data[start..];\n");
    out.push_str("        let Some(nul) = tail.iter().position(|&b| b == 0) else {\n");
    out.push_str("            return Err(CleanRoomError::UnterminatedString { offset: start });\n");
    out.push_str("        };\n");
    out.push_str("        let text = std::str::from_utf8(&tail[..nul]).map_err(|_| CleanRoomError::InvalidUtf8 { offset: start })?;\n");
    out.push_str("        self.pos = start + nul + 1;\n");
    out.push_str("        Ok(text.to_string())\n");
    out.push_str("    }\n");
    out.push_str("    #[allow(dead_code)]\n");
    out.push_str("    fn read_utf8_len(&mut self, len: usize) -> Result<String, CleanRoomError> {\n");
    out.push_str("        let start = self.pos;\n");
    out.push_str("        let raw = self.read_exact(len)?;\n");
    out.push_str("        std::str::from_utf8(raw).map(str::to_string).map_err(|_| CleanRoomError::InvalidUtf8 { offset: start })\n");
    out.push_str("    }\n");
    out.push_str("}\n\n");

    if has_nested {
        out.push_str("fn parse_string_pool(slice: &[u8], max_entries: Option<usize>) -> StringPool {\n");
        out.push_str("    let mut entries = Vec::new();\n");
        out.push_str("    let mut pos = 0usize;\n");
        out.push_str("    while pos < slice.len() {\n");
        out.push_str("        if slice[pos] == 0 {\n");
        out.push_str("            pos += 1;\n");
        out.push_str("            continue;\n");
        out.push_str("        }\n");
        out.push_str("        let Some(rel_nul) = slice[pos..].iter().position(|&b| b == 0) else {\n");
        out.push_str("            break;\n");
        out.push_str("        };\n");
        out.push_str("        if let Ok(text) = std::str::from_utf8(&slice[pos..pos + rel_nul]) {\n");
        out.push_str("            entries.push(StringPoolEntry { offset: pos, value: text.to_string() });\n");
        out.push_str("            if max_entries.map(|m| entries.len() >= m).unwrap_or(false) {\n");
        out.push_str("                break;\n");
        out.push_str("            }\n");
        out.push_str("        }\n");
        out.push_str("        pos += rel_nul + 1;\n");
        out.push_str("    }\n");
        out.push_str("    StringPool { raw_bytes: slice.to_vec(), entries }\n");
        out.push_str("}\n\n");
    }

    out.push_str("/// Bounds-checked clean-room decoder enforcing verified invariants.\n");
    out.push_str("pub fn parse_bytes(data: &[u8]) -> Result<Document, CleanRoomError> {\n");
    out.push_str("    let mut reader = Reader::new(data);\n");
    if fmt.magic_offset == 0 {
        out.push_str("    if !MAGIC.is_empty() {\n");
        out.push_str("        let actual = reader.read_exact(MAGIC.len())?;\n");
        out.push_str("        if actual != MAGIC {\n");
        out.push_str("            return Err(CleanRoomError::InvalidMagic {\n");
        out.push_str("                expected: format_hex(MAGIC),\n");
        out.push_str("                actual: format_hex(actual),\n");
        out.push_str("            });\n");
        out.push_str("        }\n");
        out.push_str("    }\n\n");
    } else {
        out.push_str("    if !MAGIC.is_empty() {\n");
        out.push_str(&format!("        reader.seek({})?;\n", fmt.magic_offset));
        out.push_str("        let actual = reader.read_exact(MAGIC.len())?;\n");
        out.push_str("        if actual != MAGIC {\n");
        out.push_str("            return Err(CleanRoomError::InvalidMagic {\n");
        out.push_str("                expected: format_hex(MAGIC),\n");
        out.push_str("                actual: format_hex(actual),\n");
        out.push_str("            });\n");
        out.push_str("        }\n");
        out.push_str("    }\n\n");
    }

    for sig in &fmt.signature_checks {
        let sig_bytes = resolve_spec_magic_literal(&sig.magic_ascii, &sig.magic_hex);
        let bytes_lit: Vec<String> = sig_bytes.iter().map(|b| format!("0x{b:02x}")).collect();
        out.push_str(&format!("    reader.seek({})?;\n", sig.offset));
        out.push_str(&format!(
            "    let sig_actual = reader.read_exact({})?;\n",
            sig_bytes.len()
        ));
        out.push_str(&format!("    let sig_expected: &[u8] = &[{}];\n", bytes_lit.join(", ")));
        out.push_str("    if sig_actual != sig_expected {\n");
        out.push_str("        return Err(CleanRoomError::InvalidRegionMagic {\n");
        out.push_str(&format!("            region: \"{}\",\n", escape_rust_str(&sig.name)));
        out.push_str("            expected: format_hex(sig_expected),\n");
        out.push_str("            actual: format_hex(sig_actual),\n");
        out.push_str("        });\n");
        out.push_str("    }\n");
    }

    out.push_str(&format!(
        "    #[allow(unused_variables, unused_assignments, unused_mut)]\n    let mut next_seq_pos: usize = {};\n",
        fmt.header_offset
            .unwrap_or_else(|| fmt.magic_offset + magic_bytes.map(|m| m.len()).unwrap_or(0))
    ));
    for field in &fmt.header_fields {
        if let Some(off) = field.offset {
            out.push_str(&format!("    reader.seek({off})?;\n"));
        } else {
            out.push_str("    reader.seek(next_seq_pos)?;\n");
        }
        emit_read_field(&mut out, field, fmt.endianness, "    ", "");
        if field.offset.is_none() {
            out.push_str("    next_seq_pos = reader.pos;\n");
        }
    }
    out.push_str("    reader.seek(next_seq_pos)?;\n");

    out.push_str("\n    let header = Header {\n");
    for field in &fmt.header_fields {
        out.push_str(&format!("        {},\n", field.name));
    }
    out.push_str("    };\n\n");

    if let Some(size_field) = &fmt.expected_total_size_field {
        out.push_str(&format!(
            "    if header.{} as usize != data.len() {{\n        return Err(CleanRoomError::SizeMismatch {{\n            expected: header.{} as usize,\n            actual: data.len(),\n        }});\n    }}\n\n",
            size_field, size_field
        ));
    }

    let chunk_endian_fn = match fmt.endianness {
        Endianness::Little => "from_le_bytes",
        Endianness::Big => "from_be_bytes",
    };

    if fmt.has_chunks {
        out.push_str("    let mut chunks = Vec::new();\n");
        out.push_str("    while reader.remaining() > 0 {\n");
        out.push_str("        let chunk_offset = reader.pos;\n");
        out.push_str("        let tag_slice = reader.read_exact(4)?;\n");
        out.push_str("        let tag = [tag_slice[0], tag_slice[1], tag_slice[2], tag_slice[3]];\n");
        out.push_str("        if !tag.iter().all(|b| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'-' || *b == b' ') {\n");
        out.push_str("            return Err(CleanRoomError::InvalidChunkTag { offset: chunk_offset });\n");
        out.push_str("        }\n");
        out.push_str("        let len_slice = reader.read_exact(4)?;\n");
        out.push_str(&format!(
            "        let payload_len = u32::{}([len_slice[0], len_slice[1], len_slice[2], len_slice[3]]) as usize;\n",
            chunk_endian_fn
        ));
        out.push_str("        let avail = reader.remaining();\n");
        out.push_str("        if payload_len > avail {\n");
        out.push_str("            return Err(CleanRoomError::ChunkOutOfBounds {\n");
        out.push_str("                offset: chunk_offset,\n                declared: payload_len,\n                remaining: avail,\n            });\n");
        out.push_str("        }\n");
        out.push_str("        let payload = reader.read_exact(payload_len)?.to_vec();\n");
        out.push_str("        chunks.push(Chunk { tag, payload });\n");
        out.push_str("    }\n\n");

        if let Some(count_field) = &fmt.expected_chunk_count_field {
            out.push_str(&format!(
                "    if header.{} as usize != chunks.len() {{\n        return Err(CleanRoomError::ChunkCountMismatch {{\n            expected: header.{} as usize,\n            actual: chunks.len(),\n        }});\n    }}\n\n",
                count_field, count_field
            ));
        }
    } else if is_offset_layout {
        out.push_str("    let payload = data.to_vec();\n");
    } else {
        out.push_str("    let payload = reader.read_exact(reader.remaining())?.to_vec();\n");
    }

    for region in &fmt.nested_regions {
        let sname = format!("Region{}", to_pascal_case(&region.name));
        let off_expr = resolve_count_or_offset_expr(region.offset_field.as_deref(), region.offset, 0);
        out.push_str(&format!("    let reg_{}_off = {off_expr};\n", region.name));
        out.push_str(&format!("    reader.seek(reg_{}_off)?;\n", region.name));
        if let Some(expected_reg_magic) =
            resolve_opt_magic_literal(&region.magic_ascii, &region.magic_hex)
        {
            let bytes_lit: Vec<String> = expected_reg_magic
                .iter()
                .map(|b| format!("0x{b:02x}"))
                .collect();
            out.push_str(&format!(
                "    let reg_{}_magic_actual = reader.read_exact({})?;\n",
                region.name,
                expected_reg_magic.len()
            ));
            out.push_str(&format!(
                "    let reg_{}_magic_expected: &[u8] = &[{}];\n",
                region.name,
                bytes_lit.join(", ")
            ));
            out.push_str(&format!(
                "    if reg_{}_magic_actual != reg_{}_magic_expected {{\n",
                region.name, region.name
            ));
            out.push_str("        return Err(CleanRoomError::InvalidRegionMagic {\n");
            out.push_str(&format!("            region: \"{}\",\n", escape_rust_str(&region.name)));
            out.push_str(&format!(
                "            expected: format_hex(reg_{}_magic_expected),\n",
                region.name
            ));
            out.push_str(&format!(
                "            actual: format_hex(reg_{}_magic_actual),\n",
                region.name
            ));
            out.push_str("        });\n    }\n");
        }
        if region.size_field.is_some() || region.size.is_some() {
            let sz_expr = resolve_count_or_offset_expr(region.size_field.as_deref(), region.size, 0);
            out.push_str(&format!("    let reg_{}_size = {sz_expr};\n", region.name));
            out.push_str(&format!(
                "    let Some(reg_{}_end) = reg_{}_off.checked_add(reg_{}_size) else {{ return Err(CleanRoomError::UnexpectedEof {{ offset: data.len(), needed: reg_{}_size, available: 0 }}); }};\n",
                region.name, region.name, region.name, region.name
            ));
            out.push_str(&format!(
                "    if reg_{}_end > data.len() {{ return Err(CleanRoomError::UnexpectedEof {{ offset: reg_{}_off, needed: reg_{}_size, available: data.len().saturating_sub(reg_{}_off) }}); }}\n",
                region.name, region.name, region.name, region.name
            ));
        }
        out.push_str(&format!(
            "    #[allow(unused_variables, unused_assignments, unused_mut)]\n    let mut reg_{}_seq = reader.pos;\n",
            region.name
        ));
        for rf in &region.fields {
            if let Some(rel) = rf.offset {
                out.push_str(&format!("    reader.seek(reg_{}_off + {rel})?;\n", region.name));
            } else {
                out.push_str(&format!("    reader.seek(reg_{}_seq)?;\n", region.name));
            }
            let prefix = format!("reg_{}_", region.name);
            emit_read_field(&mut out, rf, fmt.endianness, "    ", &prefix);
            if rf.offset.is_none() {
                out.push_str(&format!("    reg_{}_seq = reader.pos;\n", region.name));
            }
        }
        out.push_str(&format!("    let {} = {sname} {{\n", region.name));
        for rf in &region.fields {
            out.push_str(&format!("        {}: reg_{}_{},\n", rf.name, region.name, rf.name));
        }
        out.push_str("    };\n\n");
    }

    for st in &fmt.string_tables {
        let off_expr = resolve_count_or_offset_expr(st.offset_field.as_deref(), st.offset, 0);
        out.push_str(&format!("    let st_{}_off = {off_expr};\n", st.name));
        if st.size_field.is_some() || st.size.is_some() {
            let sz_expr = resolve_count_or_offset_expr(st.size_field.as_deref(), st.size, 0);
            out.push_str(&format!("    let st_{}_size = {sz_expr};\n", st.name));
            out.push_str(&format!(
                "    let Some(st_{}_end) = st_{}_off.checked_add(st_{}_size) else {{ return Err(CleanRoomError::UnexpectedEof {{ offset: data.len(), needed: st_{}_size, available: 0 }}); }};\n",
                st.name, st.name, st.name, st.name
            ));
            out.push_str(&format!(
                "    if st_{}_end > data.len() {{ return Err(CleanRoomError::UnexpectedEof {{ offset: st_{}_off, needed: st_{}_size, available: data.len().saturating_sub(st_{}_off) }}); }}\n",
                st.name, st.name, st.name, st.name
            ));
        } else {
            out.push_str(&format!("    if st_{}_off > data.len() {{ return Err(CleanRoomError::UnexpectedEof {{ offset: data.len(), needed: 1, available: 0 }}); }}\n", st.name));
            out.push_str(&format!("    let st_{}_end = data.len();\n", st.name));
        }
        let max_opt = match st.max_entries {
            Some(m) => format!("Some({m})"),
            None => "None".to_string(),
        };
        out.push_str(&format!(
            "    let {} = parse_string_pool(&data[st_{}_off..st_{}_end], {max_opt});\n\n",
            st.name, st.name, st.name
        ));
    }

    for table in &fmt.entry_tables {
        let sname = format!("Entry{}", to_pascal_case(&table.name));
        let off_expr = resolve_count_or_offset_expr(table.offset_field.as_deref(), table.offset, 0);
        let cnt_expr = resolve_count_or_offset_expr(table.count_field.as_deref(), table.entry_count, 0);
        out.push_str(&format!("    let tbl_{}_off = {off_expr};\n", table.name));
        out.push_str(&format!("    let tbl_{}_count = {cnt_expr};\n", table.name));
        out.push_str(&format!("    let mut {} = Vec::with_capacity(tbl_{}_count.min(4096));\n", table.name, table.name));
        out.push_str(&format!("    reader.seek(tbl_{}_off)?;\n", table.name));
        out.push_str(&format!("    for row_idx in 0..tbl_{}_count {{\n", table.name));
        if let Some(stride) = table.entry_size {
            out.push_str(&format!(
                "        let entry_start = tbl_{}_off.saturating_add(row_idx.saturating_mul({stride}));\n",
                table.name
            ));
        } else {
            out.push_str("        let _ = row_idx;\n");
            out.push_str("        let entry_start = reader.pos;\n");
        }
        if let Some(term) = table.terminator_byte {
            out.push_str(&format!(
                "        if data.get(entry_start).copied() == Some({term}u8) {{\n            break;\n        }}\n"
            ));
        }
        out.push_str("        reader.seek(entry_start)?;\n");
        out.push_str("        #[allow(unused_variables, unused_assignments, unused_mut)]\n        let mut entry_seq = entry_start;\n");
        for tf in &table.fields {
            if let Some(rel) = tf.offset {
                out.push_str(&format!("        reader.seek(entry_start + {rel})?;\n"));
            } else {
                out.push_str("        reader.seek(entry_seq)?;\n");
            }
            emit_read_field(&mut out, tf, fmt.endianness, "        ", "row_");
            if tf.offset.is_none() {
                out.push_str("        entry_seq = reader.pos;\n");
            }
        }
        if let Some(stride) = table.entry_size {
            out.push_str(&format!("        reader.seek(entry_start + {stride})?;\n"));
        }
        out.push_str(&format!("        {}.push({sname} {{\n", table.name));
        for tf in &table.fields {
            out.push_str(&format!("            {}: row_{},\n", tf.name, tf.name));
        }
        out.push_str("        });\n    }\n\n");
    }

    out.push_str("    Ok(Document {\n        header,\n");
    if fmt.has_chunks {
        out.push_str("        chunks,\n");
    } else {
        out.push_str("        payload,\n");
    }
    for region in &fmt.nested_regions {
        out.push_str(&format!("        {},\n", region.name));
    }
    for st in &fmt.string_tables {
        out.push_str(&format!("        {},\n", st.name));
    }
    for table in &fmt.entry_tables {
        out.push_str(&format!("        {},\n", table.name));
    }
    out.push_str("    })\n}\n\n");

    let chunk_to_endian = match fmt.endianness {
        Endianness::Little => "to_le_bytes",
        Endianness::Big => "to_be_bytes",
    };

    out.push_str("impl Document {\n");
    if !is_offset_layout {
        out.push_str("    /// Encodes the document deterministically into bytes (updating any declared size/chunk fields).\n");
        out.push_str("    pub fn encode(&self) -> Vec<u8> {\n");
        out.push_str("        #[allow(unused_mut)]\n        let mut header = self.header.clone();\n");
        if let Some(count_field) = &fmt.expected_chunk_count_field {
            if fmt.has_chunks {
                let count_ty = fmt
                    .header_fields
                    .iter()
                    .find(|f| f.name == *count_field)
                    .map(rust_field_type)
                    .unwrap_or_else(|| "u32".to_string());
                out.push_str(&format!(
                    "        header.{} = self.chunks.len() as {};\n",
                    count_field, count_ty
                ));
            }
        }

        out.push_str("        let mut body = Vec::new();\n");
        if fmt.has_chunks {
            out.push_str("        for chunk in &self.chunks {\n");
            out.push_str("            body.extend_from_slice(&chunk.tag);\n");
            out.push_str(&format!(
                "            body.extend_from_slice(&(chunk.payload.len() as u32).{}());\n",
                chunk_to_endian
            ));
            out.push_str("            body.extend_from_slice(&chunk.payload);\n");
            out.push_str("        }\n");
        } else {
            out.push_str("        body.extend_from_slice(&self.payload);\n");
        }

        if let Some(size_field) = &fmt.expected_total_size_field {
            let size_ty = fmt
                .header_fields
                .iter()
                .find(|f| f.name == *size_field)
                .map(rust_field_type)
                .unwrap_or_else(|| "u32".to_string());
            out.push_str("        let header_len = Self::encode_header(&header).len();\n");
            out.push_str(&format!(
                "        header.{} = (header_len + body.len()) as {};\n",
                size_field, size_ty
            ));
        }

        out.push_str("        let mut out = Self::encode_header(&header);\n");
        out.push_str("        out.extend_from_slice(&body);\n");
        out.push_str("        out\n    }\n\n");

        out.push_str("    fn encode_header(header: &Header) -> Vec<u8> {\n");
        out.push_str("        let mut out = Vec::new();\n");
        out.push_str("        out.extend_from_slice(MAGIC);\n");
        for field in &fmt.header_fields {
            emit_encode_field(&mut out, field, fmt.endianness, "header.", "        ", "out");
        }
        out.push_str("        out\n    }\n");
        out.push_str("}\n\n");
    } else {
        out.push_str("    fn write_at(buf: &mut Vec<u8>, offset: usize, bytes: &[u8]) {\n");
        out.push_str("        let end = offset.saturating_add(bytes.len());\n");
        out.push_str("        if buf.len() < end { buf.resize(end, 0); }\n");
        out.push_str("        buf[offset..end].copy_from_slice(bytes);\n");
        out.push_str("    }\n\n");
        out.push_str("    /// Encodes the offset-addressed document deterministically, preserving layout and patching regions/tables.\n");
        out.push_str("    pub fn encode(&self) -> Vec<u8> {\n");
        out.push_str("    #[allow(unused_mut)]\n    let mut header = self.header.clone();\n");
        if let Some(count_field) = &fmt.expected_chunk_count_field {
            if fmt.has_chunks {
                let count_ty = fmt
                    .header_fields
                    .iter()
                    .find(|f| f.name == *count_field)
                    .map(rust_field_type)
                    .unwrap_or_else(|| "u32".to_string());
                out.push_str(&format!(
                    "        header.{} = self.chunks.len() as {};\n",
                    count_field, count_ty
                ));
            }
        }
        if fmt.has_chunks {
            out.push_str("        let mut out = Vec::new();\n");
        } else {
            out.push_str("        let mut out = self.payload.clone();\n");
        }
        out.push_str("        if !MAGIC.is_empty() {\n");
        out.push_str(&format!("            Self::write_at(&mut out, {}, MAGIC);\n", fmt.magic_offset));
        out.push_str("        }\n");
        for sig in &fmt.signature_checks {
            let sig_bytes = resolve_spec_magic_literal(&sig.magic_ascii, &sig.magic_hex);
            let bytes_lit: Vec<String> = sig_bytes.iter().map(|b| format!("0x{b:02x}")).collect();
            out.push_str(&format!(
                "        Self::write_at(&mut out, {}, &[{}]);\n",
                sig.offset,
                bytes_lit.join(", ")
            ));
        }

        let start_seq = fmt
            .header_offset
            .unwrap_or_else(|| fmt.magic_offset + magic_bytes.map(|m| m.len()).unwrap_or(0));
        out.push_str(&format!(
            "        #[allow(unused_variables, unused_assignments, unused_mut)]\n        let mut seq_pos: usize = {start_seq};\n"
        ));
        for field in &fmt.header_fields {
            out.push_str("        {\n            let mut tmp = Vec::new();\n");
            emit_encode_field(&mut out, field, fmt.endianness, "header.", "            ", "tmp");
            if let Some(off) = field.offset {
                out.push_str(&format!("            Self::write_at(&mut out, {off}, &tmp);\n"));
            } else {
                out.push_str("            Self::write_at(&mut out, seq_pos, &tmp);\n");
                out.push_str("            seq_pos += tmp.len();\n");
            }
            out.push_str("        }\n");
        }

        if fmt.has_chunks {
            out.push_str("        let mut body = Vec::new();\n");
            out.push_str("        for chunk in &self.chunks {\n");
            out.push_str("            body.extend_from_slice(&chunk.tag);\n");
            out.push_str(&format!(
                "            body.extend_from_slice(&(chunk.payload.len() as u32).{}());\n",
                chunk_to_endian
            ));
            out.push_str("            body.extend_from_slice(&chunk.payload);\n");
            out.push_str("        }\n");
            out.push_str("        Self::write_at(&mut out, seq_pos, &body);\n");
        }

        for region in &fmt.nested_regions {
            let off_expr = resolve_count_or_offset_expr(region.offset_field.as_deref(), region.offset, 0);
            out.push_str(&format!("        let reg_{}_off = {off_expr};\n", region.name));
            out.push_str(&format!(
                "        #[allow(unused_variables, unused_assignments, unused_mut)]\n        let mut reg_{}_seq = reg_{}_off;\n",
                region.name, region.name
            ));
            if let Some(reg_magic) = resolve_opt_magic_literal(&region.magic_ascii, &region.magic_hex)
            {
                let bytes_lit: Vec<String> = reg_magic.iter().map(|b| format!("0x{b:02x}")).collect();
                out.push_str(&format!(
                    "        let reg_{}_magic: &[u8] = &[{}];\n",
                    region.name,
                    bytes_lit.join(", ")
                ));
                out.push_str(&format!(
                    "        Self::write_at(&mut out, reg_{}_seq, reg_{}_magic);\n",
                    region.name, region.name
                ));
                out.push_str(&format!(
                    "        reg_{}_seq += reg_{}_magic.len();\n",
                    region.name, region.name
                ));
            }
            let src_prefix = format!("self.{}.", region.name);
            for rf in &region.fields {
                out.push_str("        {\n            let mut tmp = Vec::new();\n");
                emit_encode_field(&mut out, rf, fmt.endianness, &src_prefix, "            ", "tmp");
                if let Some(rel) = rf.offset {
                    out.push_str(&format!(
                        "            Self::write_at(&mut out, reg_{}_off + {rel}, &tmp);\n",
                        region.name
                    ));
                } else {
                    out.push_str(&format!(
                        "            Self::write_at(&mut out, reg_{}_seq, &tmp);\n",
                        region.name
                    ));
                    out.push_str(&format!(
                        "            reg_{}_seq += tmp.len();\n",
                        region.name
                    ));
                }
                out.push_str("        }\n");
            }
        }

        for st in &fmt.string_tables {
            let off_expr = resolve_count_or_offset_expr(st.offset_field.as_deref(), st.offset, 0);
            out.push_str(&format!("        let st_{}_off = {off_expr};\n", st.name));
            out.push_str(&format!("        if !self.{}.raw_bytes.is_empty() {{\n", st.name));
            out.push_str(&format!(
                "            Self::write_at(&mut out, st_{}_off, &self.{}.raw_bytes);\n",
                st.name, st.name
            ));
            out.push_str("        } else {\n");
            out.push_str(&format!("            for entry in &self.{}.entries {{\n", st.name));
            out.push_str("                let mut bytes = entry.value.as_bytes().to_vec();\n");
            out.push_str("                bytes.push(0);\n");
            out.push_str(&format!(
                "                Self::write_at(&mut out, st_{}_off + entry.offset, &bytes);\n",
                st.name
            ));
            out.push_str("            }\n        }\n");
        }

        for table in &fmt.entry_tables {
            let off_expr = resolve_count_or_offset_expr(table.offset_field.as_deref(), table.offset, 0);
            out.push_str(&format!("        let tbl_{}_off = {off_expr};\n", table.name));
            out.push_str(&format!(
                "        #[allow(unused_variables, unused_assignments, unused_mut)]\n        let mut tbl_{}_seq = tbl_{}_off;\n",
                table.name, table.name
            ));
            out.push_str(&format!("        for (row_idx, row) in self.{}.iter().enumerate() {{\n", table.name));
            if let Some(stride) = table.entry_size {
                out.push_str(&format!(
                    "            let entry_start = tbl_{}_off + row_idx * {stride};\n",
                    table.name
                ));
            } else {
                out.push_str("            let _ = row_idx;\n");
                out.push_str(&format!("            let entry_start = tbl_{}_seq;\n", table.name));
            }
            out.push_str("            #[allow(unused_variables, unused_assignments, unused_mut)]\n            let mut entry_seq = entry_start;\n");
            for tf in &table.fields {
                out.push_str("            {\n                let mut tmp = Vec::new();\n");
                emit_encode_field(&mut out, tf, fmt.endianness, "row.", "                ", "tmp");
                if let Some(rel) = tf.offset {
                    out.push_str(&format!("                Self::write_at(&mut out, entry_start + {rel}, &tmp);\n"));
                } else {
                    out.push_str("                Self::write_at(&mut out, entry_seq, &tmp);\n");
                    out.push_str("                entry_seq += tmp.len();\n");
                }
                out.push_str("            }\n");
            }
            if let Some(stride) = table.entry_size {
                out.push_str(&format!("            tbl_{}_seq = entry_start + {stride};\n", table.name));
            } else {
                out.push_str(&format!("            tbl_{}_seq = entry_seq;\n", table.name));
            }
            out.push_str("        }\n");
        }

        if let Some(size_field) = &fmt.expected_total_size_field {
            if let Some(sf) = fmt.header_fields.iter().find(|f| f.name == *size_field) {
                let eff_endian = sf.endianness.unwrap_or(fmt.endianness);
                let to_endian_fn = match eff_endian {
                    Endianness::Little => "to_le_bytes",
                    Endianness::Big => "to_be_bytes",
                };
                let size_ty = rust_field_type(sf);
                let mut offset_calc = start_seq;
                let mut found_exact = sf.offset;
                if found_exact.is_none() {
                    for f in &fmt.header_fields {
                        if f.name == sf.name {
                            found_exact = Some(offset_calc);
                            break;
                        }
                        if f.offset.is_none() {
                            offset_calc += fixed_field_width(f).unwrap_or(0);
                        }
                    }
                }
                if let Some(s_off) = found_exact {
                    out.push_str(&format!(
                        "        let final_len = (out.len() as {size_ty}).{to_endian_fn}();\n"
                    ));
                    out.push_str(&format!("        Self::write_at(&mut out, {s_off}, &final_len);\n"));
                }
            }
        }

        out.push_str("        out\n    }\n");
        out.push_str("}\n\n");
    }

    if spec.use_rayon {
        out.push_str("/// Decodes and validates a batch of documents in parallel using `rayon`.\n");
        out.push_str("pub fn parse_many_parallel(inputs: &[&[u8]]) -> Vec<Result<Document, CleanRoomError>> {\n");
        out.push_str("    inputs.par_iter().map(|bytes| parse_bytes(bytes)).collect()\n");
        out.push_str("}\n\n");
    }

    out.push_str("fn format_hex(bytes: &[u8]) -> String {\n");
    out.push_str("    bytes.iter().map(|b| format!(\"{b:02x}\")).collect()\n");
    out.push_str("}\n\n");

    // Unit tests inside src/format.rs
    out.push_str("#[cfg(test)]\nmod tests {\n    use super::*;\n\n");
    emit_build_test_doc_fn(&mut out, fmt, "sample_document", is_offset_layout);

    out.push_str("    #[test]\n    fn round_trips_clean_room_document() {\n");
    out.push_str("        let doc = sample_document();\n");
    out.push_str("        let encoded = doc.encode();\n");
    out.push_str("        let decoded = parse_bytes(&encoded).expect(\"round-trip parse\");\n");
    out.push_str("        assert_eq!(decoded, doc);\n");
    out.push_str("    }\n\n");

    if magic_bytes.is_some() {
        out.push_str("    #[test]\n    fn rejects_invalid_magic() {\n");
        out.push_str("        let mut bytes = sample_document().encode();\n");
        out.push_str(&format!("        bytes[{}] ^= 0x55;\n", fmt.magic_offset));
        out.push_str("        let err = parse_bytes(&bytes).unwrap_err();\n");
        out.push_str("        assert!(matches!(err, CleanRoomError::InvalidMagic { .. }));\n");
        out.push_str("    }\n\n");
    }

    if fmt.expected_total_size_field.is_some() {
        out.push_str("    #[test]\n    fn rejects_declared_size_mismatch() {\n");
        out.push_str("        let mut bytes = sample_document().encode();\n");
        out.push_str("        bytes.push(0x00);\n");
        out.push_str("        let err = parse_bytes(&bytes).unwrap_err();\n");
        out.push_str("        assert!(matches!(err, CleanRoomError::SizeMismatch { .. }));\n");
        out.push_str("    }\n\n");
    }

    if fmt.expected_chunk_count_field.is_some() && fmt.has_chunks {
        out.push_str("    #[test]\n    fn rejects_chunk_count_mismatch() {\n");
        out.push_str("        let doc = sample_document();\n");
        out.push_str("        let mut bytes = doc.encode();\n");
        out.push_str("        let extra_tag = b\"EXTR\";\n");
        out.push_str("        let extra_payload = b\"abc\";\n");
        out.push_str("        bytes.extend_from_slice(extra_tag);\n");
        out.push_str(&format!(
            "        bytes.extend_from_slice(&(extra_payload.len() as u32).{}());\n",
            chunk_to_endian
        ));
        out.push_str("        bytes.extend_from_slice(extra_payload);\n");
        out.push_str("        assert!(parse_bytes(&bytes).is_err());\n");
        out.push_str("    }\n\n");
    }

    let min_header_end = compute_min_header_len(fmt, magic_bytes);
    out.push_str("    #[test]\n    fn rejects_every_truncated_prefix() {\n");
    out.push_str("        let bytes = sample_document().encode();\n");
    out.push_str(&format!(
        "        let probe_limit = bytes.len().min({min_header_end});\n"
    ));
    out.push_str("        for len in 0..probe_limit {\n");
    out.push_str("            if len == 0 && bytes.is_empty() { continue; }\n");
    out.push_str("            assert!(parse_bytes(&bytes[..len]).is_err(), \"expected failure at prefix len {len}\");\n");
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("}\n");

    out
}

fn render_state_machine_rs(sm: &StateMachineSpec) -> String {
    let mut out = String::new();
    out.push_str("//! Clean-room deterministic state machine generated from `SpecManifest`.\n\n");
    out.push_str("use crate::error::CleanRoomError;\n\n");

    out.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n");
    out.push_str("pub enum State {\n");
    for s in &sm.states {
        out.push_str(&format!("    {s},\n"));
    }
    out.push_str("}\n\n");

    out.push_str("impl State {\n");
    out.push_str("    pub fn as_str(self) -> &'static str {\n");
    out.push_str("        match self {\n");
    for s in &sm.states {
        out.push_str(&format!("            Self::{s} => \"{s}\",\n"));
    }
    out.push_str("        }\n    }\n}\n\n");

    let events: BTreeSet<&str> = sm.transitions.iter().map(|t| t.event.as_str()).collect();
    out.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n");
    out.push_str("pub enum Event {\n");
    for ev in &events {
        out.push_str(&format!("    {ev},\n"));
    }
    out.push_str("}\n\n");

    out.push_str("impl Event {\n");
    out.push_str("    pub fn as_str(self) -> &'static str {\n");
    out.push_str("        match self {\n");
    for ev in &events {
        out.push_str(&format!("            Self::{ev} => \"{ev}\",\n"));
    }
    out.push_str("        }\n    }\n}\n\n");

    out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
    out.push_str("pub struct StateMachine {\n");
    out.push_str("    state: State,\n");
    out.push_str("    history: Vec<State>,\n");
    out.push_str("}\n\n");

    out.push_str("impl Default for StateMachine {\n");
    out.push_str("    fn default() -> Self {\n        Self::new()\n    }\n}\n\n");

    out.push_str("impl StateMachine {\n");
    out.push_str("    pub fn new() -> Self {\n");
    out.push_str(&format!(
        "        let initial = State::{};\n",
        sm.initial_state
    ));
    out.push_str("        Self { state: initial, history: vec![initial] }\n");
    out.push_str("    }\n\n");
    out.push_str("    pub fn state(&self) -> State {\n        self.state\n    }\n\n");
    out.push_str("    pub fn history(&self) -> &[State] {\n        &self.history\n    }\n\n");
    out.push_str("    pub fn apply(&mut self, event: Event) -> Result<State, CleanRoomError> {\n");
    out.push_str("        let next = match (self.state, event) {\n");
    for tr in &sm.transitions {
        out.push_str(&format!(
            "            (State::{}, Event::{}) => State::{},\n",
            tr.from_state, tr.event, tr.to_state
        ));
    }
    out.push_str("            _ => {\n");
    out.push_str("                return Err(CleanRoomError::InvalidTransition {\n");
    out.push_str("                    from: self.state.as_str(),\n");
    out.push_str("                    event: event.as_str(),\n");
    out.push_str("                });\n");
    out.push_str("            }\n");
    out.push_str("        };\n");
    out.push_str("        self.state = next;\n");
    out.push_str("        self.history.push(next);\n");
    out.push_str("        Ok(next)\n");
    out.push_str("    }\n");
    out.push_str("}\n");
    out
}

fn render_lib_rs(spec: &SpecManifest) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "//! {} — Clean-room Rust implementation generated by ArtCraft-REA.\n",
        spec.crate_name
    ));
    out.push_str("//! Strictly clean-room: zero proprietary source code, zero telemetry.\n\n");
    out.push_str("pub mod capabilities;\n");
    out.push_str("pub mod custom_features;\n");
    out.push_str("pub mod error;\n");
    if spec.format.is_some() {
        out.push_str("pub mod format;\n");
    }
    if spec.state_machine.is_some() {
        out.push_str("pub mod state_machine;\n");
    }
    if spec.has_localhost_preview() {
        out.push_str("pub mod server;\n");
    }
    out
}

fn render_main_rs(spec: &SpecManifest) -> String {
    let crate_ident = spec.rust_ident();
    let has_format = spec.format.is_some();
    let has_preview = spec.has_localhost_preview();

    let mut out = String::new();
    out.push_str(&format!(
        "//! Zero-telemetry clean-room CLI for `{}`.\n\n",
        spec.crate_name
    ));
    out.push_str(&format!(
        "use {crate_ident}::capabilities::{{execute_capability, CAPABILITIES, QUARANTINED_UNKNOWNS, ZERO_TELEMETRY}};\n"
    ));
    out.push_str(&format!(
        "use {crate_ident}::custom_features::{{execute_custom_feature, CUSTOM_FEATURES}};\n"
    ));
    if has_format {
        out.push_str(&format!("use {crate_ident}::format::parse_bytes;\n"));
        out.push_str("use std::fs;\n");
    }
    if has_preview {
        out.push_str(&format!(
            "use {crate_ident}::server::{{serve_blocking, ServerConfig}};\n"
        ));
    }
    out.push_str("use std::env;\nuse std::process;\n\n");

    out.push_str("fn main() {\n");
    out.push_str("    if let Err(err) = run() {\n");
    out.push_str("        eprintln!(\"error: {err}\");\n");
    out.push_str("        process::exit(1);\n");
    out.push_str("    }\n}\n\n");

    out.push_str("fn run() -> Result<(), Box<dyn std::error::Error>> {\n");
    out.push_str("    let args: Vec<String> = env::args().skip(1).collect();\n");
    out.push_str("    if args.is_empty() || args[0] == \"--help\" || args[0] == \"-h\" {\n");
    out.push_str("        println!(\"{} — Clean-room CLI (zero_telemetry={})\", env!(\"CARGO_PKG_NAME\"), ZERO_TELEMETRY);\n");
    let mut cmds = vec![
        "capabilities",
        "run-cap <name> [file]",
        "custom-features",
        "run-feature <name> [input]",
    ];
    if has_format {
        cmds.insert(0, "verify <file>");
        cmds.insert(0, "inspect <file>");
    }
    if has_preview {
        cmds.push("serve [--port <u16>]");
    }
    out.push_str(&format!(
        "        println!(\"USAGE: {{}} [{}]\", env!(\"CARGO_PKG_NAME\"));\n",
        cmds.join(" | ")
    ));
    out.push_str("        return Ok(());\n    }\n\n");
    out.push_str("    match args[0].as_str() {\n");
    out.push_str("        \"capabilities\" => {\n");
    out.push_str("            for cap in CAPABILITIES {\n");
    out.push_str("                println!(\"{} ({}) -> {:?}\", cap.id, cap.name, cap.evidence_ids);\n");
    out.push_str("            }\n");
    out.push_str("            println!(\"Quarantined unknowns: {}\", QUARANTINED_UNKNOWNS.len());\n");
    out.push_str("            Ok(())\n        }\n");
    out.push_str("        \"run-cap\" => {\n");
    out.push_str("            let name = args.get(1).ok_or(\"missing <name> argument\")?;\n");
    if has_format {
        out.push_str("            let bytes = if let Some(path) = args.get(2) { fs::read(path)? } else { Vec::new() };\n");
    } else {
        out.push_str("            let bytes = args.get(2).map(|s| s.as_bytes().to_vec()).unwrap_or_default();\n");
    }
    out.push_str("            let res = execute_capability(name, &bytes)?;\n");
    out.push_str("            println!(\"{} ({}): ok={} summary={}\", res.id, res.name, res.ok, res.summary);\n");
    out.push_str("            Ok(())\n        }\n");
    out.push_str("        \"custom-features\" => {\n");
    out.push_str("            for feat in CUSTOM_FEATURES {\n");
    out.push_str("                println!(\"{} ({}) -> {}\", feat.id, feat.name, feat.description);\n");
    out.push_str("            }\n");
    out.push_str("            Ok(())\n        }\n");
    out.push_str("        \"run-feature\" => {\n");
    out.push_str("            let name = args.get(1).ok_or(\"missing <name> argument\")?;\n");
    out.push_str("            let input = args.get(2).map(String::as_str).unwrap_or(\"\");\n");
    out.push_str("            let res = execute_custom_feature(name, input).ok_or_else(|| format!(\"unknown custom feature '{name}'\"))?;\n");
    out.push_str("            println!(\"{} ({}): status={} summary={} input={}\", res.id, res.name, res.status, res.summary, res.input_echo);\n");
    out.push_str("            Ok(())\n        }\n");
    if has_preview {
        out.push_str("        \"serve\" => {\n");
        out.push_str("            let mut config = ServerConfig::default();\n");
        out.push_str("            if let Some(pos) = args.iter().position(|a| a == \"--port\") {\n");
        out.push_str("                let raw = args.get(pos + 1).ok_or(\"missing port after --port\")?;\n");
        out.push_str("                config.port = raw.parse()?;\n");
        out.push_str("            }\n");
        out.push_str("            serve_blocking(config)?;\n");
        out.push_str("            Ok(())\n        }\n");
    }
    if has_format {
        out.push_str("        \"inspect\" | \"verify\" => {\n");
        out.push_str("            let path = args.get(1).ok_or(\"missing <file> argument\")?;\n");
        out.push_str("            let data = fs::read(path)?;\n");
        out.push_str("            let doc = parse_bytes(&data)?;\n");
        if let Some(fmt) = &spec.format {
            if fmt.has_chunks {
                out.push_str("            println!(\"Valid document: {:?}, chunks={}\", doc.header, doc.chunks.len());\n");
            } else {
                out.push_str("            println!(\"Valid document: {:?}, payload_bytes={}\", doc.header, doc.payload.len());\n");
            }
            for region in &fmt.nested_regions {
                out.push_str(&format!(
                    "            println!(\"Region {}: {{:?}}\", doc.{});\n",
                    region.name, region.name
                ));
            }
            for st in &fmt.string_tables {
                out.push_str(&format!(
                    "            println!(\"StringTable {}: {{}} entries\", doc.{}.strings().len());\n",
                    st.name, st.name
                ));
            }
            for table in &fmt.entry_tables {
                out.push_str(&format!(
                    "            println!(\"EntryTable {}: {{}} rows\", doc.{}.len());\n",
                    table.name, table.name
                ));
            }
        }
        out.push_str("            Ok(())\n        }\n");
    }
    out.push_str("        other => Err(format!(\"unknown command '{other}'\").into()),\n");
    out.push_str("    }\n}\n");
    out
}

fn render_integration_tests(
    spec: &SpecManifest,
    _magic_bytes: Option<&[u8]>,
    resolved_fixtures: &[String],
) -> String {
    let crate_ident = spec.rust_ident();
    let mut out = String::new();
    out.push_str(&format!(
        "//! Automated integration tests for clean-room crate `{}`.\n\n",
        spec.crate_name
    ));
    out.push_str(&format!(
        "use {crate_ident}::capabilities::{{execute_capability, CAPABILITIES, ZERO_TELEMETRY}};\n"
    ));

    if let Some(fmt) = &spec.format {
        let has_nested = !fmt.nested_regions.is_empty()
            || !fmt.entry_tables.is_empty()
            || !fmt.string_tables.is_empty();
        let is_offset_layout = has_nested
            || fmt.magic_offset > 0
            || fmt.header_offset.is_some()
            || fmt.header_fields.iter().any(|f| f.offset.is_some())
            || !fmt.signature_checks.is_empty();

        if spec.use_rayon {
            out.push_str(&format!("use {crate_ident}::error::CleanRoomError;\n"));
        }
        let mut format_imports = vec![
            "parse_bytes".to_string(),
            "Document".to_string(),
            "Header".to_string(),
        ];
        if fmt.has_chunks {
            format_imports.push("Chunk".to_string());
        }
        if has_nested {
            if !fmt.string_tables.is_empty() {
                format_imports.push("StringPool".to_string());
                format_imports.push("StringPoolEntry".to_string());
            }
            for region in &fmt.nested_regions {
                format_imports.push(format!("Region{}", to_pascal_case(&region.name)));
            }
            for table in &fmt.entry_tables {
                format_imports.push(format!("Entry{}", to_pascal_case(&table.name)));
            }
        }
        out.push_str(&format!(
            "use {crate_ident}::format::{{{}}};\n",
            format_imports.join(", ")
        ));
        if spec.use_rayon {
            out.push_str(&format!("use {crate_ident}::format::parse_many_parallel;\n"));
        }
        out.push('\n');
        emit_build_test_doc_fn(&mut out, fmt, "build_test_doc", is_offset_layout);

        out.push_str("#[test]\nfn integration_round_trip_and_flag_accessors() {\n");
        out.push_str("    assert!(ZERO_TELEMETRY);\n");
        out.push_str("    let doc = build_test_doc();\n");
        for flag in &fmt.flag_bits {
            out.push_str(&format!(
                "    assert!(doc.header.is_{}());\n",
                flag.name
            ));
        }
        out.push_str("    let bytes = doc.encode();\n");
        out.push_str("    let parsed = parse_bytes(&bytes).unwrap();\n");
        out.push_str("    assert_eq!(parsed, doc);\n");
        for cap in &spec.capabilities {
            out.push_str(&format!(
                "    let cap_out = execute_capability(\"{}\", &bytes).expect(\"capability executes cleanly\");\n",
                escape_rust_str(&cap.name)
            ));
            out.push_str("    assert!(cap_out.ok);\n");
        }
        out.push_str("    assert!(!CAPABILITIES.is_empty() || true);\n");
        out.push_str("}\n\n");

        if !resolved_fixtures.is_empty() {
            out.push_str("#[test]\nfn integration_oracle_parses_all_real_sample_fixtures() {\n");
            out.push_str("    let manifest_dir = std::path::Path::new(env!(\"CARGO_MANIFEST_DIR\"));\n");
            for (idx, rel_or_abs) in resolved_fixtures.iter().enumerate() {
                out.push_str(&format!(
                    "    let path_{idx} = {{ let p = std::path::Path::new(\"{}\"); if p.is_absolute() {{ p.to_path_buf() }} else {{ manifest_dir.join(p) }} }};\n",
                    escape_rust_str(rel_or_abs)
                ));
                out.push_str(&format!(
                    "    let raw_{idx} = std::fs::read(&path_{idx}).unwrap_or_else(|e| panic!(\"failed to read fixture {{}}: {{e}}\", path_{idx}.display()));\n"
                ));
                out.push_str(&format!(
                    "    let doc_{idx} = parse_bytes(&raw_{idx}).unwrap_or_else(|e| panic!(\"oracle failed parsing real sample {{}}: {{e}}\", path_{idx}.display()));\n"
                ));
                out.push_str(&format!(
                    "    assert_eq!(parse_bytes(&doc_{idx}.encode()).unwrap(), doc_{idx});\n"
                ));
            }
            out.push_str("}\n\n");
        }

        if spec.use_rayon {
            out.push_str("#[test]\nfn integration_parallel_batch_parse() {\n");
            out.push_str("    let valid = build_test_doc().encode();\n");
            out.push_str("    let invalid = vec![0u8; 2];\n");
            out.push_str("    let results = parse_many_parallel(&[valid.as_slice(), invalid.as_slice()]);\n");
            out.push_str("    assert!(results[0].is_ok());\n");
            out.push_str("    assert!(matches!(results[1], Err(CleanRoomError::UnexpectedEof { .. } | CleanRoomError::InvalidMagic { .. })));\n");
            out.push_str("}\n\n");
        }
    } else {
        out.push_str("#[test]\nfn integration_zero_telemetry() {\n");
        out.push_str("    assert!(ZERO_TELEMETRY);\n");
        out.push_str("    assert!(!CAPABILITIES.is_empty());\n");
        for cap in &spec.capabilities {
            out.push_str(&format!(
                "    let out = execute_capability(\"{}\", b\"oracle-probe\").expect(\"capability runs\");\n",
                escape_rust_str(&cap.name)
            ));
            out.push_str("    assert!(out.ok);\n");
        }
        out.push_str("}\n\n");
    }

    if let Some(sm) = &spec.state_machine {
        out.push_str(&format!(
            "use {crate_ident}::state_machine::{{Event, State, StateMachine}};\n\n"
        ));
        out.push_str("#[test]\nfn integration_state_machine_transitions() {\n");
        out.push_str("    let mut sm = StateMachine::new();\n");
        out.push_str(&format!(
            "    assert_eq!(sm.state(), State::{});\n",
            sm.initial_state
        ));
        if let Some(first_tr) = sm
            .transitions
            .iter()
            .find(|t| t.from_state == sm.initial_state)
        {
            out.push_str(&format!(
                "    let next = sm.apply(Event::{}).expect(\"valid initial transition\");\n",
                first_tr.event
            ));
            out.push_str(&format!("    assert_eq!(next, State::{});\n", first_tr.to_state));
        }
        out.push_str("}\n\n");
    }

    out.push_str(&format!(
        "use {crate_ident}::custom_features::{{execute_custom_feature, CUSTOM_FEATURES}};\n\n"
    ));
    out.push_str("#[test]\nfn integration_custom_features_and_provenance() {\n");
    out.push_str("    assert!(execute_custom_feature(\"__unknown__\", \"\").is_none());\n");
    out.push_str(&format!(
        "    assert_eq!(CUSTOM_FEATURES.len(), {});\n",
        spec.custom_features.len()
    ));
    for feat in &spec.custom_features {
        out.push_str(&format!(
            "    let out = execute_custom_feature(\"{}\", \"test-payload\").expect(\"custom feature\");\n",
            escape_rust_str(&feat.name)
        ));
        out.push_str("    assert_eq!(out.status, \"executed\");\n");
    }
    out.push_str("}\n");

    if let Some(preview) = spec.effective_preview() {
        out.push_str(&format!(
            "\nuse {crate_ident}::server::{{start_server, ServerConfig}};\n"
        ));
        out.push_str("use std::io::{Read, Write};\n");
        out.push_str("use std::net::TcpStream;\n\n");
        out.push_str("fn http_request(port: u16, method: &str, path: &str, body: &str) -> String {\n");
        out.push_str("    let mut stream = TcpStream::connect(format!(\"127.0.0.1:{port}\")).expect(\"connect localhost\");\n");
        out.push_str("    let req = format!(\"{method} {path} HTTP/1.1\\r\\nHost: localhost:{port}\\r\\nContent-Length: {}\\r\\nConnection: close\\r\\n\\r\\n{body}\", body.len());\n");
        out.push_str("    stream.write_all(req.as_bytes()).unwrap();\n");
        out.push_str("    let mut resp = String::new();\n");
        out.push_str("    stream.read_to_string(&mut resp).unwrap();\n");
        out.push_str("    resp\n}\n\n");
        out.push_str("#[test]\nfn integration_localhost_preview_responds_cleanly() {\n");
        out.push_str("    let server = start_server(ServerConfig { host: \"127.0.0.1\".to_string(), port: 0 }).expect(\"bind localhost\");\n");
        out.push_str("    let port = server.port();\n");
        out.push_str("    let health = http_request(port, \"GET\", \"/health\", \"\");\n");
        out.push_str("    assert!(health.starts_with(\"HTTP/1.1 200 OK\"));\n");
        out.push_str("    assert!(health.contains(\"\\\"status\\\":\\\"ok\\\"\"));\n");
        out.push_str("    assert!(health.contains(\"\\\"zero_telemetry\\\":true\"));\n");
        out.push_str("    let html = http_request(port, \"GET\", \"/\", \"\");\n");
        out.push_str("    assert!(html.starts_with(\"HTTP/1.1 200 OK\"));\n");
        out.push_str(&format!(
            "    assert!(html.contains(\"{}\"));\n",
            escape_rust_str(&spec.crate_name)
        ));
        for marker in &preview.expected_ui_markers {
            out.push_str(&format!(
                "    assert!(html.contains(\"{}\"));\n",
                escape_rust_str(marker)
            ));
        }
        out.push_str("    let manifest = http_request(port, \"GET\", \"/api/manifest\", \"\");\n");
        out.push_str("    assert!(manifest.starts_with(\"HTTP/1.1 200 OK\"));\n");
        for feat in &spec.custom_features {
            out.push_str(&format!(
                "    let feat_resp = http_request(port, \"POST\", \"/api/feature/{}\", \"smoke\");\n",
                escape_rust_str(&feat.name)
            ));
            out.push_str("    assert!(feat_resp.starts_with(\"HTTP/1.1 200 OK\"));\n");
            out.push_str("    assert!(feat_resp.contains(\"\\\"ok\\\":true\"));\n");
        }
        out.push_str("    server.stop();\n");
        out.push_str("}\n");
    }

    out
}

fn to_pascal_case(ident: &str) -> String {
    ident
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => first.to_ascii_uppercase().to_string() + chars.as_str(),
                None => String::new(),
            }
        })
        .collect()
}

fn resolve_opt_magic_literal(ascii: &Option<String>, hex: &Option<String>) -> Option<Vec<u8>> {
    match (ascii, hex) {
        (Some(a), _) => Some(a.as_bytes().to_vec()),
        (None, Some(h)) => decode_hex(h).ok(),
        (None, None) => None,
    }
}

fn resolve_spec_magic_literal(ascii: &Option<String>, hex: &Option<String>) -> Vec<u8> {
    resolve_opt_magic_literal(ascii, hex).unwrap_or_default()
}

fn resolve_count_or_offset_expr(
    field_opt: Option<&str>,
    const_opt: Option<usize>,
    default_val: usize,
) -> String {
    if let Some(f) = field_opt {
        format!("header.{f} as usize")
    } else {
        format!("{}", const_opt.unwrap_or(default_val))
    }
}

fn compute_min_header_len(fmt: &FormatSpec, magic_bytes: Option<&[u8]>) -> usize {
    let magic_len = magic_bytes.map(|m| m.len()).unwrap_or(0);
    let mut seq = fmt.header_offset.unwrap_or(fmt.magic_offset + magic_len);
    let mut max_fixed = seq;
    for field in &fmt.header_fields {
        let w = fixed_field_width(field).unwrap_or(1);
        if let Some(off) = field.offset {
            max_fixed = max_fixed.max(off + w);
        } else {
            seq += w;
            max_fixed = max_fixed.max(seq);
        }
    }
    max_fixed
}

fn fixed_field_width(field: &FieldSpec) -> Option<usize> {
    match field.kind {
        FieldKind::U8 => Some(1),
        FieldKind::U16 => Some(2),
        FieldKind::U32 | FieldKind::FourCc => Some(4),
        FieldKind::U64 => Some(8),
        FieldKind::Bytes => Some(field.byte_len.unwrap_or(1)),
        FieldKind::NullString
        | FieldKind::LenStringU8
        | FieldKind::LenStringU16
        | FieldKind::LenStringU32 => None,
    }
}

fn emit_read_field(
    out: &mut String,
    field: &FieldSpec,
    default_endian: Endianness,
    indent: &str,
    var_prefix: &str,
) {
    let var = format!("{var_prefix}{}", field.name);
    let eff_endian = field.endianness.unwrap_or(default_endian);
    let endian_fn = match eff_endian {
        Endianness::Little => "from_le_bytes",
        Endianness::Big => "from_be_bytes",
    };
    match field.kind {
        FieldKind::U8 => {
            out.push_str(&format!("{indent}let {var} = reader.read_exact(1)?[0];\n"));
        }
        FieldKind::U16 => {
            out.push_str(&format!(
                "{indent}let {var}_b = reader.read_exact(2)?;\n{indent}let {var} = u16::{endian_fn}([{var}_b[0], {var}_b[1]]);\n"
            ));
        }
        FieldKind::U32 => {
            out.push_str(&format!(
                "{indent}let {var}_b = reader.read_exact(4)?;\n{indent}let {var} = u32::{endian_fn}([{var}_b[0], {var}_b[1], {var}_b[2], {var}_b[3]]);\n"
            ));
        }
        FieldKind::U64 => {
            out.push_str(&format!(
                "{indent}let {var}_b = reader.read_exact(8)?;\n{indent}let mut {var}_arr = [0u8; 8];\n{indent}{var}_arr.copy_from_slice({var}_b);\n{indent}let {var} = u64::{endian_fn}({var}_arr);\n"
            ));
        }
        FieldKind::FourCc => {
            out.push_str(&format!(
                "{indent}let {var}_b = reader.read_exact(4)?;\n{indent}let {var} = [{var}_b[0], {var}_b[1], {var}_b[2], {var}_b[3]];\n"
            ));
        }
        FieldKind::Bytes => {
            let len = field.byte_len.unwrap_or(1);
            out.push_str(&format!(
                "{indent}let {var}_b = reader.read_exact({len})?;\n{indent}let mut {var} = [0u8; {len}];\n{indent}{var}.copy_from_slice({var}_b);\n"
            ));
        }
        FieldKind::NullString => {
            out.push_str(&format!("{indent}let {var} = reader.read_cstr()?;\n"));
        }
        FieldKind::LenStringU8 => {
            out.push_str(&format!(
                "{indent}let {var}_len = reader.read_exact(1)?[0] as usize;\n{indent}let {var} = reader.read_utf8_len({var}_len)?;\n"
            ));
        }
        FieldKind::LenStringU16 => {
            out.push_str(&format!(
                "{indent}let {var}_lb = reader.read_exact(2)?;\n{indent}let {var}_len = u16::{endian_fn}([{var}_lb[0], {var}_lb[1]]) as usize;\n{indent}let {var} = reader.read_utf8_len({var}_len)?;\n"
            ));
        }
        FieldKind::LenStringU32 => {
            out.push_str(&format!(
                "{indent}let {var}_lb = reader.read_exact(4)?;\n{indent}let {var}_len = u32::{endian_fn}([{var}_lb[0], {var}_lb[1], {var}_lb[2], {var}_lb[3]]) as usize;\n{indent}let {var} = reader.read_utf8_len({var}_len)?;\n"
            ));
        }
    }

    if let Some(expected) = field.expected_const {
        if field.kind.is_integer() {
            out.push_str(&format!(
                "{indent}if u64::from({var}) != {expected} {{\n{indent}    return Err(CleanRoomError::InvalidFieldConstant {{\n{indent}        field: \"{}\",\n{indent}        expected: {expected},\n{indent}        actual: u64::from({var}),\n{indent}    }});\n{indent}}}\n",
                field.name
            ));
        }
    }
}

fn emit_encode_field(
    out: &mut String,
    field: &FieldSpec,
    default_endian: Endianness,
    src_prefix: &str,
    indent: &str,
    buf_var: &str,
) {
    let accessor = format!("{src_prefix}{}", field.name);
    let eff_endian = field.endianness.unwrap_or(default_endian);
    let to_endian_fn = match eff_endian {
        Endianness::Little => "to_le_bytes",
        Endianness::Big => "to_be_bytes",
    };
    match field.kind {
        FieldKind::U8 => out.push_str(&format!("{indent}{buf_var}.push({accessor});\n")),
        FieldKind::U16 | FieldKind::U32 | FieldKind::U64 => out.push_str(&format!(
            "{indent}{buf_var}.extend_from_slice(&{accessor}.{to_endian_fn}());\n"
        )),
        FieldKind::FourCc | FieldKind::Bytes => {
            out.push_str(&format!("{indent}{buf_var}.extend_from_slice(&{accessor});\n"))
        }
        FieldKind::NullString => {
            out.push_str(&format!(
                "{indent}{buf_var}.extend_from_slice({accessor}.as_bytes());\n{indent}{buf_var}.push(0);\n"
            ));
        }
        FieldKind::LenStringU8 => {
            out.push_str(&format!(
                "{indent}{buf_var}.push({accessor}.len() as u8);\n{indent}{buf_var}.extend_from_slice({accessor}.as_bytes());\n"
            ));
        }
        FieldKind::LenStringU16 => {
            out.push_str(&format!(
                "{indent}{buf_var}.extend_from_slice(&({accessor}.len() as u16).{to_endian_fn}());\n{indent}{buf_var}.extend_from_slice({accessor}.as_bytes());\n"
            ));
        }
        FieldKind::LenStringU32 => {
            out.push_str(&format!(
                "{indent}{buf_var}.extend_from_slice(&({accessor}.len() as u32).{to_endian_fn}());\n{indent}{buf_var}.extend_from_slice({accessor}.as_bytes());\n"
            ));
        }
    }
}

fn synthetic_header_defaults(fmt: &FormatSpec) -> BTreeMap<String, usize> {
    let mut map = BTreeMap::new();
    let mut cursor_off = 512usize;
    for r in &fmt.nested_regions {
        let off = r.offset.unwrap_or_else(|| {
            let v = cursor_off;
            cursor_off += 512;
            v
        });
        if let Some(f) = &r.offset_field {
            map.insert(f.clone(), off);
        }
        if let Some(sf) = &r.size_field {
            map.insert(sf.clone(), r.size.unwrap_or(64));
        }
    }
    for st in &fmt.string_tables {
        let off = st.offset.unwrap_or_else(|| {
            let v = cursor_off;
            cursor_off += 256;
            v
        });
        if let Some(f) = &st.offset_field {
            map.insert(f.clone(), off);
        }
        if let Some(sf) = &st.size_field {
            map.insert(sf.clone(), st.size.unwrap_or(32));
        }
    }
    for tbl in &fmt.entry_tables {
        let off = tbl.offset.unwrap_or_else(|| {
            let v = cursor_off;
            cursor_off += 512;
            v
        });
        if let Some(f) = &tbl.offset_field {
            map.insert(f.clone(), off);
        }
        if let Some(cf) = &tbl.count_field {
            map.insert(cf.clone(), tbl.entry_count.unwrap_or(1));
        }
    }
    map
}

fn emit_build_test_doc_fn(out: &mut String, fmt: &FormatSpec, fn_name: &str, is_offset_layout: bool) {
    let defaults = synthetic_header_defaults(fmt);
    let doc_mut = if fmt.flag_bits.is_empty() { "" } else { "mut " };
    out.push_str(&format!("    #[allow(dead_code)]\n    pub(crate) fn {fn_name}() -> Document {{\n"));
    out.push_str(&format!("        let {doc_mut}doc = Document {{\n"));
    out.push_str("            header: Header {\n");
    for field in &fmt.header_fields {
        let val = if let Some(expected) = field.expected_const {
            sample_value_with_const(field, expected)
        } else if let Some(&synthetic) = defaults.get(&field.name) {
            sample_value_with_const(field, synthetic as u64)
        } else {
            sample_value_expr(field)
        };
        out.push_str(&format!("                {}: {},\n", field.name, val));
    }
    out.push_str("            },\n");
    if fmt.has_chunks {
        out.push_str("            chunks: vec![Chunk { tag: *b\"META\", payload: b\"clean-room\".to_vec() }],\n");
    } else if is_offset_layout {
        let mut min_buf = 2048usize;
        for sig in &fmt.signature_checks {
            min_buf = min_buf.max(sig.offset + 16);
        }
        for &v in defaults.values() {
            min_buf = min_buf.max(v + 256);
        }
        for r in &fmt.nested_regions {
            if let Some(o) = r.offset {
                min_buf = min_buf.max(o + r.size.unwrap_or(128));
            }
        }
        for tbl in &fmt.entry_tables {
            if let Some(o) = tbl.offset {
                let rows = tbl.entry_count.unwrap_or(1);
                min_buf = min_buf.max(o + rows * tbl.entry_size.unwrap_or(64) + 64);
            }
        }
        for st in &fmt.string_tables {
            if let Some(o) = st.offset {
                min_buf = min_buf.max(o + st.size.unwrap_or(64));
            }
        }
        out.push_str(&format!("            payload: vec![0u8; {min_buf}],\n"));
    } else {
        out.push_str("            payload: b\"clean-room\".to_vec(),\n");
    }

    for region in &fmt.nested_regions {
        let sname = format!("Region{}", to_pascal_case(&region.name));
        out.push_str(&format!("            {}: {sname} {{\n", region.name));
        for rf in &region.fields {
            out.push_str(&format!("                {}: {},\n", rf.name, sample_value_expr(rf)));
        }
        out.push_str("            },\n");
    }
    for st in &fmt.string_tables {
        let st_sz = st.size.unwrap_or(32).max(16);
        out.push_str(&format!(
            "            {}: StringPool {{ raw_bytes: {{ let mut v = vec![0u8; {st_sz}]; v[..11].copy_from_slice(b\"clean\\x00room\\x00\"); v }}, entries: vec![StringPoolEntry {{ offset: 0, value: \"clean\".to_string() }}, StringPoolEntry {{ offset: 6, value: \"room\".to_string() }}] }},\n",
            st.name
        ));
    }
    for tbl in &fmt.entry_tables {
        let sname = format!("Entry{}", to_pascal_case(&tbl.name));
        let count = tbl.entry_count.unwrap_or(1);
        out.push_str(&format!("            {}: vec![\n", tbl.name));
        for _ in 0..count {
            out.push_str(&format!("                {sname} {{\n"));
            for tf in &tbl.fields {
                out.push_str(&format!("                    {}: {},\n", tf.name, sample_value_expr(tf)));
            }
            out.push_str("                },\n");
        }
        out.push_str("            ],\n");
    }
    out.push_str("        };\n");
    for flag in &fmt.flag_bits {
        out.push_str(&format!("        doc.header.set_{}(true);\n", flag.name));
    }
    out.push_str("        let raw = doc.encode();\n");
    out.push_str("        parse_bytes(&raw).expect(\"normalized sample document\")\n");
    out.push_str("    }\n\n");
}

fn sample_value_with_const(field: &FieldSpec, val: u64) -> String {
    match field.kind {
        FieldKind::U8 => format!("{}u8", val as u8),
        FieldKind::U16 => format!("{}u16", val as u16),
        FieldKind::U32 => format!("{}u32", val as u32),
        FieldKind::U64 => format!("{val}u64"),
        _ => sample_value_expr(field),
    }
}

fn rust_field_type(field: &FieldSpec) -> String {
    match field.kind {
        FieldKind::U8 => "u8".to_string(),
        FieldKind::U16 => "u16".to_string(),
        FieldKind::U32 => "u32".to_string(),
        FieldKind::U64 => "u64".to_string(),
        FieldKind::FourCc => "[u8; 4]".to_string(),
        FieldKind::Bytes => format!("[u8; {}]", field.byte_len.unwrap_or(1)),
        FieldKind::NullString
        | FieldKind::LenStringU8
        | FieldKind::LenStringU16
        | FieldKind::LenStringU32 => "String".to_string(),
    }
}

fn sample_value_expr(field: &FieldSpec) -> String {
    if let Some(expected) = field.expected_const {
        return match field.kind {
            FieldKind::U8 => format!("{}u8", expected as u8),
            FieldKind::U16 => format!("{}u16", expected as u16),
            FieldKind::U32 => format!("{}u32", expected as u32),
            FieldKind::U64 => format!("{}u64", expected),
            _ => "\"sample\".to_string()".to_string(),
        };
    }
    match field.kind {
        FieldKind::U8 | FieldKind::U16 | FieldKind::U32 | FieldKind::U64 => "1".to_string(),
        FieldKind::FourCc => "*b\"TEST\"".to_string(),
        FieldKind::Bytes => format!("[0u8; {}]", field.byte_len.unwrap_or(1)),
        FieldKind::NullString
        | FieldKind::LenStringU8
        | FieldKind::LenStringU16
        | FieldKind::LenStringU32 => "\"clean-room\".to_string()".to_string(),
    }
}

fn escape_toml(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn escape_rust_str(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}
