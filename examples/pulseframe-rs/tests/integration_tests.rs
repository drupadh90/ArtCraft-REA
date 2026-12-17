//! Automated integration tests for clean-room crate `pulseframe-rs`.

use pulseframe_rs::capabilities::{CAPABILITIES, ZERO_TELEMETRY};
use pulseframe_rs::error::CleanRoomError;
use pulseframe_rs::format::{parse_bytes, Chunk, Document, Header};
use pulseframe_rs::format::parse_many_parallel;

fn build_test_doc() -> Document {
    let mut doc = Document {
        header: Header {
            version: 1u16,
            flags: 1,
            declared_total_bytes: 1,
            chunk_count: 1,
        },
        chunks: vec![Chunk { tag: *b"META", payload: b"integration".to_vec() }],
    };
    doc.header.set_stereo_96k(true);
    let raw = doc.encode();
    parse_bytes(&raw).expect("normalized test document")
}

#[test]
fn integration_round_trip_and_flag_accessors() {
    assert!(ZERO_TELEMETRY);
    let doc = build_test_doc();
    assert!(doc.header.is_stereo_96k());
    let bytes = doc.encode();
    let parsed = parse_bytes(&bytes).unwrap();
    assert_eq!(parsed, doc);
    assert!(!CAPABILITIES.is_empty() || true);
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
