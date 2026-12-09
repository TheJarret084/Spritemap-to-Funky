use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::exporter_ase::export_ase_from_layers;
use crate::math::multiply;
use crate::parser::{parse_anim_xml, parse_timeline};
use crate::render::{
    accumulate_bounds_symbol, draw_sprite_affine, render_symbol, resolve_child_frame,
};
use crate::types::{AnimDef, Bounds, ElementType, Image, Sprite, Symbol, Transform};
use crate::utils::{jstring_or, jvalue_or, read_file_strip_bom, sanitize_name};

pub struct ExportRequest {
    pub animation_path: String,
    pub atlas_path: String,
    pub out_dir: String,
    pub xml_path: String,
    pub aseprite_path: String,
    pub export_ase: bool,
    pub export_frames: bool,
}

impl ExportRequest {
    pub fn new(animation_path: impl Into<String>, atlas_path: impl Into<String>) -> Self {
        Self {
            animation_path: animation_path.into(),
            atlas_path: atlas_path.into(),
            out_dir: "out".to_string(),
            xml_path: String::new(),
            aseprite_path: String::new(),
            export_ase: false,
            export_frames: true,
        }
    }
}

enum JobTarget {
    Main,
    Symbol(String),
}

struct ExportJob {
    target: JobTarget,
    out_name: String,
    frames: Vec<i32>,
}

fn job_symbol<'a>(
    job: &ExportJob,
    main: &'a Symbol,
    symbols: &'a HashMap<String, Symbol>,
) -> &'a Symbol {
    match &job.target {
        JobTarget::Main => main,
        JobTarget::Symbol(name) => symbols.get(name).unwrap_or(main),
    }
}

fn log_line(log: &mut String, msg: &str) {
    log.push_str(msg);
    if !msg.ends_with('\n') {
        log.push('\n');
    }
}

fn find_frame(layer: &crate::types::Layer, frame: i32) -> Option<&crate::types::Frame> {
    layer
        .frames
        .iter()
        .find(|f| frame >= f.start && frame < f.start + f.duration)
}

fn register_layer(
    raw: &str,
    raw_to_safe: &mut HashMap<String, String>,
    used_safe: &mut HashSet<String>,
    layer_order: &mut Vec<String>,
) -> String {
    if let Some(existing) = raw_to_safe.get(raw) {
        return existing.clone();
    }

    let mut base = sanitize_name(raw);
    if base.is_empty() {
        base = "layer".to_string();
    }
    let mut name = base.clone();
    let mut suffix = 1;
    while used_safe.contains(&name) {
        name = format!("{}_{}", base, suffix);
        suffix += 1;
    }

    raw_to_safe.insert(raw.to_string(), name.clone());
    used_safe.insert(name.clone());
    layer_order.push(name.clone());
    name
}

fn get_layer(
    raw: &str,
    raw_to_safe: &mut HashMap<String, String>,
    used_safe: &mut HashSet<String>,
    layer_order: &mut Vec<String>,
) -> String {
    if let Some(existing) = raw_to_safe.get(raw) {
        existing.clone()
    } else {
        register_layer(raw, raw_to_safe, used_safe, layer_order)
    }
}

#[allow(clippy::too_many_arguments)]
fn visit_elements<F>(
    cur: &Symbol,
    frame: i32,
    parent: &Transform,
    prefix: &str,
    occ: &mut HashMap<String, i32>,
    symbols: &HashMap<String, Symbol>,
    atlas: &HashMap<String, Sprite>,
    on_sprite: &mut F,
) where
    F: FnMut(&Sprite, &Transform, &str),
{
    for li in (0..cur.timeline.layers.len()).rev() {
        let layer = &cur.timeline.layers[li];
        let Some(fr) = find_frame(layer, frame) else {
            continue;
        };
        for e in &fr.elements {
            let t = multiply(parent, &e.transform);
            let suffix = if e.element_type == ElementType::AtlasSprite {
                "A"
            } else {
                "S"
            };
            let base = format!("{}{}_L{}_{}_{}", prefix, cur.name, li, e.name, suffix);
            let idx = *occ.get(&base).unwrap_or(&0);
            occ.insert(base.clone(), idx + 1);
            let raw = if idx > 0 {
                format!("{}_{}", base, idx)
            } else {
                base
            };

            if e.element_type == ElementType::AtlasSprite {
                if let Some(spr) = atlas.get(&e.name) {
                    on_sprite(spr, &t, &raw);
                }
            } else if let Some(child) = symbols.get(&e.name) {
                let child_frame =
                    resolve_child_frame(e, frame, fr.start, child.timeline.total_frames);
                let child_prefix = format!("{}__", raw);
                visit_elements(
                    child,
                    child_frame,
                    &t,
                    &child_prefix,
                    occ,
                    symbols,
                    atlas,
                    on_sprite,
                );
            }
        }
    }
}

