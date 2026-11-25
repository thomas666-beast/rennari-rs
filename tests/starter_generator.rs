use rennari::generator::{Kind, Source, generate};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!(
            "rennari-generator-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn text(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}

#[test]
fn both_starters_use_private_yaml_not_workflow_settings() {
    let temp = Temp::new();
    for (kind, name, server_yaml, client_yaml) in [
        (Kind::Lite, "lite_demo", "server.yml", "client.yml"),
        (
            Kind::App,
            "app_demo",
            "server/server.yml",
            "client/client.yml",
        ),
    ] {
        let project = generate(kind, name, &Source::Registry, &temp.0)
            .unwrap()
            .dir;
        assert!(text(project.join(server_yaml)).contains("TOKEN_APP: CHANGE_ME"));
        let config = text(project.join(client_yaml));
        for forbidden in ["room:", "message:", "duration:"] {
            assert!(!config.contains(forbidden));
        }
        assert!(config.contains("TOKEN_APP: CHANGE_ME"));
        assert!(generate(kind, name, &Source::Registry, &temp.0).is_err());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(project.join(client_yaml))
                    .unwrap()
                    .permissions()
                    .mode()
                    & 0o077,
                0
            );
        }
    }
}

#[test]
fn generated_rust_has_no_unexpanded_markers() {
    let temp = Temp::new();
    for (kind, name) in [(Kind::Lite, "lite_demo"), (Kind::App, "app_demo")] {
        let project = generate(kind, name, &Source::Registry, &temp.0)
            .unwrap()
            .dir;
        fn check(dir: &Path) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    check(&path);
                } else if matches!(
                    path.extension().and_then(|v| v.to_str()),
                    Some("rs" | "toml")
                ) {
                    let data = text(&path);
                    for marker in [
                        "__AUTH__",
                        "__SERVER_EVENTS__",
                        "__CLIENT_EVENTS__",
                        "__NAME__",
                        "__DEP__",
                    ] {
                        assert!(
                            !data.contains(marker),
                            "unexpanded marker in {}",
                            path.display()
                        );
                    }
                }
            }
        }
        check(&project);
    }
}

// Explicitly opt in: this compiles both generated applications and can fetch
// dependencies. Run cargo test --test starter_generator -- --include-ignored.
#[test]
#[ignore = "builds generated crates and may require registry/network access"]
fn generated_projects_check_and_help_without_credentials() {
    let temp = Temp::new();
    for (kind, name) in [(Kind::Lite, "lite_demo"), (Kind::App, "app_demo")] {
        let project = generate(
            kind,
            name,
            &Source::Path(PathBuf::from(env!("CARGO_MANIFEST_DIR"))),
            &temp.0,
        )
        .unwrap()
        .dir;
        let check = std::process::Command::new("cargo")
            .args(["check", "--all-targets"])
            .current_dir(&project)
            .output()
            .unwrap();
        assert!(
            check.status.success(),
            "{}",
            String::from_utf8_lossy(&check.stderr)
        );
        let help = std::process::Command::new("cargo")
            .args(["run", "--quiet", "--bin", "client", "--", "--help"])
            .current_dir(&project)
            .output()
            .unwrap();
        assert!(
            help.status.success(),
            "{}",
            String::from_utf8_lossy(&help.stderr)
        );
        assert!(String::from_utf8_lossy(&help.stdout).contains("TOKEN_APP"));
        let missing = std::process::Command::new("cargo")
            .args(["run", "--quiet", "--bin", "client"])
            .current_dir(&project)
            .output()
            .unwrap();
        assert_eq!(missing.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&missing.stderr).contains("TOKEN_APP"));
    }
}
