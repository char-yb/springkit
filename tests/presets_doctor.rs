use std::{
    fs,
    io::{Read, Write},
    net::TcpListener,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::{Command, Output},
    thread,
};

fn cli(dir: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_springkit"));
    c.current_dir(dir)
        .env("XDG_CONFIG_HOME", dir.join("config"))
        .env("PATH", "")
        .env_remove("DOCKER_CONTEXT")
        .env_remove("DOCKER_HOST");
    c
}
fn ok(out: Output) -> String {
    assert!(out.status.success(), "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}
fn run(dir: &Path, args: &[&str]) -> String {
    ok(cli(dir).args(args).output().unwrap())
}

#[test]
fn discoverable_offline_commands() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    for name in ["preset", "doctor"] {
        assert!(run(dir, &["help"]).contains(name));
        assert_eq!(run(dir, &["help", name]), run(dir, &[name, "--help"]));
    }
    assert!(run(dir, &["init", "--help"]).contains("--preset"));
    assert!(run(dir, &["preset", "list"]).contains("No presets"));
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
}

#[test]
fn preview_edit_and_share_settings_without_overwriting() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let args = [
        "preset",
        "save",
        "backend",
        "--language",
        "kotlin",
        "--java",
        "21",
        "--build",
        "gradle-kotlin",
        "--dependencies",
        "web,data-jpa",
        "--docker",
        "postgres:15432,redis",
    ];
    let original = run(dir, &args);
    assert_eq!(fs::read_dir(dir).unwrap().count(), 0);
    ok(cli(dir).args(args).arg("--apply").output().unwrap());
    assert_eq!(run(dir, &["preset", "show", "backend"]), original);
    assert!(
        !cli(dir)
            .args(args)
            .arg("--apply")
            .output()
            .unwrap()
            .status
            .success()
    );
    let yaml = run(dir, &["docker", "--preset", "backend"]);
    assert!(yaml.contains("15432:5432") && yaml.contains("6379:6379"));
    assert!(!dir.join("compose.springkit.yaml").exists());
    let report = run(dir, &["doctor", "--preset", "backend", "--port", "15432"]);
    assert!(report.contains("requested by both the app and Docker"));
    let edit = ["preset", "edit", "backend", "--java", "25"];
    let new = run(dir, &edit);
    assert_eq!(run(dir, &["preset", "show", "backend"]), original);
    assert!(new.contains("25") && new.contains("data-jpa") && new.contains("postgres"));
    ok(cli(dir).args(edit).arg("--apply").output().unwrap());
    let export = ["preset", "export", "backend", "shared.json"];
    assert_eq!(run(dir, &export), new);
    assert!(!dir.join("shared.json").exists());
    ok(cli(dir).args(export).arg("--apply").output().unwrap());
    assert!(
        !cli(dir)
            .args(export)
            .arg("--apply")
            .output()
            .unwrap()
            .status
            .success()
    );
    let import = ["preset", "import", "team", "shared.json"];
    assert_eq!(run(dir, &import), new);
    assert_eq!(run(dir, &["preset", "list"]), "backend\n");
    ok(cli(dir).args(import).arg("--apply").output().unwrap());
    assert_eq!(run(dir, &["preset", "show", "team"]), new);
    assert_eq!(run(dir, &["preset", "list"]), "backend\nteam\n");
}

