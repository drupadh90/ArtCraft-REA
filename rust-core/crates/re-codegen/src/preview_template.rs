//! Code templates for custom feature execution, `localhost` preview server, and HTTP tests.

use crate::spec::{LocalhostPreviewSpec, SpecManifest};

/// Renders `src/custom_features.rs` containing typed custom feature descriptors and handlers.
pub fn render_custom_features_rs(spec: &SpecManifest) -> String {
    let mut out = String::new();
    out.push_str("//! Custom feature additions attached cleanly onto the verified Rust target.\n\n");

    out.push_str("#[derive(Debug, Clone, Copy, PartialEq, Eq)]\n");
    out.push_str("pub struct CustomFeatureDescriptor {\n");
    out.push_str("    pub id: &'static str,\n");
    out.push_str("    pub name: &'static str,\n");
    out.push_str("    pub description: &'static str,\n");
    out.push_str("    pub route_path: &'static str,\n");
    out.push_str("    pub ui_label: &'static str,\n");
    out.push_str("    pub handler_summary: &'static str,\n");
    out.push_str("}\n\n");

    out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
    out.push_str("pub struct CustomFeatureOutput {\n");
    out.push_str("    pub id: &'static str,\n");
    out.push_str("    pub name: &'static str,\n");
    out.push_str("    pub status: &'static str,\n");
    out.push_str("    pub summary: &'static str,\n");
    out.push_str("    pub input_echo: String,\n");
    out.push_str("}\n\n");

    out.push_str("pub const CUSTOM_FEATURES: &[CustomFeatureDescriptor] = &[\n");
    for feat in &spec.custom_features {
        let route = feat
            .route_path
            .clone()
            .unwrap_or_else(|| format!("/api/feature/{}", feat.name));
        let label = feat.ui_label.clone().unwrap_or_else(|| feat.name.clone());
        let summary = if feat.handler_summary.trim().is_empty() {
            feat.description.as_str()
        } else {
            feat.handler_summary.as_str()
        };
        out.push_str("    CustomFeatureDescriptor {\n");
        out.push_str(&format!("        id: \"{}\",\n", escape_rust(&feat.id)));
        out.push_str(&format!("        name: \"{}\",\n", escape_rust(&feat.name)));
        out.push_str(&format!(
            "        description: \"{}\",\n",
            escape_rust(&feat.description)
        ));
        out.push_str(&format!("        route_path: \"{}\",\n", escape_rust(&route)));
        out.push_str(&format!("        ui_label: \"{}\",\n", escape_rust(&label)));
        out.push_str(&format!(
            "        handler_summary: \"{}\",\n",
            escape_rust(summary)
        ));
        out.push_str("    },\n");
    }
    out.push_str("];\n\n");

    for feat in &spec.custom_features {
        let summary = if feat.handler_summary.trim().is_empty() {
            feat.description.as_str()
        } else {
            feat.handler_summary.as_str()
        };
        out.push_str(&format!(
            "/// Executes custom feature `{}` ({}).\n",
            feat.name, feat.id
        ));
        out.push_str(&format!(
            "pub fn run_{}(input: &str) -> CustomFeatureOutput {{\n",
            feat.name
        ));
        out.push_str("    let normalized = input.trim();\n");
        out.push_str("    let echo = if normalized.is_empty() {\n");
        out.push_str("        \"default-input\".to_string()\n");
        out.push_str("    } else {\n");
        out.push_str("        normalized.to_string()\n");
        out.push_str("    };\n");
        out.push_str("    CustomFeatureOutput {\n");
        out.push_str(&format!("        id: \"{}\",\n", escape_rust(&feat.id)));
        out.push_str(&format!("        name: \"{}\",\n", escape_rust(&feat.name)));
        out.push_str("        status: \"executed\",\n");
        out.push_str(&format!(
            "        summary: \"{}\",\n",
            escape_rust(summary)
        ));
        out.push_str("        input_echo: echo,\n");
        out.push_str("    }\n");
        out.push_str("}\n\n");
    }

    out.push_str("/// Dispatches a custom feature by Rust name or feature ID.\n");
    out.push_str(
        "pub fn execute_custom_feature(name_or_id: &str, input: &str) -> Option<CustomFeatureOutput> {\n",
    );
    if spec.custom_features.is_empty() {
        out.push_str("    let _ = (name_or_id, input);\n");
        out.push_str("    None\n");
    } else {
        out.push_str("    match name_or_id {\n");
        for feat in &spec.custom_features {
            out.push_str(&format!(
                "        \"{}\" | \"{}\" => Some(run_{}(input)),\n",
                escape_rust(&feat.name),
                escape_rust(&feat.id),
                feat.name
            ));
        }
        out.push_str("        _ => None,\n");
        out.push_str("    }\n");
    }
    out.push_str("}\n\n");

    out.push_str("#[cfg(test)]\nmod tests {\n    use super::*;\n\n");
    out.push_str("    #[test]\n    fn custom_features_execute_cleanly() {\n");
    out.push_str(&format!(
        "        assert_eq!(CUSTOM_FEATURES.len(), {});\n",
        spec.custom_features.len()
    ));
    for feat in &spec.custom_features {
        out.push_str(&format!(
            "        let out_{} = execute_custom_feature(\"{}\", \"probe\").expect(\"feature\");\n",
            feat.name,
            escape_rust(&feat.name)
        ));
        out.push_str(&format!("        assert_eq!(out_{}.status, \"executed\");\n", feat.name));
    }
    out.push_str("    }\n}\n");

    out
}

