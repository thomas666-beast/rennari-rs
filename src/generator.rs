//! YAML-based Lite and workspace project generator.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Lite,
    App,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Source {
    Registry,
    Path(PathBuf),
    Git(String),
}

#[derive(Debug)]
pub struct Created {
    pub dir: PathBuf,
}

const RESERVED: &[&str] = &[
    "rennari",
    "tokio",
    "serde_json",
    "std",
    "core",
    "alloc",
    "test",
    "proc_macro",
    "server",
    "client",
    "self",
    "crate",
    "super",
    "main",
];

pub fn default_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Lite => "rennari_lite",
        Kind::App => "rennari_app",
    }
}

pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !RESERVED.contains(&name)
}

fn toml_string(value: &str) -> String {
    // JSON string escaping is suitable for these TOML basic strings.
    // Escape DEL explicitly: TOML disallows it unescaped.
    serde_json::to_string(value)
        .expect("string serialization")
        .replace('\u{007f}', "\\u007f")
}

fn dependency(source: &Source) -> Result<String, String> {
    Ok(match source {
        Source::Registry => format!("rennari = {}", toml_string(crate::VERSION)),
        Source::Path(path) => {
            let absolute = fs::canonicalize(path)
                .map_err(|e| format!("cannot use path '{}': {e}", path.display()))?;
            let value = absolute.to_str().ok_or("dependency path must be UTF-8")?;
            format!("rennari = {{ path = {} }}", toml_string(value))
        }
        Source::Git(url) => {
            if url.is_empty() || url.chars().any(char::is_control) {
                return Err("invalid git URL".into());
            }
            format!("rennari = {{ git = {} }}", toml_string(url))
        }
    })
}

fn files(kind: Kind) -> Vec<(&'static str, &'static str)> {
    match kind {
        Kind::Lite => vec![
            (
                "Cargo.toml",
                include_str!("../templates/lite/Cargo.toml.tpl"),
            ),
            (".gitignore", include_str!("../templates/gitignore.tpl")),
            ("README.md", include_str!("../templates/lite/README.md.tpl")),
            ("server.yml", include_str!("../templates/server.yml.tpl")),
            ("client.yml", include_str!("../templates/client.yml.tpl")),
            (
                "src/config.rs",
                include_str!("../templates/shared/config.rs.tpl"),
            ),
            (
                "src/bin/server.rs",
                include_str!("../templates/lite/server.rs.tpl"),
            ),
            (
                "src/bin/client.rs",
                include_str!("../templates/lite/client.rs.tpl"),
            ),
        ],
        Kind::App => vec![
            (
                "Cargo.toml",
                include_str!("../templates/app/Cargo.toml.tpl"),
            ),
            (".gitignore", include_str!("../templates/gitignore.tpl")),
            ("README.md", include_str!("../templates/app/README.md.tpl")),
            (
                "server/server.yml",
                include_str!("../templates/server.yml.tpl"),
            ),
            (
                "client/client.yml",
                include_str!("../templates/client.yml.tpl"),
            ),
            (
                "server/Cargo.toml",
                include_str!("../templates/app/server/Cargo.toml.tpl"),
            ),
            (
                "server/src/main.rs",
                include_str!("../templates/app/server/main.rs.tpl"),
            ),
            (
                "server/src/config.rs",
                include_str!("../templates/shared/config.rs.tpl"),
            ),
            (
                "server/src/auth.rs",
                include_str!("../templates/shared/auth.rs.tpl"),
            ),
            (
                "server/src/events/mod.rs",
                include_str!("../templates/shared/server_events.rs.tpl"),
            ),
            (
                "client/Cargo.toml",
                include_str!("../templates/app/client/Cargo.toml.tpl"),
            ),
            (
                "client/src/main.rs",
                include_str!("../templates/app/client/main.rs.tpl"),
            ),
            (
                "client/src/config.rs",
                include_str!("../templates/shared/config.rs.tpl"),
            ),
            (
                "client/src/events.rs",
                include_str!("../templates/shared/client_events.rs.tpl"),
            ),
        ],
    }
}

pub fn generate(kind: Kind, name: &str, source: &Source, base: &Path) -> Result<Created, String> {
    if !valid_name(name) {
        return Err(format!(
            "invalid project name '{name}' (use lowercase letters, digits, '-' or '_', starting with a letter, e.g. chat_demo)"
        ));
    }
    let dep = dependency(source)?;
    let root = base.join(name);
    let rendered: Vec<(&str, String)> = files(kind)
        .into_iter()
        .map(|(path, text)| {
            let text = text
                .replace("__AUTH__", include_str!("../templates/shared/auth.rs.tpl"))
                .replace(
                    "__SERVER_EVENTS__",
                    include_str!("../templates/shared/server_events.rs.tpl"),
                )
                .replace(
                    "__CLIENT_EVENTS__",
                    include_str!("../templates/shared/client_events.rs.tpl"),
                )
                .replace("__NAME__", name)
                .replace("__DEP__", &dep);
            (path, text)
        })
        .collect();

    fs::create_dir(&root).map_err(|e| {
        format!(
            "cannot create '{}' (existing destinations are not overwritten): {e}",
            root.display()
        )
    })?;
    let mut written = Vec::new();
    let mut dirs = vec![root.clone()];
    let result = (|| -> Result<(), String> {
        for (relative, text) in &rendered {
            let path = root.join(relative);
            if let Some(parent) = path.parent() {
                let mut missing = Vec::new();
                let mut cursor = parent;
                while !cursor.exists() {
                    missing.push(cursor.to_path_buf());
                    cursor = cursor.parent().ok_or("bad path")?;
                }
                for dir in missing.into_iter().rev() {
                    fs::create_dir(&dir)
                        .map_err(|e| format!("cannot create '{}': {e}", dir.display()))?;
                    dirs.push(dir);
                }
            }
            let mut options = fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                if relative.ends_with(".yml") {
                    options.mode(0o600);
                }
            }
            let mut file = options
                .open(&path)
                .map_err(|e| format!("cannot create '{}': {e}", path.display()))?;
            written.push(path.clone());
            file.write_all(text.as_bytes())
                .map_err(|e| format!("cannot write '{}': {e}", path.display()))?;
            file.flush()
                .map_err(|e| format!("cannot flush '{}': {e}", path.display()))?;
        }
        Ok(())
    })();
    if let Err(error) = result {
        for path in written.iter().rev() {
            let _ = fs::remove_file(path);
        }
        for dir in dirs.iter().rev() {
            let _ = fs::remove_dir(dir);
        }
        return Err(error);
    }
    Ok(Created { dir: root })
}
