use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;

use serde_json::{json, Map, Value};

use crate::animlist::{refresh_anims, scan_paths, write_temp_xml, AnimItem, ProjectPaths};
use crate::exporter::{run_export, ExportRequest};
use crate::i18n::I18n;
use crate::types::Image;
use crate::utils::base64_encode;

#[derive(Default)]
struct JobState {
    running: bool,
    current: i32,
    total: i32,
    anim: String,
    log: String,
    code: Option<i32>,
}

pub struct ServerState {
    job: Arc<Mutex<JobState>>,
    work_dir: Option<PathBuf>,
}

impl Default for ServerState {
    fn default() -> Self {
        Self {
            job: Arc::new(Mutex::new(JobState::default())),
            work_dir: None,
        }
    }
}

impl ServerState {
    pub fn with_work_dir(work_dir: impl Into<PathBuf>) -> Self {
        Self {
            work_dir: Some(work_dir.into()),
            ..Self::default()
        }
    }

    pub fn work_dir(&self) -> Option<&Path> {
        self.work_dir.as_deref()
    }
}

fn first_str(req: &Value, keys: &[&str]) -> String {
    for key in keys {
        if let Some(value) = req.get(*key).and_then(Value::as_str) {
            if !value.is_empty() {
                return value.to_string();
            }
        }
    }
    String::new()
}

fn paths_from_request(req: &Value) -> ProjectPaths {
    ProjectPaths {
        anim_json: first_str(req, &["anim_json", "animation_path", "animation"]),
        atlas_json: first_str(req, &["atlas_json", "atlas_path", "atlas"]),
        atlas_png: first_str(req, &["atlas_png", "png"]),
        xml: first_str(req, &["xml", "xml_path", "anims_xml"]),
        anims_json: first_str(req, &["anims_json", "anim_list_json"]),
    }
}

fn reply(id: Value, result: Result<Value, String>) -> Value {
    let mut out = Map::new();
    out.insert("id".to_string(), id);
    match result {
        Ok(value) => {
            out.insert("ok".to_string(), Value::Bool(true));
            if let Value::Object(fields) = value {
                for (k, v) in fields {
                    out.insert(k, v);
                }
            }
        }
        Err(error) => {
            out.insert("ok".to_string(), Value::Bool(false));
            out.insert("error".to_string(), Value::String(error));
        }
    }
    Value::Object(out)
}

fn preview(atlas_json: &str, atlas_png: &str) -> Value {
    let image_path: String;

    if !atlas_png.is_empty() && Path::new(atlas_png).is_file() {
        image_path = atlas_png.to_string();
    } else if !atlas_json.is_empty() && Path::new(atlas_json).is_file() {
        let parsed = std::fs::read(Path::new(atlas_json)).ok().map(|bytes| {
            let bytes =
                if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
                    bytes[3..].to_vec()
                } else {
                    bytes
                };
            serde_json::from_slice::<Value>(&bytes)
        });

        match parsed {
            Some(Ok(value)) => {
                let img = value
                    .pointer("/ATLAS/meta/image")
                    .and_then(Value::as_str)
                    .unwrap_or("spritemap1.png");
                image_path = Path::new(atlas_json)
                    .parent()
                    .unwrap_or_else(|| Path::new(""))
                    .join(img)
                    .to_string_lossy()
                    .to_string();
            }
            _ => {
                return json!({
                    "image": "",
                    "reason": "atlas_json_error",
                    "message": "No pude leer spritemap1.json para preview."
                });
            }
        }
    } else {
        return json!({
            "image": "",
            "reason": "no_atlas",
            "message": "No hay atlas PNG ni spritemap1.json para preview."
        });
    }

    let dims = match Image::from_png(Path::new(&image_path)) {
        Ok(img) => (img.w, img.h),
        Err(_) => {
            return json!({
                "image": "",
                "reason": "load_error",
                "message": "No pude cargar atlas para preview."
            });
        }
    };

    match std::fs::read(&image_path) {
        Ok(bytes) => json!({
            "image": format!("data:image/png;base64,{}", base64_encode(&bytes)),
            "width": dims.0,
            "height": dims.1,
            "path": image_path,
        }),
        Err(_) => json!({
            "image": "",
            "reason": "load_error",
            "message": "No pude cargar atlas para preview."
        }),
    }
}

fn resolve_out_dir(out_dir: &str, work_dir: Option<&Path>) -> String {
    let trimmed = out_dir.trim();
    let fallback = "out";
    let raw = if trimmed.is_empty() {
        fallback
    } else {
        trimmed
    };
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return path.to_string_lossy().to_string();
    }
    match work_dir {
        Some(base) => base.join(path).to_string_lossy().to_string(),
        None => path.to_string_lossy().to_string(),
    }
}

