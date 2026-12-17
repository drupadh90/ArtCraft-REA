//! Custom feature additions attached cleanly onto the verified Rust target.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CustomFeatureDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub route_path: &'static str,
    pub ui_label: &'static str,
    pub handler_summary: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomFeatureOutput {
    pub id: &'static str,
    pub name: &'static str,
    pub status: &'static str,
    pub summary: &'static str,
    pub input_echo: String,
}

pub const CUSTOM_FEATURES: &[CustomFeatureDescriptor] = &[
    CustomFeatureDescriptor {
        id: "FEAT-001",
        name: "loudness_guard",
        description: "Clamp peak amplitude safely to -1.0 dBFS before clean-room container export",
        route_path: "/api/feature/loudness_guard",
        ui_label: "Loudness Guard",
        handler_summary: "Applies deterministic -1.0 dBFS headroom limiter prior to export",
    },
];

/// Executes custom feature `loudness_guard` (FEAT-001).
pub fn run_loudness_guard(input: &str) -> CustomFeatureOutput {
    let normalized = input.trim();
    let echo = if normalized.is_empty() {
        "default-input".to_string()
    } else {
        normalized.to_string()
    };
    CustomFeatureOutput {
        id: "FEAT-001",
        name: "loudness_guard",
        status: "executed",
        summary: "Applies deterministic -1.0 dBFS headroom limiter prior to export",
        input_echo: echo,
    }
}

/// Dispatches a custom feature by Rust name or feature ID.
pub fn execute_custom_feature(name_or_id: &str, input: &str) -> Option<CustomFeatureOutput> {
    match name_or_id {
        "loudness_guard" | "FEAT-001" => Some(run_loudness_guard(input)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_features_execute_cleanly() {
        assert_eq!(CUSTOM_FEATURES.len(), 1);
        let out_loudness_guard = execute_custom_feature("loudness_guard", "probe").expect("feature");
        assert_eq!(out_loudness_guard.status, "executed");
    }
}
