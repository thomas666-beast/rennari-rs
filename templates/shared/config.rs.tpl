use std::path::Path;
use rennari::Serializer;
use serde::Deserialize;

pub type AppError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(rename = "TOKEN_APP")]
    pub token_app: String,
    #[serde(default = "default_serializer")]
    pub serializer: String,
    #[allow(dead_code)]
    pub url: Option<String>,
}

fn default_serializer() -> String { "msgpack".into() }

impl Config {
    pub fn load(path: &Path) -> Result<Self, AppError> {
        let text = std::fs::read_to_string(path)
            .map_err(|_| format!("Cannot read configuration '{}'", path.display()))?;
        // Do not print YAML parser errors: their context may include credentials.
        let config: Self = serde_yaml_ng::from_str(&text)
            .map_err(|_| format!("Invalid YAML configuration '{}'", path.display()))?;
        let token = config.token_app.as_bytes();
        if !(32..=256).contains(&token.len()) || !token.iter().all(|b|
            b.is_ascii_alphanumeric() || b"._~-".contains(b)) {
            return Err(format!("Set TOKEN_APP in '{}' to 32-256 letters/numbers/._~-", path.display()).into());
        }
        config.serializer()?;
        Ok(config)
    }

    pub fn serializer(&self) -> Result<Serializer, AppError> {
        Ok(Serializer::from_name(Some(&self.serializer))?)
    }

    #[allow(dead_code)]
    pub fn client_url(&self) -> Result<&str, AppError> {
        let url = self.url.as_deref().ok_or("client.yml: url is required")?;
        if !url.starts_with("ws://") && !url.starts_with("wss://") {
            return Err("client.yml: url must start with ws:// or wss://".into());
        }
        Ok(url)
    }
}