#[test]
fn reject_invalid_names_settings_and_untrusted_files() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    for args in [
        ["../escape", "--language", "java"],
        ["a", "--java", "22"],
        ["a", "--package", "a..bad"],
        ["a", "--build", "shell"],
        ["a", "--docker", "redis:3306,mysql"],
        ["a", "--dependencies", "web,web"],
    ] {
        assert!(
            !cli(dir)
                .args(["preset", "save"])
                .args(args)
                .arg("--apply")
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    for json in [
        r#"{"language":"java","password":"hidden"}"#,
        r#"{"group":"bad\u001b"}"#,
        r#"{"docker":["redis:0"]}"#,
        "{}",
        "invalid",
    ] {
        fs::write(dir.join("bad.json"), json).unwrap();
        assert!(
            !cli(dir)
                .args(["preset", "import", "bad", "bad.json", "--apply"])
                .output()
                .unwrap()
                .status
                .success()
        );
    }
    assert!(!dir.join("config").exists());
    assert!(
        !cli(dir)
            .args(["init", "--preset", "missing"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn doctor_reports_conflicts_without_starting_wrappers_or_contacting_remote_docker() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    for tool in ["gradlew", "mvnw", "docker"] {
        let file = dir.join(tool);
        fs::write(
            &file,
            format!("#!/bin/sh\necho invoked > '{}/called'\n", dir.display()),
        )
        .unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    run(
        dir,
        &[
            "preset",
            "save",
            "db",
            "--docker",
            &format!("redis:{port}"),
            "--apply",
        ],
    );
    let text = ok(cli(dir)
        .env("PATH", dir)
        .env("DOCKER_HOST", "tcp://example.invalid:2375")
        .args(["doctor", "--preset", "db"])
        .output()
        .unwrap());
    assert!(
        text.contains("local Docker socket required")
            && text.contains("already in use")
            && text.contains("not found")
            && text.contains(&port)
    );
    assert!(!dir.join("called").exists());
    assert!(
        !cli(dir)
            .args(["doctor", "--strict"])
            .output()
            .unwrap()
            .status
            .success()
    );
    assert!(
        !cli(dir)
            .args(["doctor", "--port", "0"])
            .output()
            .unwrap()
            .status
            .success()
    );
}

#[test]
fn doctor_checks_real_redis_response_and_unix_socket_context() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    for tool in ["java", "javac", "gradle", "git", "mvn", "docker"] {
        let file = dir.join(tool);
        let body = if tool == "docker" {
            r#"case "$1" in
context) echo unix:///var/run/docker.sock ;;
version) test "$DOCKER_HOST" = unix:///var/run/docker.sock || exit 1; echo 27.0 ;;
esac"#
        } else {
            "echo version 21 >&2"
        };
        fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let free = TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
        .to_string();
    let server = thread::spawn(move || {
        let (mut s, _) = listener.accept().unwrap();
        let mut ping = [0; 6];
        s.read_exact(&mut ping).unwrap();
        assert_eq!(&ping, b"PING\r\n");
        s.write_all(b"+PONG\r\n").unwrap();
    });
    let text = ok(cli(dir)
        .env("PATH", dir)
        .args(["doctor", "--redis", &port, "--port", &free, "--strict"])
        .output()
        .unwrap());
    assert!(text.contains("PONG") && text.contains("27.0") && text.contains("0 warnings"));
    server.join().unwrap();
}

#[test]
fn editing_a_symlink_cannot_replace_its_target() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let base = dir.join("config/springkit/presets");
    fs::create_dir_all(&base).unwrap();
    let target = dir.join("original.json");
    let content = r#"{"language":"java"}"#;
    fs::write(&target, content).unwrap();
    std::os::unix::fs::symlink(&target, base.join("link.json")).unwrap();
    let out = cli(dir)
        .args(["preset", "edit", "link", "--language", "kotlin", "--apply"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert_eq!(fs::read_to_string(target).unwrap(), content);
    assert!(base.join("link.json").is_symlink());
}

#[test]
fn a_listening_port_is_not_necessarily_redis() {
    let d = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let server = thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut ping = [0; 6];
        stream.read_exact(&mut ping).unwrap();
        stream
            .write_all(b"-NOAUTH authentication required\r\n")
            .unwrap();
    });
    let text = run(d.path(), &["doctor", "--redis", &port]);
    assert!(text.contains("expected PONG"));
    assert!(!text.contains("NOAUTH"));
    server.join().unwrap();
}

#[test]
fn team_templates_are_explicit_and_leave_user_settings_alone() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let folder = dir.join(".springkit/templates");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("api.json"),
        r#"{"language":"kotlin","docker":["redis"]}"#,
    )
    .unwrap();
    assert_eq!(run(dir, &["template", "list"]).trim(), "api");
    assert!(run(dir, &["template", "show", "api"]).contains("kotlin"));
    assert!(run(dir, &["docker", "--template", "api"]).contains("redis"));
    assert!(!dir.join("config").exists());
    fs::write(folder.join("bad.json"), r#"{"script":"ignored"}"#).unwrap();
    for args in [
        &["init", "--template", "bad"][..],
        &["template", "show", "../api"],
        &["init", "--template", "api", "--preset", "mine"],
    ] {
        assert!(!cli(dir).args(args).output().unwrap().status.success());
    }
}
