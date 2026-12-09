use std::collections::HashMap;

use crate::math::{invert, multiply};
use crate::types::{Bounds, Element, ElementType, Frame, Image, Sprite, Symbol, Transform};

fn blend_pixel(dst: &mut [u8], src: &[u8]) {
    let sr = src[0] as f32 / 255.0;
    let sg = src[1] as f32 / 255.0;
    let sb = src[2] as f32 / 255.0;
    let sa = src[3] as f32 / 255.0;

    let dr = dst[0] as f32 / 255.0;
    let dg = dst[1] as f32 / 255.0;
    let db = dst[2] as f32 / 255.0;
    let da = dst[3] as f32 / 255.0;

    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        dst[0] = 0;
        dst[1] = 0;
        dst[2] = 0;
        dst[3] = 0;
        return;
    }

    let out_r = (sr * sa + dr * da * (1.0 - sa)) / out_a;
    let out_g = (sg * sa + dg * da * (1.0 - sa)) / out_a;
    let out_b = (sb * sa + db * da * (1.0 - sa)) / out_a;

    dst[0] = (out_r.clamp(0.0, 1.0) * 255.0) as u8;
    dst[1] = (out_g.clamp(0.0, 1.0) * 255.0) as u8;
    dst[2] = (out_b.clamp(0.0, 1.0) * 255.0) as u8;
    dst[3] = (out_a.clamp(0.0, 1.0) * 255.0) as u8;
}

/// Dibuja un sprite del atlas aplicando una transformación afín.
pub fn draw_sprite_affine(atlas: &Image, spr: &Sprite, t: &Transform, canvas: &mut Image) {
    let draw_w = if spr.rotated { spr.h } else { spr.w };
    let draw_h = if spr.rotated { spr.w } else { spr.h };
    if draw_w <= 0 || draw_h <= 0 || canvas.w <= 0 || canvas.h <= 0 {
        return;
    }

    let dw = draw_w as f64;
    let dh = draw_h as f64;
    let x0 = t.tx;
    let y0 = t.ty;
    let x1 = t.a * dw + t.tx;
    let y1 = t.b * dw + t.ty;
    let x2 = t.c * dh + t.tx;
    let y2 = t.d * dh + t.ty;
    let x3 = t.a * dw + t.c * dh + t.tx;
    let y3 = t.b * dw + t.d * dh + t.ty;

    let minx = x0.min(x1).min(x2).min(x3).floor();
    let maxx = x0.max(x1).max(x2).max(x3).ceil();
    let miny = y0.min(y1).min(y2).min(y3).floor();
    let maxy = y0.max(y1).max(y2).max(y3).ceil();

    let Some(inv) = invert(t) else {
        return;
    };

    let ix0 = (minx as i32).max(0);
    let ix1 = (maxx as i32).min(canvas.w - 1);
    let iy0 = (miny as i32).max(0);
    let iy1 = (maxy as i32).min(canvas.h - 1);

    for y in iy0..=iy1 {
        for x in ix0..=ix1 {
            let sx = inv.a * x as f64 + inv.c * y as f64 + inv.tx;
            let sy = inv.b * x as f64 + inv.d * y as f64 + inv.ty;
            if sx < 0.0 || sy < 0.0 || sx >= dw || sy >= dh {
                continue;
            }

            let (ax, ay) = if !spr.rotated {
                (spr.x + sx as i32, spr.y + sy as i32)
            } else {
                // Atlas rotado 90° en sentido horario.
                (spr.x + (spr.w - 1 - sy as i32), spr.y + sx as i32)
            };

            if ax < 0 || ay < 0 || ax >= atlas.w || ay >= atlas.h {
                continue;
            }

            let src_index = ((ay as usize * atlas.w as usize) + ax as usize) * 4;
            if src_index + 3 >= atlas.pixels.len() {
                continue;
            }
            if atlas.pixels[src_index + 3] == 0 {
                continue;
            }
            let dst_index = ((y as usize * canvas.w as usize) + x as usize) * 4;
            if dst_index + 3 >= canvas.pixels.len() {
                continue;
            }

            let src = &atlas.pixels[src_index..src_index + 4];
            blend_pixel(&mut canvas.pixels[dst_index..dst_index + 4], src);
        }
    }
}

