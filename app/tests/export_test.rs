mod common;

use std::fs;
use std::path::Path;
use std::process::Command;

use common::make_fixture;
use spritemap_funky::exporter::{run_export, ExportRequest};
use spritemap_funky::types::Image;

fn rgba_at(img: &Image, x: i32, y: i32) -> [u8; 4] {
    let idx = ((y as usize * img.w as usize) + x as usize) * 4;
    [
        img.pixels[idx],
        img.pixels[idx + 1],
        img.pixels[idx + 2],
        img.pixels[idx + 3],
    ]
}

#[test]
fn exporta_todos_los_frames_del_timeline_principal() {
    let fixture = make_fixture("frames");
    let out = fixture.dir.join("out");
    let req = ExportRequest {
        animation_path: fixture.anim_json.to_string_lossy().to_string(),
        atlas_path: fixture.atlas_json.to_string_lossy().to_string(),
        out_dir: out.to_string_lossy().to_string(),
        xml_path: String::new(),
        aseprite_path: String::new(),
        export_ase: false,
        export_frames: true,
    };

    let mut events = Vec::new();
    let (code, log) = run_export(&req, |current, total, name| {
        events.push((current, total, name.to_string()));
    });

    assert_eq!(code, 0, "log: {log}");
    assert_eq!(events.first(), Some(&(0, 6, String::new())));
    assert_eq!(events.last(), Some(&(6, 6, "walk".to_string())));

    for frame in 0..3 {
        for anim in ["main", "walk"] {
            let png = out.join(format!("{anim}/{anim}_{frame:04}.png"));
            assert!(png.is_file(), "falta {}", png.display());
            let img = Image::from_png(&png).expect("leer PNG exportado");
            assert_eq!((img.w, img.h), (4, 4));
            assert_eq!(rgba_at(&img, 0, 0), [255, 0, 0, 255]);
            assert_eq!(rgba_at(&img, 3, 3), [255, 0, 0, 255]);
        }
    }
}

#[test]
fn exporta_solo_los_indices_del_xml() {
    let fixture = make_fixture("xml");
    let xml = fixture.dir.join("anims.xml");
    fs::write(
        &xml,
        "<character>\n  <anim name=\"walk_out\" anim=\"walk\" indices=\"1\"/>\n</character>\n",
    )
    .expect("escribir anims.xml");

    let out = fixture.dir.join("out-xml");
    let req = ExportRequest {
        animation_path: fixture.anim_json.to_string_lossy().to_string(),
        atlas_path: fixture.atlas_json.to_string_lossy().to_string(),
        out_dir: out.to_string_lossy().to_string(),
        xml_path: xml.to_string_lossy().to_string(),
        aseprite_path: String::new(),
        export_ase: false,
        export_frames: true,
    };

    let mut last = (0, 0, String::new());
    let (code, log) = run_export(&req, |current, total, name| {
        last = (current, total, name.to_string());
    });

    assert_eq!(code, 0, "log: {log}");
    assert_eq!(last, (1, 1, "walk_out".to_string()));
    assert!(out.join("walk_out/walk_out_0000.png").is_file());
    assert!(!out.join("walk_out/walk_out_0001.png").exists());
    assert!(!out.join("main").exists());
}

#[test]
fn falla_con_mensaje_claro_si_no_encuentra_el_atlas_png() {
    let fixture = make_fixture("sin-atlas");
    fs::remove_file(fixture.dir.join("spritemap1.png")).expect("borrar PNG");

    let req = ExportRequest {
        animation_path: fixture.anim_json.to_string_lossy().to_string(),
        atlas_path: fixture.atlas_json.to_string_lossy().to_string(),
        out_dir: fixture.dir.join("out").to_string_lossy().to_string(),
        xml_path: String::new(),
        aseprite_path: String::new(),
        export_ase: false,
        export_frames: true,
    };

    let (code, log) = run_export(&req, |_, _, _| {});
    assert_eq!(code, 2);
    assert!(
        log.contains("no pude cargar atlas PNG"),
        "log inesperado: {log}"
    );
}

#[test]
fn el_binario_cli_exporta_frames() {
    let fixture = make_fixture("cli");
    let out = fixture.dir.join("out-cli");
    let output = Command::new(env!("CARGO_BIN_EXE_spritemap_funky"))
        .arg(&fixture.anim_json)
        .arg(&fixture.atlas_json)
        .arg(&out)
        .output()
        .expect("ejecutar spritemap_funky");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        Path::new(&out).join("main/main_0000.png").is_file(),
        "el CLI no generó el frame esperado"
    );
}
