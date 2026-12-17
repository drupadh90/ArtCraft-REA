//! Multi-product feature blending and single-target + custom feature injection.

use crate::spec::{
    BlendSourceSpec, CapabilitySpec, CleanRoomAttestation, CodegenError, CrateKind,
    CustomFeatureSpec, FormatSpec, LocalhostPreviewSpec, SpecManifest, StateMachineSpec,
    SPEC_SCHEMA_VERSION,
};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// One source specification contributing selected capabilities/structures to a blend.
#[derive(Debug, Clone)]
pub struct BlendInput {
    pub source_name: String,
    pub spec_path: Option<String>,
    pub spec: SpecManifest,
    /// Capability `id` or `name` values to include; empty means include all capabilities from this source.
    pub selected_capabilities: Vec<String>,
    pub include_format: bool,
    pub include_state_machine: bool,
}

/// Blends 1 primary target + custom features OR 2+ targets into a single unified `SpecManifest`.
pub fn blend_specs(
    inputs: &[BlendInput],
    custom_features: &[CustomFeatureSpec],
    crate_name: impl Into<String>,
    crate_kind: CrateKind,
    description: impl Into<String>,
    preview: Option<LocalhostPreviewSpec>,
    evidence_id_maps: Option<&[BTreeMap<String, String>]>,
    evidence_ledger_sha256: Option<String>,
) -> Result<SpecManifest, CodegenError> {
    if inputs.is_empty() {
        return Err(CodegenError::Validation(vec![
            "blend_specs requires at least one source SpecManifest".to_string(),
        ]));
    }
    if let Some(maps) = evidence_id_maps {
        if maps.len() != inputs.len() {
            return Err(CodegenError::Validation(vec![format!(
                "evidence_id_maps length ({}) must match inputs length ({})",
                maps.len(),
                inputs.len()
            )]));
        }
    }

    let mut errors = Vec::new();
    let mut blend_sources = Vec::with_capacity(inputs.len());
    let mut required_evidence_ids = BTreeSet::new();
    let mut capabilities = Vec::new();
    let mut used_cap_names = HashSet::new();
    let mut used_cap_ids = HashSet::new();
    let mut unknowns = Vec::new();
    let mut use_rayon = false;
    let mut format: Option<FormatSpec> = None;
    let mut state_machine: Option<StateMachineSpec> = None;
    let mut sample_fixtures = Vec::new();
    let mut seen_fixtures = HashSet::new();

    for (idx, input) in inputs.iter().enumerate() {
        let report = input.spec.validate(None);
        if !report.valid {
            for err in report.errors {
                errors.push(format!("Source '{}' invalid: {err}", input.source_name));
            }
            continue;
        }
        let id_map = evidence_id_maps.map(|m| &m[idx]);
        use_rayon |= input.spec.use_rayon;

        let chosen: Vec<&CapabilitySpec> = if input.selected_capabilities.is_empty() {
            input.spec.capabilities.iter().collect()
        } else {
            let mut list = Vec::new();
            for selector in &input.selected_capabilities {
                if let Some(found) = input
                    .spec
                    .capabilities
                    .iter()
                    .find(|c| c.id == *selector || c.name == *selector)
                {
                    list.push(found);
                } else {
                    errors.push(format!(
                        "Selected capability '{}' not found in source '{}'",
                        selector, input.source_name
                    ));
                }
            }
            list
        };

        let mut selected_names = Vec::new();
        for cap in chosen {
            selected_names.push(cap.name.clone());
            let mut cloned = cap.clone();
            if cloned.source_target.is_none() {
                cloned.source_target = Some(input.source_name.clone());
            }
            cloned.evidence_ids = map_ids(&cloned.evidence_ids, id_map);
            for ev in &cloned.evidence_ids {
                required_evidence_ids.insert(ev.clone());
            }

            if !used_cap_names.insert(cloned.name.clone()) {
                let prefix = sanitize_ident_prefix(&input.source_name);
                cloned.name = format!("{prefix}_{}", cloned.name);
                used_cap_names.insert(cloned.name.clone());
            }
            if !used_cap_ids.insert(cloned.id.clone()) {
                cloned.id = format!("T{}-{}", idx + 1, cloned.id);
                used_cap_ids.insert(cloned.id.clone());
            }
            capabilities.push(cloned);
        }

        if input.include_format && format.is_none() {
            if let Some(src_fmt) = &input.spec.format {
                let mut f = src_fmt.clone();
                for field in &mut f.header_fields {
                    field.evidence_id = map_one(&field.evidence_id, id_map);
                    required_evidence_ids.insert(field.evidence_id.clone());
                }
                for bit in &mut f.flag_bits {
                    bit.evidence_id = map_one(&bit.evidence_id, id_map);
                    required_evidence_ids.insert(bit.evidence_id.clone());
                }
                for sig in &mut f.signature_checks {
                    sig.evidence_id = map_one(&sig.evidence_id, id_map);
                    required_evidence_ids.insert(sig.evidence_id.clone());
                }
                for region in &mut f.nested_regions {
                    region.evidence_id = map_one(&region.evidence_id, id_map);
                    required_evidence_ids.insert(region.evidence_id.clone());
                    for rf in &mut region.fields {
                        rf.evidence_id = map_one(&rf.evidence_id, id_map);
                        required_evidence_ids.insert(rf.evidence_id.clone());
                    }
                }
                for table in &mut f.entry_tables {
                    table.evidence_id = map_one(&table.evidence_id, id_map);
                    required_evidence_ids.insert(table.evidence_id.clone());
                    for tf in &mut table.fields {
                        tf.evidence_id = map_one(&tf.evidence_id, id_map);
                        required_evidence_ids.insert(tf.evidence_id.clone());
                    }
                }
                for st in &mut f.string_tables {
                    st.evidence_id = map_one(&st.evidence_id, id_map);
                    required_evidence_ids.insert(st.evidence_id.clone());
                }
                format = Some(f);
            }
            for fixture in &input.spec.sample_fixtures {
                if seen_fixtures.insert(fixture.clone()) {
                    sample_fixtures.push(fixture.clone());
                }
            }
        }

        if input.include_state_machine && state_machine.is_none() {
            if let Some(src_sm) = &input.spec.state_machine {
                let mut sm = src_sm.clone();
                for tr in &mut sm.transitions {
                    tr.evidence_id = map_one(&tr.evidence_id, id_map);
                    required_evidence_ids.insert(tr.evidence_id.clone());
                }
                state_machine = Some(sm);
            }
        }

        for ev in &input.spec.required_evidence_ids {
            if input.selected_capabilities.is_empty() || format.is_some() || state_machine.is_some()
            {
                required_evidence_ids.insert(map_one(ev, id_map));
            }
        }

        for unk in &input.spec.unknowns {
            let scoped = if inputs.len() == 1 {
                unk.clone()
            } else {
                format!("[{}] {}", input.source_name, unk)
            };
            if !unknowns.contains(&scoped) {
                unknowns.push(scoped);
            }
        }

        blend_sources.push(BlendSourceSpec {
            source_name: input.source_name.clone(),
            spec_path: input.spec_path.clone(),
            selected_capabilities: selected_names,
            include_format: input.include_format,
            include_state_machine: input.include_state_machine,
        });
    }

    if !errors.is_empty() {
        return Err(CodegenError::Validation(errors));
    }

    let blended = SpecManifest {
        spec_version: SPEC_SCHEMA_VERSION.to_string(),
        crate_name: crate_name.into(),
        crate_kind,
        description: description.into(),
        evidence_ledger_sha256,
        required_evidence_ids: required_evidence_ids.into_iter().collect(),
        clean_room: CleanRoomAttestation {
            clean_room_only: true,
            no_proprietary_source: true,
            no_drm_bypass: true,
            zero_telemetry: true,
        },
        use_rayon,
        blend_sources,
        format,
        state_machine,
        capabilities,
        custom_features: custom_features.to_vec(),
        preview,
        sample_fixtures,
        transformation: inputs.first().and_then(|i| i.spec.transformation.clone()),
        unknowns,
    };

    let final_report = blended.validate(None);
    if !final_report.valid {
        return Err(CodegenError::Validation(final_report.errors));
    }
    Ok(blended)
}

fn map_one(ev: &str, map: Option<&BTreeMap<String, String>>) -> String {
    map.and_then(|m| m.get(ev))
        .cloned()
        .unwrap_or_else(|| ev.to_string())
}

fn map_ids(ids: &[String], map: Option<&BTreeMap<String, String>>) -> Vec<String> {
    ids.iter().map(|id| map_one(id, map)).collect()
}

fn sanitize_ident_prefix(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() || trimmed.as_bytes()[0].is_ascii_digit() {
        format!("src_{trimmed}")
    } else {
        trimmed.to_string()
    }
}