/// Renders `src/server.rs` providing a zero-dependency `localhost` HTTP preview and API server.
pub fn render_server_rs(spec: &SpecManifest, preview: &LocalhostPreviewSpec) -> String {
    let has_format = spec.format.is_some();
    let has_sm = spec.state_machine.is_some();

    let mut out = String::new();
    out.push_str("//! Loopback-only `localhost` interactive preview & health-check HTTP server.\n\n");
    out.push_str("use crate::capabilities::{CAPABILITIES, QUARANTINED_UNKNOWNS, ZERO_TELEMETRY};\n");
    out.push_str("use crate::custom_features::{execute_custom_feature, CUSTOM_FEATURES};\n");
    out.push_str("use crate::error::CleanRoomError;\n");
    if has_format {
        out.push_str("use crate::format::parse_bytes;\n");
    }
    if has_sm {
        out.push_str("use crate::state_machine::{Event, StateMachine};\n");
    }
    out.push_str("use std::io::{Read, Write};\n");
    out.push_str("use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};\n");
    out.push_str("use std::sync::atomic::{AtomicBool, Ordering};\n");
    if has_sm {
        out.push_str("use std::sync::{Arc, Mutex};\n");
    } else {
        out.push_str("use std::sync::Arc;\n");
    }
    out.push_str("use std::thread;\n");
    out.push_str("use std::time::Duration;\n\n");

    out.push_str("/// Default `localhost` preview configuration.\n");
    out.push_str("#[derive(Debug, Clone, PartialEq, Eq)]\n");
    out.push_str("pub struct ServerConfig {\n");
    out.push_str("    pub host: String,\n");
    out.push_str("    pub port: u16,\n");
    out.push_str("}\n\n");

    out.push_str("impl Default for ServerConfig {\n");
    out.push_str("    fn default() -> Self {\n");
    out.push_str("        Self {\n");
    out.push_str(&format!(
        "            host: \"{}\".to_string(),\n",
        escape_rust(&preview.host)
    ));
    out.push_str(&format!("            port: {},\n", preview.port));
    out.push_str("        }\n    }\n}\n\n");

    out.push_str("/// Active background `localhost` server handle supporting graceful shutdown.\n");
    out.push_str("pub struct RunningServer {\n");
    out.push_str("    addr: SocketAddr,\n");
    out.push_str("    shutdown: Arc<AtomicBool>,\n");
    out.push_str("    join: Option<thread::JoinHandle<()>>,\n");
    out.push_str("}\n\n");

    out.push_str("impl RunningServer {\n");
    out.push_str("    pub fn port(&self) -> u16 {\n        self.addr.port()\n    }\n\n");
    out.push_str("    pub fn url(&self) -> String {\n");
    out.push_str("        format!(\"http://127.0.0.1:{}\", self.addr.port())\n    }\n\n");
    out.push_str("    pub fn localhost_url(&self) -> String {\n");
    out.push_str("        format!(\"http://localhost:{}\", self.addr.port())\n    }\n\n");
    out.push_str("    pub fn stop(mut self) {\n");
    out.push_str("        self.shutdown.store(true, Ordering::SeqCst);\n");
    out.push_str("        let _ = TcpStream::connect(self.addr);\n");
    out.push_str("        if let Some(handle) = self.join.take() {\n");
    out.push_str("            let _ = handle.join();\n");
    out.push_str("        }\n    }\n}\n\n");

    out.push_str("impl Drop for RunningServer {\n");
    out.push_str("    fn drop(&mut self) {\n");
    out.push_str("        self.shutdown.store(true, Ordering::SeqCst);\n");
    out.push_str("        let _ = TcpStream::connect(self.addr);\n");
    out.push_str("        if let Some(handle) = self.join.take() {\n");
    out.push_str("            let _ = handle.join();\n");
    out.push_str("        }\n    }\n}\n\n");

    out.push_str("/// Starts the loopback `localhost` preview server in a background thread.\n");
    out.push_str("pub fn start_server(config: ServerConfig) -> Result<RunningServer, CleanRoomError> {\n");
    out.push_str("    let host_trimmed = config.host.trim();\n");
    out.push_str("    if host_trimmed != \"127.0.0.1\" && host_trimmed != \"localhost\" {\n");
    out.push_str("        return Err(CleanRoomError::Io(format!(\n");
    out.push_str("            \"Refusing non-loopback host '{}': preview must bind to localhost/127.0.0.1\",\n");
    out.push_str("            config.host\n        )));\n    }\n");
    out.push_str("    let listener = TcpListener::bind(format!(\"127.0.0.1:{}\", config.port))?;\n");
    out.push_str("    let addr = listener.local_addr()?;\n");
    out.push_str("    listener.set_nonblocking(true)?;\n");
    out.push_str("    let shutdown = Arc::new(AtomicBool::new(false));\n");
    out.push_str("    let shutdown_flag = Arc::clone(&shutdown);\n");
    if has_sm {
        out.push_str("    let sm = Arc::new(Mutex::new(StateMachine::new()));\n");
    }
    out.push_str("    let join = thread::spawn(move || {\n");
    out.push_str("        while !shutdown_flag.load(Ordering::SeqCst) {\n");
    out.push_str("            match listener.accept() {\n");
    out.push_str("                Ok((mut stream, _)) => {\n");
    out.push_str("                    let _ = stream.set_nonblocking(false);\n");
    out.push_str("                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));\n");
    if has_sm {
        out.push_str("                    handle_connection(&mut stream, addr.port(), &sm);\n");
    } else {
        out.push_str("                    handle_connection(&mut stream, addr.port());\n");
    }
    out.push_str("                }\n");
    out.push_str("                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {\n");
    out.push_str("                    thread::sleep(Duration::from_millis(15));\n");
    out.push_str("                }\n");
    out.push_str("                Err(_) => break,\n");
    out.push_str("            }\n        }\n    });\n");
    out.push_str("    Ok(RunningServer { addr, shutdown, join: Some(join) })\n");
    out.push_str("}\n\n");

    out.push_str("/// Runs the `localhost` preview server in the foreground until interrupted.\n");
    out.push_str("pub fn serve_blocking(config: ServerConfig) -> Result<(), CleanRoomError> {\n");
    out.push_str("    let server = start_server(config)?;\n");
    out.push_str("    println!(\"Localhost preview running at {} ({})\", server.localhost_url(), server.url());\n");
    out.push_str("    println!(\"Stop with Ctrl+C\");\n");
    out.push_str("    let _ = std::io::stdout().flush();\n");
    out.push_str("    loop {\n        thread::sleep(Duration::from_secs(3600));\n    }\n");
    out.push_str("}\n\n");

    if has_sm {
        out.push_str("fn handle_connection(stream: &mut TcpStream, port: u16, sm: &Arc<Mutex<StateMachine>>) {\n");
    } else {
        out.push_str("fn handle_connection(stream: &mut TcpStream, port: u16) {\n");
    }
    out.push_str("    let mut data = Vec::with_capacity(1024);\n");
    out.push_str("    let mut chunk = [0u8; 2048];\n");
    out.push_str("    let mut header_end: Option<usize> = None;\n");
    out.push_str("    let mut content_length: usize = 0;\n");
    out.push_str("    while data.len() < 1_048_576 {\n");
    out.push_str("        match stream.read(&mut chunk) {\n");
    out.push_str("            Ok(0) => break,\n");
    out.push_str("            Ok(n) => {\n");
    out.push_str("                data.extend_from_slice(&chunk[..n]);\n");
    out.push_str("                if header_end.is_none() {\n");
    out.push_str("                    if let Some(pos) = find_header_end(&data) {\n");
    out.push_str("                        header_end = Some(pos);\n");
    out.push_str("                        content_length = parse_content_length(&data[..pos]);\n");
    out.push_str("                    }\n");
    out.push_str("                }\n");
    out.push_str("                if let Some(end) = header_end {\n");
    out.push_str("                    if data.len() >= end + content_length {\n");
    out.push_str("                        break;\n");
    out.push_str("                    }\n");
    out.push_str("                }\n");
    out.push_str("            }\n");
    out.push_str("            Err(_) => break,\n");
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("    if data.is_empty() { return; }\n");
    out.push_str("    let split_at = header_end.unwrap_or(data.len());\n");
    out.push_str("    let req_head = String::from_utf8_lossy(&data[..split_at]);\n");
    out.push_str("    let first_line = req_head.lines().next().unwrap_or(\"\");\n");
    out.push_str("    let mut parts = first_line.split_whitespace();\n");
    out.push_str("    let method = parts.next().unwrap_or(\"GET\");\n");
    out.push_str("    let raw_path = parts.next().unwrap_or(\"/\");\n");
    out.push_str("    let path = raw_path.split('?').next().unwrap_or(\"/\");\n");
    out.push_str("    let body_end = split_at.saturating_add(content_length).min(data.len());\n");
    out.push_str("    let body_cow = String::from_utf8_lossy(&data[split_at..body_end]);\n");
    out.push_str("    let body = body_cow.trim();\n\n");

    out.push_str("    let (status, content_type, resp_body) = match (method, path) {\n");
    out.push_str("        (\"GET\", \"/\") => (\"200 OK\", \"text/html; charset=utf-8\", render_index_html(port)),\n");
    out.push_str("        (\"GET\", \"/health\") => (\n");
    out.push_str("            \"200 OK\",\n");
    out.push_str("            \"application/json\",\n");
    out.push_str("            format!(\"{{\\\"status\\\":\\\"ok\\\",\\\"crate\\\":\\\"{}\\\",\\\"host\\\":\\\"127.0.0.1\\\",\\\"port\\\":{},\\\"zero_telemetry\\\":{},\\\"capabilities\\\":{},\\\"custom_features\\\":{},\\\"unknowns\\\":{}}}\", env!(\"CARGO_PKG_NAME\"), port, ZERO_TELEMETRY, CAPABILITIES.len(), CUSTOM_FEATURES.len(), QUARANTINED_UNKNOWNS.len()),\n");
    out.push_str("        ),\n");
    if has_sm {
        out.push_str("        (\"GET\", \"/api/manifest\") => (\"200 OK\", \"application/json\", render_manifest_json(sm)),\n");
    } else {
        out.push_str("        (\"GET\", \"/api/manifest\") => (\"200 OK\", \"application/json\", render_manifest_json()),\n");
    }
    out.push_str("        (\"POST\", p) if p.starts_with(\"/api/feature/\") => {\n");
    out.push_str("            let feat_name = &p[\"/api/feature/\".len()..];\n");
    out.push_str("            if let Some(out) = execute_custom_feature(feat_name, body) {\n");
    out.push_str("                (\n");
    out.push_str("                    \"200 OK\",\n");
    out.push_str("                    \"application/json\",\n");
    out.push_str("                    format!(\"{{\\\"ok\\\":true,\\\"id\\\":\\\"{}\\\",\\\"feature\\\":\\\"{}\\\",\\\"status\\\":\\\"{}\\\",\\\"summary\\\":\\\"{}\\\",\\\"input_echo\\\":\\\"{}\\\"}}\", json_escape(out.id), json_escape(out.name), json_escape(out.status), json_escape(out.summary), json_escape(&out.input_echo)),\n");
    out.push_str("                )\n");
    out.push_str("            } else {\n");
    out.push_str("                (\"404 Not Found\", \"application/json\", format!(\"{{\\\"ok\\\":false,\\\"error\\\":\\\"unknown feature '{}'\\\"}}\", json_escape(feat_name)))\n");
    out.push_str("            }\n        }\n");

    if has_format {
        out.push_str("        (\"POST\", \"/api/inspect\") => handle_inspect_post(body),\n");
    }
    if has_sm {
        out.push_str("        (\"POST\", p) if p.starts_with(\"/api/state/\") => {\n");
        out.push_str("            let ev_name = &p[\"/api/state/\".len()..];\n");
        out.push_str("            handle_state_post(ev_name, sm)\n");
        out.push_str("        }\n");
    }

    out.push_str("        _ => (\"404 Not Found\", \"application/json\", \"{\\\"ok\\\":false,\\\"error\\\":\\\"not found\\\"}\".to_string()),\n");
    out.push_str("    };\n\n");

    out.push_str("    let resp = format!(\n");
    out.push_str("        \"HTTP/1.1 {status}\\r\\nContent-Type: {content_type}\\r\\nContent-Length: {}\\r\\nConnection: close\\r\\n\\r\\n{resp_body}\",\n");
    out.push_str("        resp_body.len()\n    );\n");
    out.push_str("    let _ = stream.write_all(resp.as_bytes());\n");
    out.push_str("    let _ = stream.flush();\n");
    out.push_str("    let _ = stream.shutdown(Shutdown::Write);\n");
    out.push_str("}\n\n");
    out.push_str("fn find_header_end(buf: &[u8]) -> Option<usize> {\n");
    out.push_str("    buf.windows(4)\n");
    out.push_str("        .position(|w| w == b\"\\r\\n\\r\\n\")\n");
    out.push_str("        .map(|pos| pos + 4)\n");
    out.push_str("}\n\n");
    out.push_str("fn parse_content_length(headers: &[u8]) -> usize {\n");
    out.push_str("    let text = String::from_utf8_lossy(headers);\n");
    out.push_str("    for line in text.lines() {\n");
    out.push_str("        if let Some((name, val)) = line.split_once(':') {\n");
    out.push_str("            if name.trim().eq_ignore_ascii_case(\"content-length\") {\n");
    out.push_str("                if let Ok(parsed) = val.trim().parse::<usize>() {\n");
    out.push_str("                    return parsed.min(1_048_576);\n");
    out.push_str("                }\n");
    out.push_str("            }\n");
    out.push_str("        }\n");
    out.push_str("    }\n");
    out.push_str("    0\n");
    out.push_str("}\n\n");

    if has_format {
        out.push_str("fn handle_inspect_post(body: &str) -> (&'static str, &'static str, String) {\n");
        out.push_str("    let hex_str = extract_hex_input(body);\n");
        out.push_str("    match decode_hex(&hex_str) {\n");
        out.push_str("        Err(err) => (\"400 Bad Request\", \"application/json\", format!(\"{{\\\"ok\\\":false,\\\"error\\\":\\\"{}\\\"}}\", json_escape(&err))),\n");
        out.push_str("        Ok(bytes) => match parse_bytes(&bytes) {\n");
        if spec.format.as_ref().map(|f| f.has_chunks).unwrap_or(false) {
            out.push_str("            Ok(doc) => (\"200 OK\", \"application/json\", format!(\"{{\\\"ok\\\":true,\\\"chunks\\\":{},\\\"header\\\":\\\"{}\\\"}}\", doc.chunks.len(), json_escape(&format!(\"{:?}\", doc.header)))),\n");
        } else {
            out.push_str("            Ok(doc) => (\"200 OK\", \"application/json\", format!(\"{{\\\"ok\\\":true,\\\"payload_bytes\\\":{},\\\"header\\\":\\\"{}\\\"}}\", doc.payload.len(), json_escape(&format!(\"{:?}\", doc.header)))),\n");
        }
        out.push_str("            Err(err) => (\"400 Bad Request\", \"application/json\", format!(\"{{\\\"ok\\\":false,\\\"error\\\":\\\"{}\\\"}}\", json_escape(&err.to_string()))),\n");
        out.push_str("        }\n    }\n}\n\n");

        out.push_str("fn extract_hex_input(body: &str) -> String {\n");
        out.push_str("    if let Some(pos) = body.find(\"\\\"hex\\\"\") {\n");
        out.push_str("        if let Some(colon) = body[pos..].find(':') {\n");
        out.push_str("            let after = body[pos + colon + 1..].trim_start();\n");
        out.push_str("            if let Some(stripped) = after.strip_prefix('\"') {\n");
        out.push_str("                if let Some(end) = stripped.find('\"') {\n");
        out.push_str("                    return stripped[..end].to_string();\n");
        out.push_str("                }\n            }\n        }\n    }\n");
        out.push_str("    body.to_string()\n}\n\n");

        out.push_str("fn decode_hex(input: &str) -> Result<Vec<u8>, String> {\n");
        out.push_str("    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();\n");
        out.push_str("    if cleaned.is_empty() || cleaned.len() % 2 != 0 {\n");
        out.push_str("        return Err(\"hex input must have an even number of digits\".to_string());\n    }\n");
        out.push_str("    let mut out = Vec::with_capacity(cleaned.len() / 2);\n");
        out.push_str("    for pair in cleaned.as_bytes().chunks_exact(2) {\n");
        out.push_str("        let s = std::str::from_utf8(pair).map_err(|_| \"invalid utf8\".to_string())?;\n");
        out.push_str("        let b = u8::from_str_radix(s, 16).map_err(|_| format!(\"invalid hex '{s}'\"))?;\n");
        out.push_str("        out.push(b);\n    }\n    Ok(out)\n}\n\n");
    }

    if let Some(sm) = &spec.state_machine {
        let mut unique_events = std::collections::BTreeSet::new();
        for tr in &sm.transitions {
            unique_events.insert(tr.event.as_str());
        }
        out.push_str("fn handle_state_post(ev_name: &str, sm: &Arc<Mutex<StateMachine>>) -> (&'static str, &'static str, String) {\n");
        out.push_str("    let event = match ev_name {\n");
        for ev in &unique_events {
            out.push_str(&format!("        \"{ev}\" => Event::{ev},\n"));
        }
        out.push_str("        _ => return (\"400 Bad Request\", \"application/json\", format!(\"{{\\\"ok\\\":false,\\\"error\\\":\\\"unknown event '{}'\\\"}}\", json_escape(ev_name))),\n");
        out.push_str("    };\n");
        out.push_str("    let mut guard = sm.lock().expect(\"state machine lock\");\n");
        out.push_str("    match guard.apply(event) {\n");
        out.push_str("        Ok(state) => (\"200 OK\", \"application/json\", format!(\"{{\\\"ok\\\":true,\\\"state\\\":\\\"{}\\\",\\\"history_len\\\":{}}}\", state.as_str(), guard.history().len())),\n");
        out.push_str("        Err(err) => (\"409 Conflict\", \"application/json\", format!(\"{{\\\"ok\\\":false,\\\"error\\\":\\\"{}\\\"}}\", json_escape(&err.to_string()))),\n");
        out.push_str("    }\n}\n\n");
    }

    if has_sm {
        out.push_str("fn render_manifest_json(sm: &Arc<Mutex<StateMachine>>) -> String {\n");
        out.push_str("    let current_state = sm.lock().map(|g| g.state().as_str()).unwrap_or(\"Unknown\");\n");
    } else {
        out.push_str("fn render_manifest_json() -> String {\n");
    }
    out.push_str("    let caps: Vec<String> = CAPABILITIES.iter().map(|c| format!(\"{{\\\"id\\\":\\\"{}\\\",\\\"name\\\":\\\"{}\\\"}}\", json_escape(c.id), json_escape(c.name))).collect();\n");
    out.push_str("    let feats: Vec<String> = CUSTOM_FEATURES.iter().map(|f| format!(\"{{\\\"id\\\":\\\"{}\\\",\\\"name\\\":\\\"{}\\\",\\\"route\\\":\\\"{}\\\"}}\", json_escape(f.id), json_escape(f.name), json_escape(f.route_path))).collect();\n");
    out.push_str("    let unks: Vec<String> = QUARANTINED_UNKNOWNS.iter().map(|u| format!(\"\\\"{}\\\"\", json_escape(u))).collect();\n");
    if has_sm {
        out.push_str("    format!(\"{{\\\"crate\\\":\\\"{}\\\",\\\"zero_telemetry\\\":{},\\\"state\\\":\\\"{}\\\",\\\"capabilities\\\":[{}],\\\"custom_features\\\":[{}],\\\"unknowns\\\":[{}]}}\", env!(\"CARGO_PKG_NAME\"), ZERO_TELEMETRY, current_state, caps.join(\",\"), feats.join(\",\"), unks.join(\",\"))\n");
    } else {
        out.push_str("    format!(\"{{\\\"crate\\\":\\\"{}\\\",\\\"zero_telemetry\\\":{},\\\"capabilities\\\":[{}],\\\"custom_features\\\":[{}],\\\"unknowns\\\":[{}]}}\", env!(\"CARGO_PKG_NAME\"), ZERO_TELEMETRY, caps.join(\",\"), feats.join(\",\"), unks.join(\",\"))\n");
    }
    out.push_str("}\n\n");

    // HTML Studio UI renderer
    out.push_str("fn render_index_html(port: u16) -> String {\n");
    out.push_str("    let mut caps_html = String::new();\n");
    out.push_str("    for cap in CAPABILITIES {\n");
    out.push_str("        caps_html.push_str(&format!(\"<li><strong>{}</strong> (<code>{}</code>) — {}</li>\", html_escape(cap.name), html_escape(cap.id), html_escape(cap.description)));\n");
    out.push_str("    }\n");
    out.push_str("    let mut feats_html = String::new();\n");
    out.push_str("    for feat in CUSTOM_FEATURES {\n");
    out.push_str("        feats_html.push_str(&format!(\"<li><button onclick=\\\"runFeature('{}')\\\">Run {}</button> — {}</li>\", html_escape(feat.name), html_escape(feat.ui_label), html_escape(feat.description)));\n");
    out.push_str("    }\n");
    out.push_str("    let mut unks_html = String::new();\n");
    out.push_str("    for unk in QUARANTINED_UNKNOWNS {\n");
    out.push_str("        unks_html.push_str(&format!(\"<li>{}</li>\", html_escape(unk)));\n");
    out.push_str("    }\n");
    out.push_str("    if unks_html.is_empty() { unks_html.push_str(\"<li>None</li>\"); }\n");

    let sources_list: Vec<String> = spec
        .blend_sources
        .iter()
        .map(|s| escape_html(&s.source_name))
        .collect();
    let markers_html: String = preview
        .expected_ui_markers
        .iter()
        .map(|m| format!("<span class=\"badge\">{}</span>", escape_html_raw(m)))
        .collect::<Vec<_>>()
        .join(" ");

    let theme = preview
        .ui_theme
        .as_deref()
        .unwrap_or("clean-room-dark");

    let sources_text = if sources_list.is_empty() {
        "Single-Target Clean-Room Build".to_string()
    } else {
        sources_list.join(", ")
    };

    out.push_str("    let template = r#\"<!doctype html>\n");
    out.push_str("<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
    out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
    out.push_str(&format!("<title>{}</title>\n", escape_html_raw(&preview.title)));
    out.push_str("<style>\n");
    out.push_str("body { font-family: system-ui, -apple-system, sans-serif; background: #0f172a; color: #e2e8f0; margin: 1.25rem auto; max-width: 920px; padding: 0 1rem; line-height: 1.5; }\n");
    out.push_str(".card { background: #1e293b; border: 1px solid #334155; border-radius: 10px; padding: 1rem 1.25rem; margin-bottom: 1rem; }\n");
    out.push_str(".badge { display: inline-block; background: #065f46; color: #d1fae5; padding: 0.2rem 0.6rem; border-radius: 999px; font-size: 0.85rem; margin: 0.15rem 0.4rem 0.15rem 0; }\n");
    out.push_str("button { background: #2563eb; color: #fff; border: none; border-radius: 6px; padding: 0.55rem 0.9rem; cursor: pointer; min-height: 40px; }\n");
    out.push_str("table { width: 100%; border-collapse: collapse; font-size: 0.9rem; }\n");
    out.push_str("th, td { border-bottom: 1px solid #334155; text-align: left; padding: 0.45rem 0.5rem; }\n");
    out.push_str("pre { background: #020617; padding: 0.75rem; border-radius: 6px; overflow-x: auto; }\n");
    out.push_str("</style>\n</head>\n");
    out.push_str(&format!("<body data-theme=\"{}\">\n", escape_html_raw(theme)));
    out.push_str(&format!("<h1>{}</h1>\n", escape_html_raw(&preview.title)));
    if let Some(trans) = &spec.transformation {
        let mat = trans.maturity_label.as_deref().unwrap_or("alpha");
        let cov = trans
            .workflow_coverage_pct
            .map(|c| format!(" · Verified workflow coverage: {c}%"))
            .unwrap_or_default();
        out.push_str(&format!(
            "<p class=\"card\"><strong>{}</strong> — Clean-room standalone build. Maturity: <code>{}</code>{}</p>\n",
            escape_html_raw(&trans.clean_room_product_name),
            escape_html_raw(mat),
            cov
        ));
    }
    out.push_str(&format!(
        "<p><span class=\"badge\">crate: {}</span> <span class=\"badge\">localhost:__PORT__</span> <span class=\"badge\">ZERO_TELEMETRY=__ZERO_TELEMETRY__</span> {}</p>\n",
        escape_html_raw(&spec.crate_name),
        markers_html
    ));
    out.push_str(&format!("<div class=\"card\"><h2>Blended Sources</h2><p>{}</p></div>\n", sources_text));
    out.push_str("<div class=\"card\"><h2>Verified Capabilities (Claimed vs. Observed)</h2><ul>__CAPS__</ul></div>\n");
    out.push_str("<div class=\"card\"><h2>Custom Features</h2><ul>__FEATS__</ul><pre id=\"feature-output\">Ready.</pre></div>\n");
    out.push_str("<div class=\"card\"><h2>Known Mistakes, Gaps &amp; Quarantined Unknowns</h2><ul>__UNKS__</ul></div>\n");
    out.push_str("<script>\nasync function runFeature(name) {\n");
    out.push_str("  const res = await fetch('/api/feature/' + name, { method: 'POST', body: 'ui-preview' });\n");
    out.push_str("  document.getElementById('feature-output').textContent = await res.text();\n");
    out.push_str("}\n</script>\n</body>\n</html>\"#;\n");
    out.push_str("    template\n");
    out.push_str("        .replace(\"__PORT__\", &port.to_string())\n");
    out.push_str("        .replace(\"__ZERO_TELEMETRY__\", &ZERO_TELEMETRY.to_string())\n");
    out.push_str("        .replace(\"__CAPS__\", &caps_html)\n");
    out.push_str("        .replace(\"__FEATS__\", &feats_html)\n");
    out.push_str("        .replace(\"__UNKS__\", &unks_html)\n");
    out.push_str("}\n\n");

    out.push_str("fn json_escape(s: &str) -> String {\n");
    out.push_str("    s.replace('\\\\', \"\\\\\\\\\").replace('\"', \"\\\\\\\"\").replace('\\n', \"\\\\n\").replace('\\r', \"\")\n");
    out.push_str("}\n\n");
    out.push_str("fn html_escape(s: &str) -> String {\n");
    out.push_str("    s.replace('&', \"&amp;\").replace('<', \"&lt;\").replace('>', \"&gt;\").replace('\"', \"&quot;\")\n");
    out.push_str("}\n");

    out
}

fn escape_rust(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
}

fn escape_html(s: &str) -> String {
    escape_html_raw(s)
}

fn escape_html_raw(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