fn start_export(req: &Value, state: &ServerState) -> Result<Value, String> {
    let animation_path = first_str(req, &["anim_json", "animation_path", "animation"]);
    let atlas_path = first_str(req, &["atlas_json", "atlas_path", "atlas"]);
    let mut out_dir = first_str(req, &["out_dir", "output", "out"]);
    let mut xml_path = first_str(req, &["xml", "xml_path", "anims_xml"]);
    let aseprite_path = first_str(req, &["aseprite_path", "aseprite"]);
    let export_frames = req
        .get("export_frames")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let export_ase = req
        .get("export_ase")
        .and_then(Value::as_bool)
        .unwrap_or(false);

    if animation_path.is_empty() {
        return Err("Falta Animation.json".to_string());
    }
    if atlas_path.is_empty() {
        return Err("Falta spritemap1.json".to_string());
    }
    if !export_frames && !export_ase {
        return Err("Activa al menos una salida (PNG o .ase)".to_string());
    }

    let anims: Vec<AnimItem> = match req.get("anims") {
        Some(value) => serde_json::from_value(value.clone())
            .map_err(|e| format!("lista de animaciones inválida: {}", e))?,
        None => Vec::new(),
    };

    let mut temp_xml: Option<String> = None;
    if req.get("anims").is_some() {
        if anims.is_empty() {
            return Err("Selecciona al menos una animación.".to_string());
        }
        let temp = write_temp_xml(&anims)?;
        xml_path = temp.clone();
        temp_xml = Some(temp);
    }

    out_dir = resolve_out_dir(&out_dir, state.work_dir());

    {
        let mut job = state
            .job
            .lock()
            .map_err(|_| "estado bloqueado".to_string())?;
        if job.running {
            return Err("Export en progreso...".to_string());
        }
        *job = JobState {
            running: true,
            current: 0,
            total: 0,
            anim: String::new(),
            log: String::new(),
            code: None,
        };
    }

    let export_req = ExportRequest {
        animation_path,
        atlas_path,
        out_dir: out_dir.clone(),
        xml_path,
        aseprite_path,
        export_ase,
        export_frames,
    };

    let job_handle = Arc::clone(&state.job);
    thread::spawn(move || {
        if let Ok(mut job) = job_handle.lock() {
            job.current = 0;
            job.total = 0;
            job.anim.clear();
        }

        let progress_job = Arc::clone(&job_handle);
        let (code, log) = run_export(&export_req, move |current, total, anim| {
            if let Ok(mut job) = progress_job.lock() {
                job.current = current;
                job.total = total;
                if !anim.is_empty() {
                    job.anim = anim.to_string();
                }
            }
        });

        if let Some(path) = temp_xml {
            let _ = std::fs::remove_file(path);
        }

        if let Ok(mut job) = job_handle.lock() {
            job.running = false;
            job.code = Some(code);
            job.log = log;
        }
    });

    Ok(json!({ "started": true, "out_dir": out_dir }))
}

fn export_status(state: &ServerState) -> Result<Value, String> {
    let job = state
        .job
        .lock()
        .map_err(|_| "estado bloqueado".to_string())?;
    Ok(json!({
        "running": job.running,
        "done": !job.running && job.code.is_some(),
        "current": job.current,
        "total": job.total,
        "anim": job.anim,
        "log": job.log,
        "code": job.code,
    }))
}

fn load_lang(req: &Value) -> Result<Value, String> {
    let path = first_str(req, &["path", "file"]);
    let mut i18n = I18n::new();
    i18n.load_xml(&path)?;
    let map: HashMap<&str, &str> = i18n
        .strings()
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    Ok(json!({ "strings": map }))
}

/// Ejecuta un comando del protocolo JSON.
pub fn handle_command(cmd: &str, req: &Value, state: &ServerState) -> Result<Value, String> {
    match cmd {
        "ping" => Ok(json!({
            "pong": true,
            "version": env!("CARGO_PKG_VERSION"),
        })),
        "scan" => {
            let paths: Vec<String> = if let Some(list) = req.get("paths").and_then(Value::as_array)
            {
                list.iter()
                    .filter_map(Value::as_str)
                    .map(|s| s.to_string())
                    .collect()
            } else {
                let single = first_str(req, &["path", "dir"]);
                if single.is_empty() {
                    Vec::new()
                } else {
                    vec![single]
                }
            };

            if paths.is_empty() {
                Err("faltan rutas para escanear".to_string())
            } else {
                let detected = scan_paths(&paths);
                let anims = refresh_anims(&detected);
                Ok(json!({
                    "paths": serde_json::to_value(&detected).unwrap_or(Value::Null),
                    "anims": anims,
                }))
            }
        }
        "list_anims" => {
            let paths = paths_from_request(req);
            let anims = refresh_anims(&paths);
            Ok(json!({ "anims": anims }))
        }
        "preview" => {
            let atlas_json = first_str(req, &["atlas_json", "atlas_path", "atlas"]);
            let atlas_png = first_str(req, &["atlas_png", "png"]);
            Ok(preview(&atlas_json, &atlas_png))
        }
        "export_start" => start_export(req, state),
        "export_status" => export_status(state),
        "lang" => load_lang(req),
        _ => Err(format!("comando desconocido: {}", cmd)),
    }
}

/// Envuelve un request JSON (con id/cmd) en una respuesta JSON.
pub fn handle_request(req: &Value, state: &ServerState) -> Value {
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let cmd = req.get("cmd").and_then(Value::as_str).unwrap_or("");
    reply(id, handle_command(cmd, req, state))
}

/// Servidor JSON por líneas (una petición por línea, una respuesta por línea).
pub fn run_server() -> i32 {
    let state = ServerState::default();
    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let Ok(line) = line else {
            break;
        };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        let response = match serde_json::from_str::<Value>(line) {
            Ok(request) => handle_request(&request, &state),
            Err(e) => reply(Value::Null, Err(format!("json inválido: {}", e))),
        };

        if writeln!(out, "{}", response).is_err() {
            break;
        }
        if out.flush().is_err() {
            break;
        }
    }

    0
}