fn init_canvas(img: &mut Image, w: i32, h: i32) {
    if !img.pixels.is_empty() {
        return;
    }
    img.w = w;
    img.h = h;
    img.pixels = vec![0; (w.max(0) as usize) * (h.max(0) as usize) * 4];
}

#[allow(clippy::too_many_arguments)]
fn export_symbol(
    sym: &Symbol,
    out_name: &str,
    frames: &[i32],
    symbols: &HashMap<String, Symbol>,
    atlas: &HashMap<String, Sprite>,
    atlas_img: &Image,
    out_dir: &Path,
    aseprite_path: &str,
    export_ase: bool,
    export_frames: bool,
    progress: &mut dyn FnMut(i32, i32, &str),
    current: &mut i32,
    total: i32,
    log: &mut String,
) {
    if sym.timeline.total_frames <= 0 {
        return;
    }

    let safe_name = sanitize_name(out_name);
    let anim_dir = out_dir.join(&safe_name);
    if let Err(e) = fs::create_dir_all(&anim_dir) {
        log_line(
            log,
            &format!(
                "no pude crear carpeta de animación {}: {}",
                anim_dir.display(),
                e
            ),
        );
        return;
    }

    let frame_list: Vec<i32> = if frames.is_empty() {
        (0..sym.timeline.total_frames).collect()
    } else {
        frames.to_vec()
    };

    let identity = Transform::default();
    let mut bounds = Bounds::default();
    for &f in &frame_list {
        if f < 0 || f >= sym.timeline.total_frames {
            continue;
        }
        accumulate_bounds_symbol(sym, f, &identity, symbols, atlas, &mut bounds);
    }
    if !bounds.initialized {
        return;
    }

    let canvas_w = (bounds.maxx - bounds.minx).ceil() as i32;
    let canvas_h = (bounds.maxy - bounds.miny).ceil() as i32;
    if canvas_w <= 0 || canvas_h <= 0 {
        return;
    }

    let offset = Transform {
        tx: -bounds.minx,
        ty: -bounds.miny,
        ..Transform::default()
    };

    let mut layer_order: Vec<String> = Vec::new();
    let mut raw_to_safe: HashMap<String, String> = HashMap::new();
    let mut used_safe: HashSet<String> = HashSet::new();

    if export_ase {
        for &f in &frame_list {
            if f < 0 || f >= sym.timeline.total_frames {
                continue;
            }
            let mut occ: HashMap<String, i32> = HashMap::new();
            let mut on_sprite = |_spr: &Sprite, _t: &Transform, raw: &str| {
                register_layer(raw, &mut raw_to_safe, &mut used_safe, &mut layer_order);
            };
            visit_elements(
                sym,
                f,
                &offset,
                "",
                &mut occ,
                symbols,
                atlas,
                &mut on_sprite,
            );
        }
    }

    let layers_dir = anim_dir.join("_layers");
    if export_ase {
        let _ = fs::create_dir_all(&layers_dir);
    }

    let mut out_idx = 0i32;
    for &f in &frame_list {
        if f < 0 || f >= sym.timeline.total_frames {
            continue;
        }
        let frame_out = out_idx;
        out_idx += 1;

        if export_frames {
            let mut canvas = Image::new(canvas_w, canvas_h);
            render_symbol(sym, f, &offset, symbols, atlas, atlas_img, &mut canvas);

            let filename = format!("{}_{:04}.png", safe_name, frame_out);
            let out_path = anim_dir.join(&filename);
            if let Err(e) = canvas.write_png(&out_path) {
                log_line(
                    log,
                    &format!("no pude escribir PNG {}: {}", out_path.display(), e),
                );
            }
        }

        if export_ase {
            let mut layer_images: HashMap<String, Image> = HashMap::new();
            let mut occ: HashMap<String, i32> = HashMap::new();
            let mut on_sprite = |spr: &Sprite, t: &Transform, raw: &str| {
                let layer_name = get_layer(raw, &mut raw_to_safe, &mut used_safe, &mut layer_order);
                let img = layer_images
                    .entry(layer_name)
                    .or_insert_with(|| Image::new(canvas_w, canvas_h));
                init_canvas(img, canvas_w, canvas_h);
                draw_sprite_affine(atlas_img, spr, t, img);
            };
            visit_elements(
                sym,
                f,
                &offset,
                "",
                &mut occ,
                symbols,
                atlas,
                &mut on_sprite,
            );
            drop(on_sprite);

            for layer_name in &layer_order {
                let mut img = layer_images
                    .remove(layer_name)
                    .unwrap_or_else(|| Image::new(canvas_w, canvas_h));
                init_canvas(&mut img, canvas_w, canvas_h);

                let layer_dir = layers_dir.join(layer_name);
                if let Err(e) = fs::create_dir_all(&layer_dir) {
                    log_line(
                        log,
                        &format!(
                            "no pude crear carpeta de capa {}: {}",
                            layer_dir.display(),
                            e
                        ),
                    );
                    continue;
                }
                let lname = format!("{}_{:04}.png", layer_name, frame_out);
                let lpath = layer_dir.join(&lname);
                if let Err(e) = img.write_png(&lpath) {
                    log_line(
                        log,
                        &format!("no pude escribir capa PNG {}: {}", lpath.display(), e),
                    );
                }
            }
        }

        *current += 1;
        progress(*current, total, out_name);
    }

    if export_ase && out_idx > 0 && !layer_order.is_empty() {
        let out_ase = out_dir.join(format!("{}.ase", safe_name));
        export_ase_from_layers(
            &layers_dir,
            &layer_order,
            out_idx,
            &out_ase,
            aseprite_path,
            log,
        );
    }
}

