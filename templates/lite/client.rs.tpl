#[path = "../config.rs"]
mod config;

mod events {
__CLIENT_EVENTS__
}

use std::path::Path;
use std::process::ExitCode;
use config::{AppError, Config};
use rennari::{Client, ClientOptions};

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() == 1 && matches!(args[0].as_str(), "--help" | "-h") {
        println!("Usage: client [--help]\nConfigure url, TOKEN_APP and serializer in client.yml.\nUser authentication is separate. No token exports are required.");
        return ExitCode::SUCCESS;
    }
    if !args.is_empty() {
        eprintln!("Usage: client [--help]");
        return ExitCode::from(2);
    }
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("client.yml");
    let config = match Config::load(&path) {
        Ok(config) => config,
        Err(error) => { eprintln!("{error}"); return ExitCode::from(2); }
    };
    let url = match config.client_url() {
        Ok(url) => url.to_owned(),
        Err(error) => { eprintln!("{error}"); return ExitCode::from(2); }
    };
    match run(config, url).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => { eprintln!("{error}"); ExitCode::from(1) }
    }
}

async fn run(config: Config, url: String) -> Result<(), AppError> {
    let options = ClientOptions {
        serializer: config.serializer()?,
        extra_headers: vec![("X-Rennari-App-Token".into(), config.token_app)],
        // Add a separately obtained user credential if your application needs it:
        // extra_headers: vec![("Authorization".into(), format!("Bearer {user_token}")), ...],
        ..ClientOptions::default()
    };
    let mut client = Client::new(url, options);
    events::register(&client).await;
    client.connect().await?;
    let result = async {
        events::connected(&client).await?;
        // No demonstration timer. Interrupt with Ctrl+C to exit.
        tokio::signal::ctrl_c().await?;
        Ok::<(), AppError>(())
    }.await;
    client.disconnect().await;
    result
}
