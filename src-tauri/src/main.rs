// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match dex_lib::cli::parse_cli_args(&args) {
        Ok(Some(cmd)) => match dex_lib::cli::run_cli(cmd) {
            Ok(out) => {
                if !out.is_empty() {
                    println!("{out}");
                }
            }
            Err(err) => {
                eprintln!("{err}");
                std::process::exit(1);
            }
        },
        Ok(None) => dex_lib::run(),
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(2);
        }
    }
}
