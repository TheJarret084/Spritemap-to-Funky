use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::parser::parse_anim_xml;
use crate::utils::{read_file_strip_bom, sanitize_name};

/// Elemento de la lista de animaciones que se muestra/edita en la UI.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AnimItem {
    pub name: String,
    pub source: String,
    #[serde(default)]
    pub indices: String,
}

/// Rutas detectadas para un proyecto.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProjectPaths {
    #[serde(default)]
    pub anim_json: String,
    #[serde(default)]
    pub atlas_json: String,
    #[serde(default)]
    pub atlas_png: String,
    #[serde(default)]
    pub xml: String,
    #[serde(default)]
    pub anims_json: String,
}

impl ProjectPaths {
    pub fn merge(&mut self, other: ProjectPaths) {
        if !other.anim_json.is_empty() {
            self.anim_json = other.anim_json;
        }
        if !other.atlas_json.is_empty() {
            self.atlas_json = other.atlas_json;
        }
        if !other.atlas_png.is_empty() {
            self.atlas_png = other.atlas_png;
        }
        if !other.xml.is_empty() {
            self.xml = other.xml;
        }
        if !other.anims_json.is_empty() {
            self.anims_json = other.anims_json;
        }
    }
}

fn indices_to_string(indices: &[i32]) -> String {
    indices
        .iter()
        .map(|i| i.to_string())
        .collect::<Vec<_>>()
        .join(",")
}

pub fn load_anims_from_xml(path: &Path) -> Result<Vec<AnimItem>, String> {
    Ok(parse_anim_xml(path)?
        .into_iter()
        .map(|def| AnimItem {
            name: def.name,
            source: def.source_anim,
            indices: indices_to_string(&def.indices),
        })
        .collect())
}

pub fn load_anims_from_animlist_json(path: &Path) -> Result<Vec<AnimItem>, String> {
    let text = read_file_strip_bom(path)?;
    let data: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;

    let Some(animations) = data.get("animations").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };

    let mut out = Vec::new();
    for anim in animations {
        if !anim.is_object() {
            continue;
        }

        let mut anim_name = anim
            .get("anim")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        let mut symbol_name = anim
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        if anim_name.is_empty() {
            anim_name = symbol_name.clone();
        }
        if symbol_name.is_empty() {
            symbol_name = anim_name.clone();
        }
        if anim_name.is_empty() || symbol_name.is_empty() {
            continue;
        }

        let mut indices = String::new();
        if let Some(list) = anim.get("indices").and_then(Value::as_array) {
            let idxs: Vec<i32> = list
                .iter()
                .filter_map(|v| {
                    if v.is_number() {
                        v.as_i64().map(|n| n as i32)
                    } else {
                        None
                    }
                })
                .collect();
            indices = indices_to_string(&idxs);
        }

        out.push(AnimItem {
            name: anim_name,
            source: symbol_name,
            indices,
        });
    }
    Ok(out)
}

pub fn load_anims_from_json(path: &Path) -> Result<Vec<AnimItem>, String> {
    let text = read_file_strip_bom(path)?;
    let data: Value = serde_json::from_str(&text).map_err(|e| e.to_string())?;

    let mut out = Vec::new();
    if let Some(an) = data.get("AN") {
        let main_name = an
            .get("N")
            .and_then(Value::as_str)
            .unwrap_or("main")
            .to_string();
        if !main_name.is_empty() {
            out.push(AnimItem {
                name: main_name.clone(),
                source: main_name,
                indices: String::new(),
            });
        }
    }

    if let Some(symbols) = data.pointer("/SD/S").and_then(Value::as_array) {
        for sym in symbols {
            let sn = sym
                .get("SN")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            if !sn.is_empty() {
                out.push(AnimItem {
                    name: sn.clone(),
                    source: sn,
                    indices: String::new(),
                });
            }
        }
    }

    Ok(out)
}

/// Elige la lista de animaciones según las rutas disponibles, con la misma
/// prioridad que la app original: anims.json -> anims.xml -> Animation.json.
pub fn refresh_anims(paths: &ProjectPaths) -> Vec<AnimItem> {
    let mut anims = Vec::new();

    if !paths.anims_json.is_empty() && Path::new(&paths.anims_json).is_file() {
        if let Ok(items) = load_anims_from_animlist_json(Path::new(&paths.anims_json)) {
            anims = items;
        }
    }
    if anims.is_empty() && !paths.xml.is_empty() && Path::new(&paths.xml).is_file() {
        if let Ok(items) = load_anims_from_xml(Path::new(&paths.xml)) {
            anims = items;
        }
    }
    if anims.is_empty() && !paths.anim_json.is_empty() && Path::new(&paths.anim_json).is_file() {
        if let Ok(items) = load_anims_from_json(Path::new(&paths.anim_json)) {
            anims = items;
        }
    }

    anims
}

