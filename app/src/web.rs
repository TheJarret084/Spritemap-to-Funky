use std::fs;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::api::{handle_command, ServerState};

const INDEX_HTML: &str = include_str!("../ui/static/index.html");
const APP_JS: &str = include_str!("../ui/static/app.js");
const STYLE_CSS: &str = include_str!("../ui/static/style.css");
const ICON_PNG: &[u8] = include_bytes!("../assets/icon.png");
const LANG_ES: &str = include_str!("../assets/lang/es.xml");
const LANG_EN: &str = include_str!("../assets/lang/en.xml");

pub struct WebConfig {
    pub host: String,
    pub port: u16,
    pub open_browser: bool,
    pub work_dir: PathBuf,
}

struct Response {
    status: u16,
    content_type: String,
    body: Vec<u8>,
    extra_headers: Vec<(String, String)>,
}

impl Response {
    fn new(status: u16, content_type: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            content_type: content_type.to_string(),
            body: body.into(),
            extra_headers: Vec::new(),
        }
    }

    fn html(body: &str) -> Self {
        Self::new(200, "text/html; charset=utf-8", body.as_bytes().to_vec())
    }
    fn css(body: &str) -> Self {
        Self::new(200, "text/css; charset=utf-8", body.as_bytes().to_vec())
    }
    fn js(body: &str) -> Self {
        Self::new(
            200,
            "application/javascript; charset=utf-8",
            body.as_bytes().to_vec(),
        )
    }
    fn json_value(value: &Value) -> Self {
        Self::new(
            200,
            "application/json; charset=utf-8",
            serde_json::to_vec(value).unwrap_or_else(|_| b"{}".to_vec()),
        )
    }
    fn bytes(status: u16, content_type: &str, body: &[u8]) -> Self {
        Self::new(status, content_type, body.to_vec())
    }
    fn text(status: u16, body: &str) -> Self {
        Self::new(
            status,
            "text/plain; charset=utf-8",
            body.as_bytes().to_vec(),
        )
    }
    fn not_found() -> Self {
        Self::text(404, "No encontrado")
    }
}

fn status_text(code: u16) -> &'static str {
    match code {
        200 => "OK",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        500 => "Internal Server Error",
        _ => "OK",
    }
}

fn write_response(mut stream: TcpStream, mut resp: Response) {
    let reason = status_text(resp.status);
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n",
        resp.status,
        reason,
        resp.content_type,
        resp.body.len()
    );
    for (k, v) in resp.extra_headers.drain(..) {
        head.push_str(&format!("{}: {}\r\n", k, v));
    }
    head.push_str("\r\n");
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(&resp.body);
    let _ = stream.flush();
}

struct HttpRequest {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

fn read_request(stream: &mut TcpStream) -> Option<HttpRequest> {
    let mut buf = Vec::new();
    let mut header_end = None;
    let mut tmp = [0u8; 8192];

    while header_end.is_none() && buf.len() < 1024 * 1024 {
        let n = stream.read(&mut tmp).ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = find_bytes(&buf, b"\r\n\r\n") {
            header_end = Some(pos + 4);
        }
    }

    let header_end = header_end?;
    let (head_bytes, rest) = buf.split_at(header_end);
    let head = String::from_utf8_lossy(head_bytes).to_string();
    let mut lines = head.lines();
    let request_line = lines.next()?.to_string();
    let mut parts = request_line.split_whitespace();
    let method = parts.next()?.to_uppercase();
    let path = parts.next()?.to_string();

    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }

    let content_length = headers
        .iter()
        .find(|(k, _)| k == "content-length")
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0);

    let mut body = rest.to_vec();
    while body.len() < content_length {
        let mut chunk = [0u8; 8192];
        let n = stream.read(&mut chunk).ok()?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(content_length);

    Some(HttpRequest {
        method,
        path,
        headers,
        body,
    })
}

fn find_bytes(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn header_value<'a>(headers: &'a [(String, String)], name: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
}

fn sanitize_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_' | ' ') {
            out.push(ch);
        } else {
            out.push('_');
        }
    }
    let out = out.trim().trim_matches('.').to_string();
    if out.is_empty() {
        "file".to_string()
    } else {
        out
    }
}

fn unique_dir(base: &Path) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    for i in 0..1000u32 {
        let name = if i == 0 {
            format!("upload-{}", stamp)
        } else {
            format!("upload-{}-{}", stamp, i)
        };
        let path = base.join(name);
        if !path.exists() {
            return path;
        }
    }
    base.join(format!("upload-{}-fallback", stamp))
}

