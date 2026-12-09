use std::env;

use crate::api::run_server;
use crate::exporter::{run_export, ExportRequest};

fn print_help() {
    println!(
        "Spritemap to Funky (Rust)\n\
         \n\
         Uso:\n\
           spritemap_funky <Animation.json> <spritemap1.json> [out_dir] [anims.xml]\n\
           spritemap_funky export <Animation.json> <spritemap1.json> [out_dir] [anims.xml]\n\
           spritemap_funky serve\n\
         \n\
         `serve` habla JSON por líneas (stdin/stdout) para que la UI se conecte."
    );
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
