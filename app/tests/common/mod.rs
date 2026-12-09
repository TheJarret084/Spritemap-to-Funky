//! Utilidades compartidas por las pruebas de integración.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use spritemap_funky::types::Image;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Directorio temporal que se borra al salir (sin dependencias externas).
pub struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub fn new(tag: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "spritemap_funky_test_{}_{}_{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed),
            tag
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("crear directorio temporal");
        Self { path }
    }

    pub fn join(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Proyecto mínimo: un símbolo `walk` con un sprite de atlas, repetido 3 frames.
pub struct Fixture {
    pub dir: TempDir,
    pub anim_json: PathBuf,
    pub atlas_json: PathBuf,
}

pub const ANIM_JSON: &str = r#"{
  "ANIMATION": {
    "SYMBOL_name": "main",
    "TIMELINE": {
      "LAYERS": [
        {
          "Frames": [
            {
              "index": 0,
              "duration": 3,
              "elements": [
                {
                  "SYMBOL_Instance": {
                    "SYMBOL_name": "walk",
                    "firstFrame": 0,
                    "symbolType": "movieclip",
                    "loop": "loop",
                    "Matrix3D": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
                  }
                }
              ]
            }
          ]
        }
      ]
    }
  },
  "SYMBOL_DICTIONARY": {
    "Symbols": [
      {
        "SYMBOL_name": "walk",
        "TIMELINE": {
          "LAYERS": [
            {
              "Frames": [
                {
                  "index": 0,
                  "duration": 3,
                  "elements": [
                    {
                      "ATLAS_SPRITE_instance": {
                        "name": "sprite_a",
                        "Matrix3D": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1]
                      }
                    }
                  ]
                }
              ]
            }
          ]
        }
      }
    ]
  }
}"#;

pub const ATLAS_JSON: &str = r#"{
  "ATLAS": {
    "SPRITES": [
      {
        "SPRITE": {
          "name": "sprite_a",
          "x": 0,
          "y": 0,
          "w": 4,
          "h": 4,
          "rotated": false
        }
      }
    ],
    "meta": {
      "image": "spritemap1.png"
    }
  }
}"#;

pub fn make_fixture(tag: &str) -> Fixture {
    let dir = TempDir::new(tag);
    let anim_json = dir.join("Animation.json");
    let atlas_json = dir.join("spritemap1.json");

    fs::write(&anim_json, ANIM_JSON).expect("escribir Animation.json");
    fs::write(&atlas_json, ATLAS_JSON).expect("escribir spritemap1.json");
    write_atlas_png(&dir.join("spritemap1.png"));

    Fixture {
        dir,
        anim_json,
        atlas_json,
    }
}

/// Atlas 8x8 rojo; el sprite usa el cuadrante superior izquierdo de 4x4.
pub fn write_atlas_png(path: &Path) {
    let mut img = Image::new(8, 8);
    for pixel in img.pixels.as_chunks_mut::<4>().0 {
        pixel.copy_from_slice(&[255, 0, 0, 255]);
    }
    img.write_png(path).expect("escribir atlas PNG");
}