fn parse_multipart(content_type: &str, body: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let boundary = content_type
        .split(';')
        .find_map(|part| {
            let part = part.trim();
            part.strip_prefix("boundary=")
                .map(|b| b.trim_matches('"').to_string())
        })
        .ok_or_else(|| "multipart sin boundary".to_string())?;

    let marker = format!("--{}", boundary).into_bytes();
    let mut files = Vec::new();
    let mut pos = 0usize;

    while let Some(start) = find_bytes(&body[pos..], &marker).map(|p| pos + p) {
        let mut part_start = start + marker.len();
        if body.get(part_start..part_start + 2) == Some(b"--") {
            break;
        }
        if body.get(part_start..part_start + 2) == Some(b"\r\n") {
            part_start += 2;
        } else if body.get(part_start..part_start + 1) == Some(b"\n") {
            part_start += 1;
        }

        let header_end = find_bytes(&body[part_start..], b"\r\n\r\n")
            .map(|p| part_start + p + 4)
            .or_else(|| find_bytes(&body[part_start..], b"\n\n").map(|p| part_start + p + 2))
            .ok_or_else(|| "parte multipart inválida".to_string())?;
        let headers_text = String::from_utf8_lossy(&body[part_start..header_end]).to_string();

        let mut filename: Option<String> = None;
        for line in headers_text.lines() {
            let lower = line.to_ascii_lowercase();
            if lower.starts_with("content-disposition:") {
                for seg in line.split(';') {
                    let seg = seg.trim();
                    if let Some(name) = seg.strip_prefix("filename=") {
                        filename = Some(name.trim_matches('"').to_string());
                    }
                }
            }
        }

        let next = find_bytes(&body[header_end..], &marker)
            .map(|p| header_end + p)
            .unwrap_or(body.len());
        let mut data_end = next;
        if data_end >= 2 && &body[data_end - 2..data_end] == b"\r\n" {
            data_end -= 2;
        } else if data_end >= 1 && body[data_end - 1] == b'\n' {
            data_end -= 1;
        }

        if let Some(name) = filename {
            if !name.is_empty() {
                files.push((name, body[header_end..data_end].to_vec()));
            }
        }

        pos = next;
    }

    Ok(files)
}

fn handle_upload(state: &ServerState, headers: &[(String, String)], body: &[u8]) -> Response {
    let Some(work_dir) = state.work_dir() else {
        return Response::json_value(&json!({"ok": false, "error": "work dir no configurado"}));
    };
    let content_type = header_value(headers, "content-type").unwrap_or("");
    if !content_type
        .to_ascii_lowercase()
        .contains("multipart/form-data")
    {
        return Response::json_value(
            &json!({"ok": false, "error": "Se esperaba multipart/form-data"}),
        );
    }

    let files = match parse_multipart(content_type, body) {
        Ok(f) => f,
        Err(e) => return Response::json_value(&json!({"ok": false, "error": e})),
    };
    if files.is_empty() {
        return Response::json_value(&json!({"ok": false, "error": "No se recibieron archivos"}));
    }

    let root = work_dir.join("uploads");
    if let Err(e) = fs::create_dir_all(&root) {
        return Response::json_value(
            &json!({"ok": false, "error": format!("No pude crear carpeta: {}", e)}),
        );
    }
    let batch = unique_dir(&root);
    if let Err(e) = fs::create_dir_all(&batch) {
        return Response::json_value(
            &json!({"ok": false, "error": format!("No pude crear carpeta: {}", e)}),
        );
    }

    let mut saved_paths: Vec<String> = Vec::new();
    let mut saved_files: Vec<Value> = Vec::new();
    for (name, data) in files {
        let safe = sanitize_name(&name);
        let dest = batch.join(&safe);
        if let Err(e) = fs::write(&dest, &data) {
            return Response::json_value(
                &json!({"ok": false, "error": format!("No pude guardar {}: {}", safe, e)}),
            );
        }
        let path_str = dest.to_string_lossy().to_string();
        saved_paths.push(path_str.clone());
        saved_files.push(json!({"name": name, "saved_as": safe, "path": path_str}));
    }

    // Misma forma que el puente Python: scan + files (lista de rutas).
    let detected = crate::animlist::scan_paths(&saved_paths);
    let anims = crate::animlist::refresh_anims(&detected);
    Response::json_value(&json!({
        "ok": true,
        "dir": batch.to_string_lossy(),
        "files": saved_paths,
        "saved": saved_files,
        "count": saved_files.len(),
        "paths": serde_json::to_value(&detected).unwrap_or(Value::Null),
        "anims": anims,
    }))
}