fn build_atlas(atlas_json: &Value) -> HashMap<String, Sprite> {
    let mut atlas = HashMap::new();
    let Some(sprites) = atlas_json
        .pointer("/ATLAS/SPRITES")
        .and_then(Value::as_array)
    else {
        return atlas;
    };

    for entry in sprites {
        let Some(s) = entry.get("SPRITE") else {
            continue;
        };
        let spr = Sprite {
            x: jvalue_or(s, "x", 0),
            y: jvalue_or(s, "y", 0),
            w: jvalue_or(s, "w", 0),
            h: jvalue_or(s, "h", 0),
            rotated: jvalue_or(s, "rotated", false),
        };
        atlas.insert(jstring_or(s, "name", ""), spr);
    }
    atlas
}

fn build_symbols(anim: &Value) -> HashMap<String, Symbol> {
    let mut symbols = HashMap::new();

    if let Some(list) = anim.pointer("/SD/S").and_then(Value::as_array) {
        for s in list {
            let mut sym = Symbol {
                name: jstring_or(s, "SN", ""),
                timeline: Default::default(),
            };
            if let Some(tl) = s.get("TL") {
                sym.timeline = parse_timeline(tl);
            }
            if !sym.name.is_empty() {
                symbols.insert(sym.name.clone(), sym);
            }
        }
    } else if let Some(list) = anim
        .pointer("/SYMBOL_DICTIONARY/Symbols")
        .and_then(Value::as_array)
    {
        for s in list {
            let mut sym = Symbol {
                name: jstring_or(s, "SYMBOL_name", ""),
                timeline: Default::default(),
            };
            if let Some(tl) = s.get("TIMELINE") {
                sym.timeline = parse_timeline(tl);
            }
            if !sym.name.is_empty() {
                symbols.insert(sym.name.clone(), sym);
            }
        }
    }

    symbols
}

fn build_main_symbol(anim: &Value) -> Symbol {
    if let Some(an) = anim.get("AN") {
        let mut main = Symbol {
            name: jstring_or(an, "N", "main"),
            timeline: Default::default(),
        };
        if let Some(tl) = an.get("TL") {
            main.timeline = parse_timeline(tl);
        }
        main
    } else if let Some(an) = anim.get("ANIMATION") {
        let mut main = Symbol {
            name: jstring_or(an, "SYMBOL_name", "main"),
            timeline: Default::default(),
        };
        if let Some(tl) = an.get("TIMELINE") {
            main.timeline = parse_timeline(tl);
        }
        main
    } else {
        Symbol {
            name: "main".to_string(),
            timeline: Default::default(),
        }
    }
}

fn build_jobs(
    anim_defs: &[AnimDef],
    main: &Symbol,
    symbols: &HashMap<String, Symbol>,
) -> Vec<ExportJob> {
    let mut jobs = Vec::new();

    if !anim_defs.is_empty() {
        for def in anim_defs {
            if def.source_anim == main.name {
                jobs.push(ExportJob {
                    target: JobTarget::Main,
                    out_name: def.name.clone(),
                    frames: def.indices.clone(),
                });
                continue;
            }
            if symbols.contains_key(&def.source_anim) {
                jobs.push(ExportJob {
                    target: JobTarget::Symbol(def.source_anim.clone()),
                    out_name: def.name.clone(),
                    frames: def.indices.clone(),
                });
                continue;
            }
            // Fallback: algunas listas usan `name` como id del símbolo.
            if symbols.contains_key(&def.name) {
                jobs.push(ExportJob {
                    target: JobTarget::Symbol(def.name.clone()),
                    out_name: def.source_anim.clone(),
                    frames: def.indices.clone(),
                });
            }
        }
    } else {
        jobs.push(ExportJob {
            target: JobTarget::Main,
            out_name: main.name.clone(),
            frames: Vec::new(),
        });
        let mut keys: Vec<&String> = symbols.keys().collect();
        keys.sort();
        for key in keys {
            jobs.push(ExportJob {
                target: JobTarget::Symbol(key.clone()),
                out_name: key.clone(),
                frames: Vec::new(),
            });
        }
    }

    jobs
}

