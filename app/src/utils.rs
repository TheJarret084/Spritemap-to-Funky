use std::fs;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde_json::Value;

/// Lee un archivo de texto y elimina el BOM UTF-8 si está presente.
pub fn read_file_strip_bom(path: impl AsRef<Path>) -> Result<String, String> {
    let path = path.as_ref();
    let mut bytes =
        fs::read(path).map_err(|e| format!("no pude abrir archivo: {}: {}", path.display(), e))?;
    if bytes.len() >= 3 && bytes[0] == 0xEF && bytes[1] == 0xBB && bytes[2] == 0xBF {
        bytes.drain(0..3);
    }
    String::from_utf8(bytes)
        .map_err(|e| format!("archivo sin UTF-8 válido ({}): {}", path.display(), e))
}

pub fn split_csv(s: &str) -> Vec<String> {
    s.split(',')
        .filter(|part| !part.is_empty())
        .map(|part| part.to_string())
        .collect()
}

pub fn trim(s: &str) -> String {
    s.trim().to_string()
}

/// Parsea listas tipo `0,1,2`, `0..14` o `15..0`.
pub fn parse_indices(s: &str) -> Vec<i32> {
    let mut out = Vec::new();
    if s.is_empty() {
        return out;
    }
    for part in split_csv(s) {
        let part = trim(&part);
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once("..") {
            if let (Ok(a), Ok(b)) = (a.trim().parse::<i32>(), b.trim().parse::<i32>()) {
                if a <= b {
                    out.extend(a..=b);
                } else {
                    let mut i = a;
                    while i >= b {
                        out.push(i);
                        i -= 1;
                    }
                }
            }
        } else if let Ok(v) = part.parse::<i32>() {
            out.push(v);
        }
    }
    out
}

/// Reemplaza caracteres problemáticos para nombres de archivo/carpeta.
pub fn sanitize_name(s: &str) -> String {
    if s.is_empty() {
        return "main".to_string();
    }
    s.chars()
        .map(|c| match c {
            ' ' => '_',
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            other => other,
        })
        .collect()
}

pub fn jvalue_or<T>(j: &Value, key: &str, default: T) -> T
where
    T: DeserializeOwned,
{
    match j.get(key) {
        Some(v) if !v.is_null() => serde_json::from_value(v.clone()).unwrap_or(default),
        _ => default,
    }
}

pub fn jstring_or(j: &Value, key: &str, default: &str) -> String {
    j.get(key)
        .and_then(Value::as_str)
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
}

pub fn num_f64(v: &Value, default: f64) -> f64 {
    v.as_f64()
        .or_else(|| v.as_i64().map(|n| n as f64))
        .or_else(|| v.as_u64().map(|n| n as f64))
        .unwrap_or(default)
}

pub fn num_i32(v: &Value, default: i32) -> i32 {
    v.as_i64()
        .or_else(|| v.as_u64().map(|n| n as i64))
        .map(|n| n as i32)
        .unwrap_or(default)
}

/// Extrae atributos `clave="valor"` de una etiqueta XML.
pub fn xml_attrs(tag: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let bytes = tag.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let value_start = i + 1;
            let mut value_end = value_start;
            while value_end < bytes.len() && bytes[value_end] != b'"' {
                value_end += 1;
            }
            if value_end >= bytes.len() {
                break;
            }

            let mut eq = i;
            while eq > 0 && bytes[eq - 1].is_ascii_whitespace() {
                eq -= 1;
            }
            if eq > 0 && bytes[eq - 1] == b'=' {
                let mut key_end = eq - 1;
                while key_end > 0 && bytes[key_end - 1].is_ascii_whitespace() {
                    key_end -= 1;
                }
                let mut key_start = key_end;
                while key_start > 0
                    && (bytes[key_start - 1].is_ascii_alphanumeric()
                        || bytes[key_start - 1] == b'_')
                {
                    key_start -= 1;
                }
                if key_start < key_end {
                    out.push((
                        tag[key_start..key_end].to_string(),
                        tag[value_start..value_end].to_string(),
                    ));
                }
            }
            i = value_end + 1;
        } else {
            i += 1;
        }
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 estándar (con padding) para incrustar previews en la UI.
pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64[((n >> 18) & 63) as usize] as char);
        out.push(B64[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(B64[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(B64[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}