fn zip_store_dir(dir: &Path) -> Result<Vec<u8>, String> {
    let mut files: Vec<(String, PathBuf)> = Vec::new();
    collect_files(dir, dir, &mut files)?;
    files.sort_by(|a, b| a.0.cmp(&b.0));

    let mut out: Vec<u8> = Vec::new();
    let mut central: Vec<u8> = Vec::new();

    for (name, path) in &files {
        let data = fs::read(path).map_err(|e| format!("no pude leer {}: {}", path.display(), e))?;
        let name_bytes = name.as_bytes();
        let crc = crc32(&data);
        let offset = out.len() as u32;

        // local header
        out.extend_from_slice(&0x04034b50u32.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&0u16.to_le_bytes()); // method store
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // comp size
        out.extend_from_slice(&(data.len() as u32).to_le_bytes()); // uncomp size
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&data);

        // central header
        central.extend_from_slice(&0x02014b50u32.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&0u16.to_le_bytes()); // method
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc.to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // attrs int
        central.extend_from_slice(&0u32.to_le_bytes()); // attrs ext
        central.extend_from_slice(&offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let central_offset = out.len() as u32;
    let central_size = central.len() as u32;
    let count = files.len() as u16;
    out.extend_from_slice(&central);

    // end of central dir
    out.extend_from_slice(&0x06054b50u32.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // disk
    out.extend_from_slice(&0u16.to_le_bytes()); // central disk
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&count.to_le_bytes());
    out.extend_from_slice(&central_size.to_le_bytes());
    out.extend_from_slice(&central_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes()); // comment len

    Ok(out)
}

fn collect_files(base: &Path, dir: &Path, out: &mut Vec<(String, PathBuf)>) -> Result<(), String> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map_err(|e| format!("no pude leer {}: {}", dir.display(), e))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.path());
    for entry in entries {
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if name.starts_with('.') || name == "__pycache__" {
            continue;
        }
        if path.is_dir() {
            if name == "_layers" {
                continue;
            }
            collect_files(base, &path, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push((rel, path));
        }
    }
    Ok(())
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        let mut x = (crc ^ b as u32) & 0xFF;
        for _ in 0..8 {
            let mask = if (x & 1) != 0 { 0xEDB8_8320 } else { 0 };
            x = (x >> 1) ^ mask;
        }
        crc = (crc >> 8) ^ x;
    }
    !crc
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h = (bytes[i + 1] as char).to_digit(16);
            let l = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (h, l) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

fn query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let mut it = pair.splitn(2, '=');
        let k = percent_decode(it.next().unwrap_or(""));
        let v = percent_decode(it.next().unwrap_or(""));
        if k == key {
            return Some(v);
        }
    }
    None
}

fn handle_download(state: &ServerState, target: &str) -> Response {
    let Some(work_dir) = state.work_dir() else {
        return Response::text(500, "work dir no configurado");
    };
    let raw = target.trim();
    if raw.is_empty() {
        return Response::text(400, "falta path");
    }
    let mut path = PathBuf::from(raw);
    if !path.is_absolute() {
        path = work_dir.join(path);
    }
    let work_real = match fs::canonicalize(work_dir) {
        Ok(p) => p,
        Err(_) => return Response::text(500, "work dir inválido"),
    };
    let target_real = match fs::canonicalize(&path) {
        Ok(p) => p,
        Err(_) => return Response::text(404, "Carpeta no encontrada"),
    };
    if !target_real.starts_with(&work_real) {
        return Response::text(403, "Ruta no permitida");
    }
    if !target_real.is_dir() {
        return Response::text(404, "La ruta no es una carpeta");
    }

    let zip = match zip_store_dir(&target_real) {
        Ok(z) => z,
        Err(e) => return Response::text(500, &format!("No pude crear ZIP: {}", e)),
    };
    let name = target_real
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("spritemap-export");
    let mut resp = Response::bytes(200, "application/zip", &zip);
    resp.extra_headers.push((
        "Content-Disposition".to_string(),
        format!("attachment; filename=\"{}.zip\"", sanitize_name(name)),
    ));
    resp
}

fn handle_reset(state: &ServerState) -> Response {
    let Some(work_dir) = state.work_dir() else {
        return Response::json_value(&json!({"ok": false, "error": "work dir no configurado"}));
    };
    if work_dir.exists() {
        if let Err(e) = fs::remove_dir_all(work_dir) {
            return Response::json_value(&json!({"ok": false, "error": e.to_string()}));
        }
    }
    if let Err(e) = fs::create_dir_all(work_dir) {
        return Response::json_value(&json!({"ok": false, "error": e.to_string()}));
    }
    Response::json_value(&json!({"ok": true}))
}

