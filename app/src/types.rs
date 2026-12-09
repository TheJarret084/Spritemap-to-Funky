use std::path::Path;

/// Matriz afín 2D usada por los timelines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub tx: f64,
    pub ty: f64,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            a: 1.0,
            b: 0.0,
            c: 0.0,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        }
    }
}

/// Rectángulo de un sprite dentro del atlas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sprite {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub rotated: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ElementType {
    AtlasSprite,
    SymbolInstance,
}

#[derive(Clone, Debug)]
pub struct Element {
    pub element_type: ElementType,
    pub name: String,
    pub transform: Transform,
    pub first_frame: i32,
    pub symbol_type: String,
    pub loop_mode: String,
}

impl Element {
    pub fn new(element_type: ElementType) -> Self {
        Self {
            element_type,
            name: String::new(),
            transform: Transform::default(),
            first_frame: 0,
            symbol_type: String::new(),
            loop_mode: String::new(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub start: i32,
    pub duration: i32,
    pub elements: Vec<Element>,
}

#[derive(Clone, Debug, Default)]
pub struct Layer {
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, Default)]
pub struct Timeline {
    pub layers: Vec<Layer>,
    pub total_frames: i32,
}

#[derive(Clone, Debug, Default)]
pub struct Symbol {
    pub name: String,
    pub timeline: Timeline,
}

/// Definición de animación leída desde `anims.xml` o `anims.json`.
#[derive(Clone, Debug, Default)]
pub struct AnimDef {
    pub name: String,
    pub source_anim: String,
    pub indices: Vec<i32>,
}

/// Imagen RGBA de 8 bits por canal.
#[derive(Clone, Debug, Default)]
pub struct Image {
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn new(w: i32, h: i32) -> Self {
        let len = if w > 0 && h > 0 {
            (w as usize) * (h as usize) * 4
        } else {
            0
        };
        Self {
            w,
            h,
            pixels: vec![0; len],
        }
    }

    /// Carga cualquier PNG y lo normaliza a RGBA8.
    pub fn from_png(path: &Path) -> Result<Self, String> {
        let decoded = image::open(path).map_err(|e| e.to_string())?;
        let rgba = decoded.to_rgba8();
        let (w, h) = rgba.dimensions();
        Ok(Self {
            w: w as i32,
            h: h as i32,
            pixels: rgba.into_raw(),
        })
    }

    pub fn write_png(&self, path: &Path) -> Result<(), String> {
        if self.w <= 0 || self.h <= 0 {
            return Err("imagen vacía".to_string());
        }
        let expected = (self.w as usize) * (self.h as usize) * 4;
        if self.pixels.len() < expected {
            return Err("buffer de imagen incompleto".to_string());
        }
        let buffer = image::RgbaImage::from_raw(
            self.w as u32,
            self.h as u32,
            self.pixels[..expected].to_vec(),
        )
        .ok_or_else(|| "buffer de imagen inválido".to_string())?;
        buffer
            .save_with_format(path, image::ImageFormat::Png)
            .map_err(|e| e.to_string())
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Bounds {
    pub minx: f64,
    pub miny: f64,
    pub maxx: f64,
    pub maxy: f64,
    pub initialized: bool,
}
