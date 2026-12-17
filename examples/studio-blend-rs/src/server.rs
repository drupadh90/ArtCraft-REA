//! Loopback-only `localhost` interactive preview & health-check HTTP server.

use crate::capabilities::{CAPABILITIES, QUARANTINED_UNKNOWNS, ZERO_TELEMETRY};
use crate::custom_features::{execute_custom_feature, CUSTOM_FEATURES};
use crate::error::CleanRoomError;
use crate::format::parse_bytes;
use crate::state_machine::{Event, StateMachine};
use std::io::{Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Default `localhost` preview configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 8787,
        }
    }
}

/// Active background `localhost` server handle supporting graceful shutdown.
pub struct RunningServer {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
    join: Option<thread::JoinHandle<()>>,
}

impl RunningServer {
    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.addr.port())
    }

    pub fn localhost_url(&self) -> String {
        format!("http://localhost:{}", self.addr.port())
    }

    pub fn stop(mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.addr);
        if let Some(handle) = self.join.take() {
            let _ = handle.join();
        }
    }
}

/// Starts the loopback `localhost` preview server in a background thread.
pub fn start_server(config: ServerConfig) -> Result<RunningServer, CleanRoomError> {
    let host_trimmed = config.host.trim();
    if host_trimmed != "127.0.0.1" && host_trimmed != "localhost" {
        return Err(CleanRoomError::Io(format!(
            "Refusing non-loopback host '{}': preview must bind to localhost/127.0.0.1",
            config.host
        )));
    }
    let listener = TcpListener::bind(format!("127.0.0.1:{}", config.port))?;
    let addr = listener.local_addr()?;
    listener.set_nonblocking(true)?;
    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_flag = Arc::clone(&shutdown);
    let sm = Arc::new(Mutex::new(StateMachine::new()));
    let join = thread::spawn(move || {
        while !shutdown_flag.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let _ = stream.set_nonblocking(false);
                    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
                    handle_connection(&mut stream, addr.port(), &sm);
                }
                Err(err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(15));
                }
                Err(_) => break,
            }
        }
    });
    Ok(RunningServer { addr, shutdown, join: Some(join) })
}

/// Runs the `localhost` preview server in the foreground until interrupted.
pub fn serve_blocking(config: ServerConfig) -> Result<(), CleanRoomError> {
    let server = start_server(config)?;
    println!("Localhost preview running at {} ({})", server.localhost_url(), server.url());
    println!("Stop with Ctrl+C");
    let _ = std::io::stdout().flush();
    loop {
        thread::sleep(Duration::from_secs(3600));
    }
}

fn handle_connection(stream: &mut TcpStream, port: u16, sm: &Arc<Mutex<StateMachine>>) {
    let mut data = Vec::with_capacity(1024);
    let mut chunk = [0u8; 2048];
    let mut header_end: Option<usize> = None;
    let mut content_length: usize = 0;
    while data.len() < 1_048_576 {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                data.extend_from_slice(&chunk[..n]);
                if header_end.is_none() {
                    if let Some(pos) = find_header_end(&data) {
                        header_end = Some(pos);
                        content_length = parse_content_length(&data[..pos]);
                    }
                }
                if let Some(end) = header_end {
                    if data.len() >= end + content_length {
                        break;
                    }
                }
            }
            Err(_) => break,
        }
    }
    if data.is_empty() { return; }
    let split_at = header_end.unwrap_or(data.len());
    let req_head = String::from_utf8_lossy(&data[..split_at]);
    let first_line = req_head.lines().next().unwrap_or("");
    let mut parts = first_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let raw_path = parts.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/");
    let body_end = split_at.saturating_add(content_length).min(data.len());
    let body_cow = String::from_utf8_lossy(&data[split_at..body_end]);
    let body = body_cow.trim();

    let (status, content_type, resp_body) = match (method, path) {
        ("GET", "/") => ("200 OK", "text/html; charset=utf-8", render_index_html(port)),
        ("GET", "/health") => (
            "200 OK",
            "application/json",
            format!("{{\"status\":\"ok\",\"crate\":\"{}\",\"host\":\"127.0.0.1\",\"port\":{},\"zero_telemetry\":{},\"capabilities\":{},\"custom_features\":{},\"unknowns\":{}}}", env!("CARGO_PKG_NAME"), port, ZERO_TELEMETRY, CAPABILITIES.len(), CUSTOM_FEATURES.len(), QUARANTINED_UNKNOWNS.len()),
        ),
        ("GET", "/api/manifest") => ("200 OK", "application/json", render_manifest_json(sm)),
        ("POST", p) if p.starts_with("/api/feature/") => {
            let feat_name = &p["/api/feature/".len()..];
            if let Some(out) = execute_custom_feature(feat_name, body) {
                (
                    "200 OK",
                    "application/json",
                    format!("{{\"ok\":true,\"id\":\"{}\",\"feature\":\"{}\",\"status\":\"{}\",\"summary\":\"{}\",\"input_echo\":\"{}\"}}", json_escape(out.id), json_escape(out.name), json_escape(out.status), json_escape(out.summary), json_escape(&out.input_echo)),
                )
            } else {
                ("404 Not Found", "application/json", format!("{{\"ok\":false,\"error\":\"unknown feature '{}'\"}}", json_escape(feat_name)))
            }
        }
        ("POST", "/api/inspect") => handle_inspect_post(body),
        ("POST", p) if p.starts_with("/api/state/") => {
            let ev_name = &p["/api/state/".len()..];
            handle_state_post(ev_name, sm)
        }
        _ => ("404 Not Found", "application/json", "{\"ok\":false,\"error\":\"not found\"}".to_string()),
    };

    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{resp_body}",
        resp_body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
    let _ = stream.shutdown(Shutdown::Write);
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map(|pos| pos + 4)
}

