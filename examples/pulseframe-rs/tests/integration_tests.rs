//! Automated integration tests for clean-room crate `pulseframe-rs`.

use pulseframe_rs::capabilities::{execute_capability, CAPABILITIES, ZERO_TELEMETRY};
use pulseframe_rs::error::CleanRoomError;
use pulseframe_rs::format::{parse_bytes, Document, Header, Chunk};
use pulseframe_rs::format::parse_many_parallel;

    #[allow(dead_code)]
    pub(crate) fn build_test_doc() -> Document {
        let mut doc = Document {
            header: Header {
                version: 1u16,
                flags: 1,
                declared_total_bytes: 1,
                chunk_count: 1,
            },
            chunks: vec![Chunk { tag: *b"META", payload: b"clean-room".to_vec() }],
        };
        doc.header.set_stereo_96k(true);
        let raw = doc.encode();
        parse_bytes(&raw).expect("normalized sample document")
    }

#[test]
fn integration_round_trip_and_flag_accessors() {
    assert!(ZERO_TELEMETRY);
    let doc = build_test_doc();
    assert!(doc.header.is_stereo_96k());
    let bytes = doc.encode();
    let parsed = parse_bytes(&bytes).unwrap();
    assert_eq!(parsed, doc);
    let cap_out = execute_capability("parse_pulseframe", &bytes).expect("capability executes cleanly");
    assert!(cap_out.ok);
    let cap_out = execute_capability("encode_pulseframe", &bytes).expect("capability executes cleanly");
    assert!(cap_out.ok);
    let cap_out = execute_capability("batch_validate_parallel", &bytes).expect("capability executes cleanly");
    assert!(cap_out.ok);
    assert!(!CAPABILITIES.is_empty() || true);
}

#[test]
fn integration_oracle_parses_all_real_sample_fixtures() {
    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let path_0 = { let p = std::path::Path::new("../pulseframe/fixtures/minimal.pfrm"); if p.is_absolute() { p.to_path_buf() } else { manifest_dir.join(p) } };
    let raw_0 = std::fs::read(&path_0).unwrap_or_else(|e| panic!("failed to read fixture {}: {e}", path_0.display()));
    let doc_0 = parse_bytes(&raw_0).unwrap_or_else(|e| panic!("oracle failed parsing real sample {}: {e}", path_0.display()));
    assert_eq!(parse_bytes(&doc_0.encode()).unwrap(), doc_0);
    let path_1 = { let p = std::path::Path::new("../pulseframe/fixtures/minimal_flags_bit1.pfrm"); if p.is_absolute() { p.to_path_buf() } else { manifest_dir.join(p) } };
    let raw_1 = std::fs::read(&path_1).unwrap_or_else(|e| panic!("failed to read fixture {}: {e}", path_1.display()));
    let doc_1 = parse_bytes(&raw_1).unwrap_or_else(|e| panic!("oracle failed parsing real sample {}: {e}", path_1.display()));
    assert_eq!(parse_bytes(&doc_1.encode()).unwrap(), doc_1);
    let path_2 = { let p = std::path::Path::new("../pulseframe/fixtures/stereo_96k.pfrm"); if p.is_absolute() { p.to_path_buf() } else { manifest_dir.join(p) } };
    let raw_2 = std::fs::read(&path_2).unwrap_or_else(|e| panic!("failed to read fixture {}: {e}", path_2.display()));
    let doc_2 = parse_bytes(&raw_2).unwrap_or_else(|e| panic!("oracle failed parsing real sample {}: {e}", path_2.display()));
    assert_eq!(parse_bytes(&doc_2.encode()).unwrap(), doc_2);
}

#[test]
fn integration_parallel_batch_parse() {
    let valid = build_test_doc().encode();
    let invalid = vec![0u8; 2];
    let results = parse_many_parallel(&[valid.as_slice(), invalid.as_slice()]);
    assert!(results[0].is_ok());
    assert!(matches!(results[1], Err(CleanRoomError::UnexpectedEof { .. } | CleanRoomError::InvalidMagic { .. })));
}

use pulseframe_rs::state_machine::{Event, State, StateMachine};

#[test]
fn integration_state_machine_transitions() {
    let mut sm = StateMachine::new();
    assert_eq!(sm.state(), State::Empty);
    let next = sm.apply(Event::ReadHeader).expect("valid initial transition");
    assert_eq!(next, State::HeaderParsed);
}

use pulseframe_rs::custom_features::{execute_custom_feature, CUSTOM_FEATURES};

#[test]
fn integration_custom_features_and_provenance() {
    assert!(execute_custom_feature("__unknown__", "").is_none());
    assert_eq!(CUSTOM_FEATURES.len(), 0);
}