fn find_frame(layer: &crate::types::Layer, frame: i32) -> Option<&Frame> {
    layer
        .frames
        .iter()
        .find(|f| frame >= f.start && frame < f.start + f.duration)
}

pub fn resolve_child_frame(
    e: &Element,
    parent_frame: i32,
    instance_start: i32,
    child_total: i32,
) -> i32 {
    if child_total <= 0 {
        return 0;
    }

    let mut rel = parent_frame - instance_start;
    if rel < 0 {
        rel = 0;
    }
    let mut base = rel + e.first_frame;
    let loop_mode = e.loop_mode.to_ascii_lowercase();

    if loop_mode == "sf" || loop_mode == "singleframe" || loop_mode == "single_frame" {
        return e.first_frame.clamp(0, child_total - 1);
    }
    if loop_mode == "po" || loop_mode == "playonce" || loop_mode == "play_once" {
        return base.min(child_total - 1);
    }

    if base < 0 {
        base = 0;
    }
    base % child_total
}

#[allow(clippy::too_many_arguments)]
pub fn accumulate_bounds_symbol(
    sym: &Symbol,
    frame: i32,
    parent: &Transform,
    symbols: &HashMap<String, Symbol>,
    atlas: &HashMap<String, Sprite>,
    bounds: &mut Bounds,
) {
    for layer in &sym.timeline.layers {
        let Some(fr) = find_frame(layer, frame) else {
            continue;
        };
        for e in &fr.elements {
            let t = multiply(parent, &e.transform);
            if e.element_type == ElementType::AtlasSprite {
                let Some(spr) = atlas.get(&e.name) else {
                    continue;
                };
                let draw_w = if spr.rotated { spr.h } else { spr.w } as f64;
                let draw_h = if spr.rotated { spr.w } else { spr.h } as f64;

                let x0 = t.tx;
                let y0 = t.ty;
                let x1 = t.a * draw_w + t.tx;
                let y1 = t.b * draw_w + t.ty;
                let x2 = t.c * draw_h + t.tx;
                let y2 = t.d * draw_h + t.ty;
                let x3 = t.a * draw_w + t.c * draw_h + t.tx;
                let y3 = t.b * draw_w + t.d * draw_h + t.ty;

                let minx = x0.min(x1).min(x2).min(x3);
                let maxx = x0.max(x1).max(x2).max(x3);
                let miny = y0.min(y1).min(y2).min(y3);
                let maxy = y0.max(y1).max(y2).max(y3);

                if !bounds.initialized {
                    bounds.minx = minx;
                    bounds.maxx = maxx;
                    bounds.miny = miny;
                    bounds.maxy = maxy;
                    bounds.initialized = true;
                } else {
                    bounds.minx = bounds.minx.min(minx);
                    bounds.maxx = bounds.maxx.max(maxx);
                    bounds.miny = bounds.miny.min(miny);
                    bounds.maxy = bounds.maxy.max(maxy);
                }
            } else {
                let Some(child) = symbols.get(&e.name) else {
                    continue;
                };
                let child_frame =
                    resolve_child_frame(e, frame, fr.start, child.timeline.total_frames);
                accumulate_bounds_symbol(child, child_frame, &t, symbols, atlas, bounds);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn render_symbol(
    sym: &Symbol,
    frame: i32,
    parent: &Transform,
    symbols: &HashMap<String, Symbol>,
    atlas: &HashMap<String, Sprite>,
    atlas_img: &Image,
    canvas: &mut Image,
) {
    // Capas de abajo hacia arriba.
    for li in (0..sym.timeline.layers.len()).rev() {
        let layer = &sym.timeline.layers[li];
        let Some(fr) = find_frame(layer, frame) else {
            continue;
        };
        for e in &fr.elements {
            let t = multiply(parent, &e.transform);
            if e.element_type == ElementType::AtlasSprite {
                if let Some(spr) = atlas.get(&e.name) {
                    draw_sprite_affine(atlas_img, spr, &t, canvas);
                }
            } else if let Some(child) = symbols.get(&e.name) {
                let child_frame =
                    resolve_child_frame(e, frame, fr.start, child.timeline.total_frames);
                render_symbol(child, child_frame, &t, symbols, atlas, atlas_img, canvas);
            }
        }
    }
}