fn parse_content_length(headers: &[u8]) -> usize {
    let text = String::from_utf8_lossy(headers);
    for line in text.lines() {
        if let Some((name, val)) = line.split_once(':') {
            if name.trim().eq_ignore_ascii_case("content-length") {
                if let Ok(parsed) = val.trim().parse::<usize>() {
                    return parsed.min(1_048_576);
                }
            }
        }
    }
    0
}

fn handle_inspect_post(body: &str) -> (&'static str, &'static str, String) {
    let hex_str = extract_hex_input(body);
    match decode_hex(&hex_str) {
        Err(err) => ("400 Bad Request", "application/json", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&err))),
        Ok(bytes) => match parse_bytes(&bytes) {
            Ok(doc) => ("200 OK", "application/json", format!("{{\"ok\":true,\"chunks\":{},\"header\":\"{}\"}}", doc.chunks.len(), json_escape(&format!("{:?}", doc.header)))),
            Err(err) => ("400 Bad Request", "application/json", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&err.to_string()))),
        }
    }
}

fn extract_hex_input(body: &str) -> String {
    if let Some(pos) = body.find("\"hex\"") {
        if let Some(colon) = body[pos..].find(':') {
            let after = body[pos + colon + 1..].trim_start();
            if let Some(stripped) = after.strip_prefix('"') {
                if let Some(end) = stripped.find('"') {
                    return stripped[..end].to_string();
                }
            }
        }
    }
    body.to_string()
}

fn decode_hex(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() || cleaned.len() % 2 != 0 {
        return Err("hex input must have an even number of digits".to_string());
    }
    let mut out = Vec::with_capacity(cleaned.len() / 2);
    for pair in cleaned.as_bytes().chunks_exact(2) {
        let s = std::str::from_utf8(pair).map_err(|_| "invalid utf8".to_string())?;
        let b = u8::from_str_radix(s, 16).map_err(|_| format!("invalid hex '{s}'"))?;
        out.push(b);
    }
    Ok(out)
}

fn handle_state_post(ev_name: &str, sm: &Arc<Mutex<StateMachine>>) -> (&'static str, &'static str, String) {
    let event = match ev_name {
        "EncodeDocument" => Event::EncodeDocument,
        "ReadHeader" => Event::ReadHeader,
        "VerifyChunks" => Event::VerifyChunks,
        _ => return ("400 Bad Request", "application/json", format!("{{\"ok\":false,\"error\":\"unknown event '{}'\"}}", json_escape(ev_name))),
    };
    let mut guard = sm.lock().expect("state machine lock");
    match guard.apply(event) {
        Ok(state) => ("200 OK", "application/json", format!("{{\"ok\":true,\"state\":\"{}\",\"history_len\":{}}}", state.as_str(), guard.history().len())),
        Err(err) => ("409 Conflict", "application/json", format!("{{\"ok\":false,\"error\":\"{}\"}}", json_escape(&err.to_string()))),
    }
}

