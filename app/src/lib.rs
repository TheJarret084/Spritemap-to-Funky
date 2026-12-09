//! Núcleo de Spritemap to Funky.
//!
//! Este crate contiene todo el backend: parseo de Animation.json /
//! spritemap1.json / anims.xml / anims.json, render de frames, exportación de
//! PNG y `.ase`, i18n y un pequeño servidor JSON por stdin/stdout para que
//! cualquier UI (la incluida en `ui/` u otra) pueda conectarse.

pub mod animlist;
pub mod api;
pub mod cli;
pub mod exporter;
pub mod exporter_ase;
pub mod i18n;
pub mod math;
pub mod parser;
pub mod render;
pub mod types;
pub mod utils;
pub mod web;

pub use exporter::{run_export, ExportRequest};
pub use types::{
    AnimDef, Bounds, Element, ElementType, Frame, Image, Layer, Sprite, Symbol, Timeline, Transform,
};
