[package]
name = "__NAME__-client"
version = "0.1.0"
edition = "2024"
publish = false

[[bin]]
name = "client"
path = "src/main.rs"

[dependencies]
__DEP__
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
serde_yaml_ng = "0.10"
subtle = "2"
