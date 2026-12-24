use std::{
    fs,
    net::TcpListener,
    path::Path,
    process::{Command, Output},
};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_springkit"))
        .current_dir(dir)
        .env("PATH", "")
        .arg("docker")
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn preview_is_offline_and_contains_only_requested_services() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let help = run(dir, &["--help"]);
    assert!(help.status.success());
    assert_eq!(run(dir, &[]).stdout, help.stdout);
    assert!(String::from_utf8_lossy(&help.stdout).contains("postgres"));
    let out = run(dir, &["postgres:15432", "redis"]);
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("127.0.0.1:15432:5432"));
    assert!(text.contains("127.0.0.1:6379:6379"));
    assert!(!text.contains("mysql") && !text.contains("mongo"));
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}

#[test]
fn preview_all_services_keeps_local_password_overrides_out_of_output() {
    let d = tempfile::tempdir().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_springkit"))
        .current_dir(d.path())
        .env("SPRINGKIT_MONGO_PASSWORD", "private-value")
        .args(["docker", "postgres", "mysql", "redis", "mongo:27018"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let yaml = String::from_utf8(out.stdout).unwrap();
    assert_eq!(yaml.matches("healthcheck:").count(), 4);
    assert_eq!(yaml.matches("127.0.0.1:").count(), 4);
    assert!(yaml.contains("127.0.0.1:27018:27017"));
    assert!(yaml.contains("${SPRINGKIT_MONGO_PASSWORD:-localdev}"));
    assert!(!yaml.contains("private-value"));
}

#[test]
fn apply_creates_one_file_and_never_replaces_existing_files() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    fs::write(dir.join("compose.yml"), "original").unwrap();
    let target = dir.join("compose.springkit.yaml");
    let port = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let arg = format!("mysql:{port}");
    let out = run(dir, &[&arg, "--apply"]);
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("compose.yml"));
    let yaml = fs::read_to_string(&target).unwrap();
    assert!(yaml.contains("mysql:8.4"));
    assert!(yaml.contains("healthcheck:"));
    assert!(yaml.contains("mysql-data:"));
    assert!(!run(dir, &["redis", "--apply"]).status.success());
    assert_eq!(fs::read_to_string(&target).unwrap(), yaml);
    fs::remove_file(&target).unwrap();
    std::os::unix::fs::symlink("compose.yml", &target).unwrap();
    assert!(!run(dir, &[&arg, "--apply"]).status.success());
    assert_eq!(
        fs::read_to_string(dir.join("compose.yml")).unwrap(),
        "original"
    );
}

#[test]
fn invalid_or_busy_ports_and_empty_selections_cannot_write() {
    let d = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let busy = format!("redis:{}", listener.local_addr().unwrap().port());
    for args in [
        &["--apply"][..],
        &["other", "--apply"],
        &["redis:0", "--apply"],
        &["redis:65536", "--apply"],
        &["mysql:", "--apply"],
        &["redis", "redis:6380", "--apply"],
        &["redis", "mongo:6379", "--apply"],
        &[&busy, "--apply"],
    ] {
        assert!(!run(d.path(), args).status.success(), "{args:?}");
    }
    assert_eq!(fs::read_dir(d.path()).unwrap().count(), 0);
}
