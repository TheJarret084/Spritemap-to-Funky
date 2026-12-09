use std::collections::HashMap;
use std::path::Path;

use crate::utils::{read_file_strip_bom, xml_attrs};

fn replace_all(s: &mut String, from: &str, to: &str) {
    if from.is_empty() {
        return;
    }
    let mut pos = 0;
    while let Some(found) = s[pos..].find(from) {
        let start = pos + found;
        s.replace_range(start..start + from.len(), to);
        pos = start + to.len();
    }
}

fn decode_xml_entities(mut s: String) -> String {
    replace_all(&mut s, "&quot;", "\"");
    replace_all(&mut s, "&apos;", "'");
    replace_all(&mut s, "&lt;", "<");
    replace_all(&mut s, "&gt;", ">");
    replace_all(&mut s, "&amp;", "&");
    s
}

fn unescape_backslash(mut s: String) -> String {
    replace_all(&mut s, "\\n", "\n");
    replace_all(&mut s, "\\t", "\t");
    s
}

#[derive(Default)]
pub struct I18n {
    strings: HashMap<String, String>,
    fallback: HashMap<String, String>,
}

impl I18n {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load_xml(&mut self, path: &str) -> Result<(), String> {
        self.strings.clear();
        if path.is_empty() {
            return Err("empty path".to_string());
        }

        let xml = read_file_strip_bom(Path::new(path))?;
        let mut from = 0usize;

        while let Some(rel) = xml[from..].find("<string") {
            let start = from + rel;
            let after = start + "<string".len();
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
            let open_end = after + gt_rel;
            let Some(close_rel) = xml[open_end + 1..].find("</string>") else {
                break;
            };
            let close_start = open_end + 1 + close_rel;

            let tag = &xml[start..=open_end];
            let mut key = String::new();
            for (k, v) in xml_attrs(tag) {
                if k == "key" || k == "id" || k == "name" {
                    key = v;
                }
            }
            from = close_start + "</string>".len();

            if key.is_empty() {
                continue;
            }

            let value = &xml[open_end + 1..close_start];
            let value = unescape_backslash(decode_xml_entities(value.to_string()));
            self.strings.insert(key, value.trim().to_string());
        }

        if self.strings.is_empty() {
            return Err("no <string> entries".to_string());
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.strings.clear();
    }

    pub fn tr(&mut self, key: &str, fallback: &str) -> String {
        if let Some(value) = self.strings.get(key) {
            return value.clone();
        }
        if let Some(value) = self.fallback.get(key) {
            return value.clone();
        }
        self.fallback.insert(key.to_string(), fallback.to_string());
        fallback.to_string()
    }

    pub fn strings(&self) -> &HashMap<String, String> {
        &self.strings
    }
}
