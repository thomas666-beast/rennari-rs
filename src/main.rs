use rennari::generator::{Kind, Source, default_name, generate};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "Usage:
  rennari generate lite_app [NAME] [--path DIR | --git URL] (alias: lite)
  rennari generate app [NAME] [--path DIR | --git URL]
  rennari --version
  rennari help

Lite creates readable server/client binaries; App creates a Cargo workspace.
Both use YAML configuration and TOKEN_APP, without token environment exports.
Defaults: rennari_lite and rennari_app. Existing destinations are never replaced.
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("help" | "--help" | "-h") if args.len() == 1 => {
            print!("{USAGE}");
            ExitCode::SUCCESS
        }
        Some("version" | "--version") if args.len() == 1 => {
            println!("rennari {}", rennari::VERSION);
            ExitCode::SUCCESS
        }
        Some("generate") => run_generate(&args[1..]),
        _ => usage_error(),
    }
}

fn usage_error() -> ExitCode {
    eprint!("{USAGE}");
    ExitCode::from(2)
}

fn run_generate(args: &[String]) -> ExitCode {
    let mut positional = Vec::new();
    let mut source = None;
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "--path" | "--git" => {
                if source.is_some() {
                    return usage_error();
                }
                let Some(value) = iter.next() else {
                    return usage_error();
                };
                if value.starts_with("--") || value.is_empty() {
                    return usage_error();
                }
                source = Some(if arg == "--path" {
                    Source::Path(PathBuf::from(value))
                } else {
                    Source::Git(value.clone())
                });
            }
            flag if flag.starts_with('-') => return usage_error(),
            value => positional.push(value.to_owned()),
        }
    }
    let kind = match positional.first().map(String::as_str) {
        Some("lite" | "lite_app") => Kind::Lite,
        Some("app") => Kind::App,
        _ => return usage_error(),
    };
    if positional.len() > 2 {
        return usage_error();
    }
    let name = positional
        .get(1)
        .map(String::as_str)
        .unwrap_or(default_name(kind));
    match generate(
        kind,
        name,
        &source.unwrap_or(Source::Registry),
        Path::new("."),
    ) {
        Ok(created) => {
            println!("Created '{}'.", created.dir.display());
            println!(
                "Edit {} and {} and set matching private TOKEN_APP values.",
                if kind == Kind::Lite {
                    "server.yml"
                } else {
                    "server/server.yml"
                },
                if kind == Kind::Lite {
                    "client.yml"
                } else {
                    "client/client.yml"
                }
            );
            println!(
                "From that directory, in separate terminals:\n  cargo run --bin server\n  cargo run --bin client\nNo token exports are required. See README.md."
            );
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("rennari: {error}");
            ExitCode::from(if error.starts_with("invalid project name") {
                2
            } else {
                1
            })
        }
    }
}