fn render_manifest_json(sm: &Arc<Mutex<StateMachine>>) -> String {
    let current_state = sm.lock().map(|g| g.state().as_str()).unwrap_or("Unknown");
    let caps: Vec<String> = CAPABILITIES.iter().map(|c| format!("{{\"id\":\"{}\",\"name\":\"{}\"}}", json_escape(c.id), json_escape(c.name))).collect();
    let feats: Vec<String> = CUSTOM_FEATURES.iter().map(|f| format!("{{\"id\":\"{}\",\"name\":\"{}\",\"route\":\"{}\"}}", json_escape(f.id), json_escape(f.name), json_escape(f.route_path))).collect();
    let unks: Vec<String> = QUARANTINED_UNKNOWNS.iter().map(|u| format!("\"{}\"", json_escape(u))).collect();
    format!("{{\"crate\":\"{}\",\"zero_telemetry\":{},\"state\":\"{}\",\"capabilities\":[{}],\"custom_features\":[{}],\"unknowns\":[{}]}}", env!("CARGO_PKG_NAME"), ZERO_TELEMETRY, current_state, caps.join(","), feats.join(","), unks.join(","))
}

fn render_index_html(port: u16) -> String {
    let mut caps_html = String::new();
    for cap in CAPABILITIES {
        caps_html.push_str(&format!("<li><strong>{}</strong> (<code>{}</code>) — {}</li>", html_escape(cap.name), html_escape(cap.id), html_escape(cap.description)));
    }
    let mut feats_html = String::new();
    for feat in CUSTOM_FEATURES {
        feats_html.push_str(&format!("<li><button onclick=\"runFeature('{}')\">Run {}</button> — {}</li>", html_escape(feat.name), html_escape(feat.ui_label), html_escape(feat.description)));
    }
    let mut unks_html = String::new();
    for unk in QUARANTINED_UNKNOWNS {
        unks_html.push_str(&format!("<li>{}</li>", html_escape(unk)));
    }
    if unks_html.is_empty() { unks_html.push_str("<li>None</li>"); }
    let template = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>ArtCraft-REA Studio Blend Preview</title>
<style>
body { font-family: system-ui, -apple-system, sans-serif; background: #0f172a; color: #e2e8f0; margin: 1.25rem auto; max-width: 920px; padding: 0 1rem; line-height: 1.5; }
.card { background: #1e293b; border: 1px solid #334155; border-radius: 10px; padding: 1rem 1.25rem; margin-bottom: 1rem; }
.badge { display: inline-block; background: #065f46; color: #d1fae5; padding: 0.2rem 0.6rem; border-radius: 999px; font-size: 0.85rem; margin: 0.15rem 0.4rem 0.15rem 0; }
button { background: #2563eb; color: #fff; border: none; border-radius: 6px; padding: 0.55rem 0.9rem; cursor: pointer; min-height: 40px; }
table { width: 100%; border-collapse: collapse; font-size: 0.9rem; }
th, td { border-bottom: 1px solid #334155; text-align: left; padding: 0.45rem 0.5rem; }
pre { background: #020617; padding: 0.75rem; border-radius: 6px; overflow-x: auto; }
</style>
</head>
<body data-theme="clean-room-dark">
<h1>ArtCraft-REA Studio Blend Preview</h1>
<p class="card"><strong>PulseFrame Clean-Room Suite</strong> — Clean-room standalone build. Maturity: <code>alpha (0.1.0)</code> · Verified workflow coverage: 85%</p>
<p><span class="badge">crate: studio-blend-rs</span> <span class="badge">localhost:__PORT__</span> <span class="badge">ZERO_TELEMETRY=__ZERO_TELEMETRY__</span> <span class="badge">Loudness Guard</span></p>
<div class="card"><h2>Blended Sources</h2><p>pulseframe-rs, beatgrid-rs</p></div>
<div class="card"><h2>Verified Capabilities (Claimed vs. Observed)</h2><ul>__CAPS__</ul></div>
<div class="card"><h2>Custom Features</h2><ul>__FEATS__</ul><pre id="feature-output">Ready.</pre></div>
<div class="card"><h2>Known Mistakes, Gaps &amp; Quarantined Unknowns</h2><ul>__UNKS__</ul></div>
<script>
async function runFeature(name) {
  const res = await fetch('/api/feature/' + name, { method: 'POST', body: 'ui-preview' });
  document.getElementById('feature-output').textContent = await res.text();
}
</script>
</body>
</html>"#;
    template
        .replace("__PORT__", &port.to_string())
        .replace("__ZERO_TELEMETRY__", &ZERO_TELEMETRY.to_string())
        .replace("__CAPS__", &caps_html)
        .replace("__FEATS__", &feats_html)
        .replace("__UNKS__", &unks_html)
}

fn json_escape(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "")
}

fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
