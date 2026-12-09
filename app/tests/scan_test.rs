use std::fs;
use std::path::Path;

use spritemap_funky::animlist::{
    load_anims_from_animlist_json, refresh_anims, scan_paths, write_temp_xml, AnimItem,
};
use spritemap_funky::parser::parse_anim_xml;
use spritemap_funky::utils::{base64_encode, parse_indices, sanitize_name, split_csv, xml_attrs};

fn manifest(relative: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

#[test]
fn escanea_el_proyecto_gf_y_su_xml() {
    let sprite = manifest("source_test/sprite/gf");
    let xml = manifest("source_test/data/gf.xml");
    assert!(sprite.is_dir(), "falta {}", sprite.display());
    assert!(xml.is_file(), "falta {}", xml.display());

    let paths = scan_paths(&[
        sprite.to_string_lossy().to_string(),
        xml.to_string_lossy().to_string(),
    ]);

    assert!(paths.anim_json.ends_with("Animation.json"));
    assert!(paths.atlas_json.ends_with("spritemap1.json"));
    assert!(paths.atlas_png.ends_with("spritemap1.png"));
    assert!(paths.xml.ends_with("gf.xml"));

    let anims = refresh_anims(&paths);
    assert_eq!(anims.len(), 11, "anims: {anims:?}");
    assert!(anims.iter().any(|a| a.name == "cheer"));
}

#[test]
fn el_anims_json_tiene_prioridad_y_se_parsea() {
    let sprite = manifest("source_test/sprite/bfFTT");
    let anims_json = manifest("source_test/data/bf.json");
    assert!(sprite.is_dir(), "falta {}", sprite.display());

    let direct = load_anims_from_animlist_json(&anims_json).expect("leer bf.json");
    assert_eq!(direct.len(), 63);
    assert_eq!(direct[0].name, "idle");
    assert_eq!(direct[0].source, "bf idle normal");

    let paths = scan_paths(&[
        sprite.to_string_lossy().to_string(),
        anims_json.to_string_lossy().to_string(),
    ]);
    assert!(paths.anims_json.ends_with("bf.json"));

    let anims = refresh_anims(&paths);
    assert_eq!(anims.len(), 63);
    assert_eq!(anims[0].name, "idle");
}

#[test]
fn el_xml_temporal_se_puede_volver_a_leer() {
    let items = vec![AnimItem {
        name: "salida".to_string(),
        source: "walk".to_string(),
        indices: "0,2..3".to_string(),
    }];

    let path = write_temp_xml(&items).expect("escribir XML temporal");
    let defs = parse_anim_xml(Path::new(&path)).expect("leer XML temporal");
    let _ = fs::remove_file(&path);

    assert_eq!(defs.len(), 1);
    assert_eq!(defs[0].name, "salida");
    assert_eq!(defs[0].source_anim, "walk");
    assert_eq!(defs[0].indices, vec![0, 2, 3]);
}

#[test]
fn utilidades_de_texto_y_base64() {
    assert_eq!(parse_indices("0,2..4,6..3"), vec![0, 2, 3, 4, 6, 5, 4, 3]);
    assert!(parse_indices("").is_empty());
    assert_eq!(split_csv("a,,b"), vec!["a".to_string(), "b".to_string()]);
    assert_eq!(sanitize_name("GF Cheer"), "GF_Cheer");
    assert_eq!(sanitize_name("a/b:c*d?e\"f<g>h|i j"), "a_b_c_d_e_f_g_h_i_j");
    assert_eq!(sanitize_name(""), "main");
    assert_eq!(base64_encode(b"hola"), "aG9sYQ==");

    let attrs = xml_attrs(r#"<anim name="walk" anim="walk_loop" indices="0,1"/>"#);
    assert!(attrs.contains(&("name".to_string(), "walk".to_string())));
    assert!(attrs.contains(&("anim".to_string(), "walk_loop".to_string())));
    assert!(attrs.contains(&("indices".to_string(), "0,1".to_string())));
}