fn route(
    method: &str,
    full_path: &str,
    headers: &[(String, String)],
    body: &[u8],
    state: &ServerState,
) -> Response {
    let (path, query) = full_path
        .split_once('?')
        .map(|(p, q)| (p.to_string(), q.to_string()))
        .unwrap_or_else(|| (full_path.to_string(), String::new()));

    match (method, path.as_str()) {
        ("GET", "/") | ("GET", "/index.html") => Response::html(INDEX_HTML),
        ("GET", "/style.css") | ("GET", "/static/style.css") => Response::css(STYLE_CSS),
        ("GET", "/app.js") | ("GET", "/static/app.js") => Response::js(APP_JS),
        ("GET", "/favicon.ico") | ("GET", "/favicon.png") => {
            Response::bytes(200, "image/png", ICON_PNG)
        }
        ("GET", "/assets/icon.png") => Response::bytes(200, "image/png", ICON_PNG),
        ("GET", "/assets/lang/es.xml") => Response::new(
            200,
            "application/xml; charset=utf-8",
            LANG_ES.as_bytes().to_vec(),
        ),
        ("GET", "/assets/lang/en.xml") => Response::new(
            200,
            "application/xml; charset=utf-8",
            LANG_EN.as_bytes().to_vec(),
        ),
        ("GET", "/api/download") => {
            let target = query_param(&query, "path").unwrap_or_default();
            handle_download(state, &target)
        }
        ("POST", "/api/upload") => handle_upload(state, headers, body),
        ("POST", "/api/reset") => handle_reset(state),
        ("POST", p) if p.starts_with("/api/") => {
            let cmd = &p[5..];
            let req: Value = if body.is_empty() {
                json!({})
            } else {
                match serde_json::from_slice(body) {
                    Ok(v) => v,
                    Err(e) => {
                        return Response::json_value(
                            &json!({"ok": false, "error": format!("json inválido: {}", e)}),
                        )
                    }
                }
            };
            let result = handle_command(cmd, &req, state);
            let value = match result {
                Ok(v) => {
                    let mut out = serde_json::Map::new();
                    out.insert("ok".to_string(), Value::Bool(true));
                    if let Value::Object(fields) = v {
                        for (k, v) in fields {
                            out.insert(k, v);
                        }
                    }
                    Value::Object(out)
                }
                Err(error) => json!({"ok": false, "error": error}),
            };
            Response::json_value(&value)
        }
        ("GET", "/api/ping") => {
            let value =
                handle_command("ping", &json!({}), state).unwrap_or_else(|e| json!({"error": e}));
            let mut out = serde_json::Map::new();
            out.insert("ok".to_string(), Value::Bool(true));
            if let Value::Object(fields) = value {
                for (k, v) in fields {
                    out.insert(k, v);
                }
            }
            Response::json_value(&Value::Object(out))
        }
        _ => Response::not_found(),
    }
}

fn handle_client(mut stream: TcpStream, state: Arc<ServerState>) {
    let Some(req) = read_request(&mut stream) else {
        return;
    };
    let resp = route(&req.method, &req.path, &req.headers, &req.body, &state);
    write_response(stream, resp);
}

fn open_browser(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let _ = std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .or_else(|_| {
                std::process::Command::new("termux-open-url")
                    .arg(url)
                    .spawn()
            });
    }
}

pub fn run_ui(config: WebConfig) -> i32 {
    if let Err(e) = fs::create_dir_all(&config.work_dir) {
        eprintln!(
            "No pude crear work dir {}: {}",
            config.work_dir.display(),
            e
        );
        return 1;
    }

    let addr = format!("{}:{}", config.host, config.port);
    let listener = match TcpListener::bind(&addr) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("No pude abrir {}: {}", addr, e);
            return 1;
        }
    };

    let actual_port = listener
        .local_addr()
        .map(|a| a.port())
        .unwrap_or(config.port);
    let url = format!("http://{}:{}/", config.host, actual_port);
    let state = Arc::new(ServerState::with_work_dir(config.work_dir.clone()));

    println!("Spritemap to Funky UI");
    println!("UI:      {}", url);
    println!("Work:    {}", config.work_dir.display());
    println!("Ctrl+C para detener.");

    if config.open_browser {
        open_browser(&url);
    }

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => {
                let state = Arc::clone(&state);
                thread::spawn(move || handle_client(stream, state));
            }
            Err(_) => break,
        }
    }
    0
}