/// Ejecuta una exportación completa.
///
/// Devuelve `(código, log)`. El código 0 indica éxito. El callback de progreso
/// recibe `(actual, total, nombre_animación)`.
pub fn run_export<F>(req: &ExportRequest, mut progress: F) -> (i32, String)
where
    F: FnMut(i32, i32, &str),
{
    let mut log = String::new();

    let anim_text = match read_file_strip_bom(&req.animation_path) {
        Ok(text) => text,
        Err(e) => {
            log_line(
                &mut log,
                &format!(
                    "error leyendo/parsing Animation.json ({}): {}",
                    req.animation_path, e
                ),
            );
            return (2, log);
        }
    };
    let anim: Value = match serde_json::from_str(&anim_text) {
        Ok(value) => value,
        Err(e) => {
            log_line(
                &mut log,
                &format!(
                    "error leyendo/parsing Animation.json ({}): {}",
                    req.animation_path, e
                ),
            );
            return (2, log);
        }
    };

    let atlas_text = match read_file_strip_bom(&req.atlas_path) {
        Ok(text) => text,
        Err(e) => {
            log_line(
                &mut log,
                &format!(
                    "error leyendo/parsing spritemap1.json ({}): {}",
                    req.atlas_path, e
                ),
            );
            return (3, log);
        }
    };
    let atlas_json: Value = match serde_json::from_str(&atlas_text) {
        Ok(value) => value,
        Err(e) => {
            log_line(
                &mut log,
                &format!(
                    "error leyendo/parsing spritemap1.json ({}): {}",
                    req.atlas_path, e
                ),
            );
            return (3, log);
        }
    };

    let atlas = build_atlas(&atlas_json);

    let mut atlas_image = "spritemap1.png".to_string();
    if let Some(meta) = atlas_json.pointer("/ATLAS/meta") {
        atlas_image = jstring_or(meta, "image", "spritemap1.png");
    }
    let atlas_png = Path::new(&req.atlas_path)
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(&atlas_image);
    let atlas_img = match Image::from_png(&atlas_png) {
        Ok(img) => img,
        Err(_) => {
            log_line(
                &mut log,
                &format!("no pude cargar atlas PNG: {}", atlas_png.display()),
            );
            return (2, log);
        }
    };

    let symbols = build_symbols(&anim);
    let main_sym = build_main_symbol(&anim);

    if let Err(e) = fs::create_dir_all(&req.out_dir) {
        log_line(
            &mut log,
            &format!("no pude crear carpeta de salida {}: {}", req.out_dir, e),
        );
        return (6, log);
    }

    let anim_defs = if req.xml_path.is_empty() {
        Vec::new()
    } else {
        match parse_anim_xml(Path::new(&req.xml_path)) {
            Ok(defs) => {
                if defs.is_empty() {
                    log_line(
                        &mut log,
                        &format!("XML sin <anim> validos: {}", req.xml_path),
                    );
                    return (5, log);
                }
                defs
            }
            Err(e) => {
                log_line(
                    &mut log,
                    &format!("error leyendo/parsing XML ({}): {}", req.xml_path, e),
                );
                return (4, log);
            }
        }
    };

    let jobs = build_jobs(&anim_defs, &main_sym, &symbols);

    let mut progress_total = 0i32;
    for job in &jobs {
        let sym = job_symbol(job, &main_sym, &symbols);
        let count = if job.frames.is_empty() {
            sym.timeline.total_frames.max(0)
        } else {
            job.frames
                .iter()
                .filter(|f| **f >= 0 && **f < sym.timeline.total_frames)
                .count() as i32
        };
        progress_total += count;
    }

    progress(0, progress_total, "");

    let out_dir = Path::new(&req.out_dir);
    let mut current = 0i32;
    for job in &jobs {
        let sym = job_symbol(job, &main_sym, &symbols);
        export_symbol(
            sym,
            &job.out_name,
            &job.frames,
            &symbols,
            &atlas,
            &atlas_img,
            out_dir,
            &req.aseprite_path,
            req.export_ase,
            req.export_frames,
            &mut progress,
            &mut current,
            progress_total,
            &mut log,
        );
    }

    log_line(&mut log, &format!("listo. salida en: {}", req.out_dir));
    (0, log)
}
