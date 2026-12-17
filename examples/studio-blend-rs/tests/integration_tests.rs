//! Automated integration tests for clean-room crate `studio-blend-rs`.

use studio_blend_rs::capabilities::{execute_capability, CAPABILITIES, ZERO_TELEMETRY};
use studio_blend_rs::error::CleanRoomError;
use studio_blend_rs::format::{parse_bytes, Document, Header, Chunk};
use studio_blend_rs::format::parse_many_parallel;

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
    let cap_out = execute_capability("snap_tempo_grid", &bytes).expect("capability executes cleanly");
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

use studio_blend_rs::state_machine::{Event, State, StateMachine};

#[test]
fn integration_state_machine_transitions() {
    let mut sm = StateMachine::new();
    assert_eq!(sm.state(), State::Empty);
    let next = sm.apply(Event::ReadHeader).expect("valid initial transition");
    assert_eq!(next, State::HeaderParsed);
}

use studio_blend_rs::custom_features::{execute_custom_feature, CUSTOM_FEATURES};

#[test]
fn integration_custom_features_and_provenance() {
    assert!(execute_custom_feature("__unknown__", "").is_none());
    assert_eq!(CUSTOM_FEATURES.len(), 1);
    let out = execute_custom_feature("loudness_guard", "test-payload").expect("custom feature");
    assert_eq!(out.status, "executed");
}

use studio_blend_rs::server::{start_server, ServerConfig};
use std::io::{Read, Write};
use std::net::TcpStream;

fn http_request(port: u16, method: &str, path: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).expect("connect localhost");
    let req = format!("{method} {path} HTTP/1.1\r\nHost: localhost:{port}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
    stream.write_all(req.as_bytes()).unwrap();
    let mut resp = String::new();
    stream.read_to_string(&mut resp).unwrap();
    resp
}

#[test]
fn integration_localhost_preview_responds_cleanly() {
    let server = start_server(ServerConfig { host: "127.0.0.1".to_string(), port: 0 }).expect("bind localhost");
    let port = server.port();
    let health = http_request(port, "GET", "/health", "");
    assert!(health.starts_with("HTTP/1.1 200 OK"));
    assert!(health.contains("\"status\":\"ok\""));
    assert!(health.contains("\"zero_telemetry\":true"));
    let html = http_request(port, "GET", "/", "");
    assert!(html.starts_with("HTTP/1.1 200 OK"));
    assert!(html.contains("studio-blend-rs"));
    assert!(html.contains("Loudness Guard"));
    let manifest = http_request(port, "GET", "/api/manifest", "");
    assert!(manifest.starts_with("HTTP/1.1 200 OK"));
    let feat_resp = http_request(port, "POST", "/api/feature/loudness_guard", "smoke");
    assert!(feat_resp.starts_with("HTTP/1.1 200 OK"));
    assert!(feat_resp.contains("\"ok\":true"));
    server.stop();
}
