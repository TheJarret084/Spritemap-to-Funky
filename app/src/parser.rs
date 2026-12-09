use std::path::Path;

use serde_json::Value;

use crate::types::{AnimDef, Element, ElementType, Frame, Layer, Timeline, Transform};
use crate::utils::{jstring_or, jvalue_or, num_f64, parse_indices, read_file_strip_bom, xml_attrs};

/// Lee `<anim .../>` desde un `anims.xml` estilo Codename Engine.
pub fn parse_anim_xml(path: &Path) -> Result<Vec<AnimDef>, String> {
    let xml = read_file_strip_bom(path)?;
    let mut out = Vec::new();
    let mut from = 0usize;

    while let Some(rel) = xml[from..].find("<anim") {
        let start = from + rel;
        let after = start + "<anim".len();
        let next_is_space = xml
            .as_bytes()
            .get(after)
            .map(|c| c.is_ascii_whitespace())
            .unwrap_or(false);
        if !next_is_space {
            from = after;
            continue;
        }

        let Some(gt_rel) = xml[after..].find('>') else {
            break;
        };
        let end = after + gt_rel;
        let tag = &xml[start..=end];
        from = end + 1;

        if !tag.ends_with("/>") {
            continue;
        }

        let mut def = AnimDef::default();
        for (key, value) in xml_attrs(tag) {
            match key.as_str() {
                "name" => def.name = value,
                "anim" => def.source_anim = value,
                "indices" => def.indices = parse_indices(&value),
                _ => {}
            }
        }
        if !def.name.is_empty() && !def.source_anim.is_empty() {
            out.push(def);
        }
    }

    Ok(out)
}

/// Interpreta un Matrix3D exportado por Adobe Animate.
pub fn parse_m3d(j: &Value) -> Transform {
    let mut t = Transform::default();

    if j.is_object() {
        t.a = jvalue_or(j, "m00", 1.0);
        t.b = jvalue_or(j, "m01", 0.0);
        t.c = jvalue_or(j, "m10", 0.0);
        t.d = jvalue_or(j, "m11", 1.0);
        t.tx = jvalue_or(j, "m30", 0.0);
        t.ty = jvalue_or(j, "m31", 0.0);
        return t;
    }

    let Some(arr) = j.as_array() else {
        return t;
    };
    if arr.len() < 16 {
        return t;
    }

    t.a = num_f64(&arr[0], 1.0);
    t.b = num_f64(&arr[1], 0.0);
    t.c = num_f64(&arr[4], 0.0);
    t.d = num_f64(&arr[5], 1.0);
    t.tx = num_f64(&arr[12], 0.0);
    t.ty = num_f64(&arr[13], 0.0);
    t
}

fn apply_decomposed(element: &mut Element, dm: &Value) {
    let rotation = dm
        .get("Rotation")
        .cloned()
        .unwrap_or_else(|| Value::Object(Default::default()));
    let rx: f64 = jvalue_or(&rotation, "x", 0.0);
    let ry: f64 = jvalue_or(&rotation, "y", 0.0);
    let rz: f64 = jvalue_or(&rotation, "z", 0.0);

    let no_rot = rx.abs() < 1e-6 && ry.abs() < 1e-6 && rz.abs() < 1e-6;
    if !no_rot || (element.transform.b.abs() <= 1e-6 && element.transform.c.abs() <= 1e-6) {
        return;
    }

    let scaling = dm
        .get("Scaling")
        .cloned()
        .unwrap_or_else(|| Value::Object(Default::default()));
    let position = dm
        .get("Position")
        .cloned()
        .unwrap_or_else(|| Value::Object(Default::default()));
    let sx: f64 = jvalue_or(&scaling, "x", 1.0);
    let sy: f64 = jvalue_or(&scaling, "y", 1.0);
    let px: f64 = jvalue_or(&position, "x", 0.0);
    let py: f64 = jvalue_or(&position, "y", 0.0);

    let cr = rz.cos();
    let sr = rz.sin();
    element.transform.a = cr * sx;
    element.transform.b = sr * sx;
    element.transform.c = -sr * sy;
    element.transform.d = cr * sy;
    element.transform.tx = px;
    element.transform.ty = py;
}

