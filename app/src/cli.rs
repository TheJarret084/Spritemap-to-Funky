use std::env;
use std::path::PathBuf;

use crate::api::run_server;
use crate::exporter::{run_export, ExportRequest};
use crate::web::{run_ui, WebConfig};

fn print_help() {
    println!(
        "Spritemap to Funky (Rust)\n\
         \n\
         Uso:\n\
           spritemap_funky ui [--host 127.0.0.1] [--port 8765] [--no-browser]\n\
           spritemap_funky serve\n\
           spritemap_funky export <Animation.json> <spritemap1.json> [out_dir] [anims.xml]\n\
           spritemap_funky <Animation.json> <spritemap1.json> [out_dir] [anims.xml]\n\
         \n\
         `ui` abre la interfaz web incluida en el propio ejecutable.\n\
         `serve` habla JSON por líneas (stdin/stdout) para integraciones."
    );
}

fn parse_flag_value(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        if args[i] == name {
            return args.get(i + 1).cloned();
        }
        if let Some(value) = args[i].strip_prefix(&format!("{name}=")) {
            return Some(value.to_string());
        }
        i += 1;
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn default_work_dir() -> PathBuf {
    if let Ok(dir) = env::var("SPRITEMAP_WORK_DIR") {
        if !dir.trim().is_empty() {
            return PathBuf::from(dir);
        }
    }
    std::env::temp_dir().join("spritemap-to-funky-work")
}

fn run_ui_cli(args: &[String]) -> i32 {
    let host = parse_flag_value(args, "--host").unwrap_or_else(|| "127.0.0.1".to_string());
    let port = parse_flag_value(args, "--port")
        .and_then(|p| p.parse::<u16>().ok())
        .unwrap_or(8765);
    let open_browser = !has_flag(args, "--no-browser");
    let work_dir = parse_flag_value(args, "--work-dir")
        .map(PathBuf::from)
        .unwrap_or_else(default_work_dir);

    run_ui(WebConfig {
        host,
        port,
        open_browser,
        work_dir,
    })
}

fn run_export_cli(args: &[String]) -> i32 {
    if args.len() < 2 {
        eprintln!("uso: spritemap_funky <Animation.json> <spritemap1.json> [out_dir] [anims.xml]");
        return 1;
    }

    let mut req = ExportRequest::new(&args[0], &args[1]);
    req.out_dir = args
        .get(2)
        .filter(|s| !s.is_empty())
        .cloned()
        .unwrap_or_else(|| "out".to_string());
    req.xml_path = args.get(3).cloned().unwrap_or_default();

    let (code, log) = run_export(&req, |_, _, _| {});
    if !log.is_empty() {
        if code == 0 {
            print!("{}", log);
        } else {
            eprint!("{}", log);
        }
    }
    code
}

/// Punto de entrada compartido por los dos binarios del crate.
pub fn run() -> i32 {
    let args: Vec<String> = env::args().collect();

    if args.len() >= 2 {
        match args[1].as_str() {
            "ui" | "--ui" | "web" => return run_ui_cli(&args[2..]),
            "serve" | "--serve" | "server" => return run_server(),
            "export" => return run_export_cli(&args[2..]),
            "-h" | "--help" | "help" => {
                print_help();
                return 0;
            }
            _ => {}
        }
    }

    run_export_cli(&args[1..])
}