fn json_has_key(path: &Path, key: &str) -> bool {
    read_file_strip_bom(path)
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .map(|value| value.get(key).is_some())
        .unwrap_or(false)
}

fn assign_json_by_content(path: &Path, out: &mut ProjectPaths) {
    if let Ok(text) = read_file_strip_bom(path) {
        if let Ok(value) = serde_json::from_str::<Value>(&text) {
            if value.get("ATLAS").is_some() {
                out.atlas_json = path.to_string_lossy().to_string();
                return;
            }
            if value.get("AN").is_some() && value.get("SD").is_some() {
                out.anim_json = path.to_string_lossy().to_string();
                return;
            }
            if value.get("animations").is_some() {
                out.anims_json = path.to_string_lossy().to_string();
                return;
            }
        }
    }

    // Fallback por nombre de archivo.
    let lower = path.to_string_lossy().to_ascii_lowercase();
    if lower.contains("animation") {
        out.anim_json = path.to_string_lossy().to_string();
        return;
    }
    if lower.contains("spritemap") {
        out.atlas_json = path.to_string_lossy().to_string();
        return;
    }
    out.anims_json = path.to_string_lossy().to_string();
}

fn scan_dir(path: &Path, out: &mut ProjectPaths) {
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut files: Vec<PathBuf> = entries.filter_map(|e| e.ok().map(|e| e.path())).collect();
    files.sort();

    for file in files {
        let Some(name) = file.file_name().map(|n| n.to_string_lossy().to_string()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        let ext = file
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy().to_ascii_lowercase()))
            .unwrap_or_default();

        if lower == "animation.json" {
            out.anim_json = file.to_string_lossy().to_string();
            continue;
        }
        if lower == "spritemap1.json" {
            out.atlas_json = file.to_string_lossy().to_string();
            continue;
        }
        if lower == "spritemap1.png" {
            out.atlas_png = file.to_string_lossy().to_string();
            continue;
        }
        if ext == ".xml" {
            if out.xml.is_empty() {
                out.xml = file.to_string_lossy().to_string();
            }
            continue;
        }
        if ext == ".json" && json_has_key(&file, "animations") {
            out.anims_json = file.to_string_lossy().to_string();
        }
    }
}

fn scan_one(path: &Path, out: &mut ProjectPaths) {
    if path.is_dir() {
        scan_dir(path, out);
        return;
    }

    let ext = path
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_ascii_lowercase()))
        .unwrap_or_default();

    match ext.as_str() {
        ".xml" => out.xml = path.to_string_lossy().to_string(),
        ".png" => out.atlas_png = path.to_string_lossy().to_string(),
        ".json" => assign_json_by_content(path, out),
        _ => {}
    }
}

/// Escanea una o varias rutas (carpetas o archivos) y combina lo detectado.
pub fn scan_paths<S: AsRef<str>>(paths: &[S]) -> ProjectPaths {
    let mut out = ProjectPaths::default();
    for path in paths {
        let p = Path::new(path.as_ref());
        if p.exists() {
            scan_one(p, &mut out);
        }
    }
    out
}

/// Escribe un `anims.xml` temporal con la selección actual.
pub fn write_temp_xml(items: &[AnimItem]) -> Result<String, String> {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "spritemap_anims_{}_{}.xml",
        std::process::id(),
        stamp
    ));

    let mut xml = String::from("<character>\n");
    for item in items {
        xml.push_str(&format!(
            "  <anim name=\"{}\" anim=\"{}\"",
            item.name, item.source
        ));
        if !item.indices.is_empty() {
            xml.push_str(&format!(" indices=\"{}\"", item.indices));
        }
        xml.push_str("/>\n");
    }
    xml.push_str("</character>\n");

    fs::write(&path, xml).map_err(|e| e.to_string())?;
    Ok(path.to_string_lossy().to_string())
}

#[allow(dead_code)]
pub fn safe_stem(path: &str) -> String {
    Path::new(path)
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

#[allow(dead_code)]
pub fn safe_file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|s| sanitize_name(&s.to_string_lossy()))
        .unwrap_or_else(|| "project".to_string())
}
