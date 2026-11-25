#[path = "../config.rs"]
mod config;

mod auth {
__AUTH__
}

mod events {
__SERVER_EVENTS__
}

use std::path::Path;
use std::process::ExitCode;
use config::Config;
use rennari::Server;

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 && matches!(args[0].as_str(), "--help" | "-h") {
        println!("Usage: server [--listen ADDRESS]\nConfigure TOKEN_APP and serializer in server.yml.\nDefault listen address: 127.0.0.1:3000");
        return ExitCode::SUCCESS;
    }
    let address = match args.as_slice() {
        [] => "127.0.0.1:3000",
        [flag, address] if flag == "--listen" => address.as_str(),
        _ => { eprintln!("Usage: server [--listen ADDRESS]"); return ExitCode::from(2); }
    };
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("server.yml");
    let config = match Config::load(&path) {
        Ok(config) => config,
        Err(error) => { eprintln!("{error}"); return ExitCode::from(2); }
    };
    let serializer = match config.serializer() {
        Ok(serializer) => serializer,
        Err(error) => { eprintln!("{error}"); return ExitCode::from(2); }
    };
    let server = events::register(Server::new(auth::options(config.token_app, serializer)));
    match server.serve(address).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => { eprintln!("Server failed: {error}"); ExitCode::from(1) }
    }
}
