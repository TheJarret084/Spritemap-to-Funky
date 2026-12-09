use std::fs;
use std::path::Path;
use std::process::Command;

fn lua_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            _ => out.push(c),
        }
    }
    out
}

fn to_lua_path(s: &str) -> String {
    s.replace('\\', "/")
}

fn log_line(log: &mut String, msg: &str) {
    log.push_str(msg);
    log.push('\n');
}

/// Construye un `.ase` a partir de las capas PNG temporales usando Aseprite CLI.
pub fn export_ase_from_layers(
    layers_dir: &Path,
    layer_names: &[String],
    frame_count: i32,
    out_ase: &Path,
    aseprite_path: &str,
    log: &mut String,
) -> i32 {
    if layer_names.is_empty() || frame_count <= 0 {
        return 0;
    }

    let script_path = layers_dir.join("_build_ase.lua");
    let out_path_lua = lua_escape(&to_lua_path(&out_ase.to_string_lossy()));
    let layers_dir_lua = lua_escape(&to_lua_path(&layers_dir.to_string_lossy()));

    let mut lua = String::new();
    lua.push_str(&format!("local out_path = \"{}\"\n", out_path_lua));
    lua.push_str(&format!("local layers_dir = \"{}\"\n", layers_dir_lua));
    lua.push_str("local layer_names = {");
    for (i, name) in layer_names.iter().enumerate() {
        if i > 0 {
            lua.push(',');
        }
        lua.push('"');
        lua.push_str(&lua_escape(name));
        lua.push('"');
    }
    lua.push_str("}\n");
    lua.push_str(&format!("local frame_count = {}\n", frame_count));
    lua.push_str("local function img_path(layer, idx)\n");
    lua.push_str("  return layers_dir .. '/' .. layer .. '/' .. layer .. '_' .. string.format('%04d', idx) .. '.png'\n");
    lua.push_str("end\n");
    lua.push_str("local first_img = Image{ fromFile = img_path(layer_names[1], 0) }\n");
    lua.push_str("local spr = Sprite(first_img.width, first_img.height)\n");
    lua.push_str("for i=2,frame_count do spr:newFrame() end\n");
    lua.push_str("if #spr.layers > 0 then spr:deleteLayer(spr.layers[1]) end\n");
    lua.push_str("for _, name in ipairs(layer_names) do\n");
    lua.push_str("  local layer = spr:newLayer()\n");
    lua.push_str("  layer.name = name\n");
    lua.push_str("  for i=0,frame_count-1 do\n");
    lua.push_str("    local img = Image{ fromFile = img_path(name, i) }\n");
    lua.push_str("    spr:newCel(layer, spr.frames[i+1], img, Point(0,0))\n");
    lua.push_str("  end\n");
    lua.push_str("end\n");
    lua.push_str("spr:saveAs(out_path)\n");

    if let Err(e) = fs::write(&script_path, lua.as_bytes()) {
        log_line(
            log,
            &format!(
                "no pude escribir script lua: {}: {}",
                script_path.display(),
                e
            ),
        );
        return 2;
    }

    let exe = if aseprite_path.is_empty() {
        "aseprite"
    } else {
        aseprite_path
    };

    let _ = fs::remove_file(out_ase);

    // `output()` captura stdout/stderr para no contaminar el protocolo JSON
    // cuando el backend corre en modo `serve`.
    let output = Command::new(exe)
        .arg("-b")
        .arg("--script")
        .arg(&script_path)
        .output();

    let _ = fs::remove_file(&script_path);

    match output {
        Ok(output) => {
            let code = output.status.code().unwrap_or(-1);
            if code != 0 {
                log_line(
                    log,
                    &format!(
                        "comando fallo ({}): {} -b --script {}",
                        code,
                        exe,
                        script_path.display()
                    ),
                );
                let stderr = String::from_utf8_lossy(&output.stderr);
                let stderr = stderr.trim();
                if !stderr.is_empty() {
                    log_line(log, stderr);
                }
            } else {
                log_line(log, &format!("aseprite: {}", out_ase.display()));
            }
            code
        }
        Err(e) => {
            log_line(
                log,
                &format!(
                    "comando fallo (-1): {} -b --script {}: {}",
                    exe,
                    script_path.display(),
                    e
                ),
            );
            -1
        }
    }
}