fn parse_frame_legacy(fr_json: &Value) -> Frame {
    let mut fr = Frame {
        start: jvalue_or(fr_json, "I", 0),
        duration: jvalue_or(fr_json, "DU", 1),
        elements: Vec::new(),
    };

    if let Some(elements) = fr_json.get("E").and_then(Value::as_array) {
        for e_json in elements {
            if let Some(asi) = e_json.get("ASI") {
                let mut e = Element::new(ElementType::AtlasSprite);
                e.name = jstring_or(asi, "N", "");
                if let Some(m3d) = asi.get("M3D") {
                    e.transform = parse_m3d(m3d);
                }
                fr.elements.push(e);
            } else if let Some(si) = e_json.get("SI") {
                let mut e = Element::new(ElementType::SymbolInstance);
                e.name = jstring_or(si, "SN", "");
                e.first_frame = jvalue_or(si, "FF", 0);
                e.symbol_type = jstring_or(si, "ST", "");
                e.loop_mode = jstring_or(si, "LP", "");
                if let Some(m3d) = si.get("M3D") {
                    e.transform = parse_m3d(m3d);
                }
                // TRP (transform point) se ignora a propósito, igual que en el
                // renderer original de Adobe Animate.
                fr.elements.push(e);
            }
        }
    }

    fr
}

fn parse_frame_modern(fr_json: &Value) -> Frame {
    let mut fr = Frame {
        start: jvalue_or(fr_json, "index", 0),
        duration: jvalue_or(fr_json, "duration", 1),
        elements: Vec::new(),
    };

    if let Some(elements) = fr_json.get("elements").and_then(Value::as_array) {
        for e_json in elements {
            if let Some(asi) = e_json.get("ATLAS_SPRITE_instance") {
                let mut e = Element::new(ElementType::AtlasSprite);
                e.name = jstring_or(asi, "name", "");
                if let Some(m3d) = asi.get("Matrix3D") {
                    e.transform = parse_m3d(m3d);
                }
                if let Some(dm) = asi.get("DecomposedMatrix") {
                    apply_decomposed(&mut e, dm);
                }
                fr.elements.push(e);
            } else if let Some(si) = e_json.get("SYMBOL_Instance") {
                let mut e = Element::new(ElementType::SymbolInstance);
                e.name = jstring_or(si, "SYMBOL_name", "");
                e.first_frame = jvalue_or(si, "firstFrame", 0);
                e.symbol_type = jstring_or(si, "symbolType", "");
                e.loop_mode = jstring_or(si, "loop", "");
                if e.loop_mode.is_empty() && e.symbol_type.eq_ignore_ascii_case("movieclip") {
                    e.loop_mode = "singleframe".to_string();
                }
                if let Some(m3d) = si.get("Matrix3D") {
                    e.transform = parse_m3d(m3d);
                }
                if let Some(dm) = si.get("DecomposedMatrix") {
                    apply_decomposed(&mut e, dm);
                }
                fr.elements.push(e);
            }
        }
    }

    fr
}

/// Parsea un timeline en formato legacy (`L`/`FR`) o moderno (`LAYERS`/`Frames`).
pub fn parse_timeline(tl: &Value) -> Timeline {
    let mut timeline = Timeline::default();

    if let Some(layers) = tl.get("L").and_then(Value::as_array) {
        for layer_json in layers {
            let mut layer = Layer::default();
            if let Some(frames) = layer_json.get("FR").and_then(Value::as_array) {
                for fr_json in frames {
                    layer.frames.push(parse_frame_legacy(fr_json));
                }
            }
            timeline.layers.push(layer);
        }
    } else if let Some(layers) = tl.get("LAYERS").and_then(Value::as_array) {
        for layer_json in layers {
            let mut layer = Layer::default();
            if let Some(frames) = layer_json.get("Frames").and_then(Value::as_array) {
                for fr_json in frames {
                    layer.frames.push(parse_frame_modern(fr_json));
                }
            }
            timeline.layers.push(layer);
        }
    } else {
        return timeline;
    }

    let mut max_end = 0;
    for layer in &timeline.layers {
        for fr in &layer.frames {
            max_end = max_end.max(fr.start + fr.duration);
        }
    }
    timeline.total_frames = max_end;
    timeline
}
