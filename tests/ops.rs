use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn run(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_springkit"))
        .args(args)
        .current_dir(dir)
        .env("PATH", "")
        .output()
        .unwrap()
}

#[test]
fn help_is_offline_and_commands_are_discoverable() {
    let dir = tempfile::tempdir().unwrap();
    let guide = run(dir.path(), &["--help"]);
    for name in [
        "update", "run", "build", "generate", "deploy", "status", "monitor", "logs", "history",
        "rollback",
    ] {
        assert!(String::from_utf8_lossy(&guide.stdout).contains(name));
        let out = run(dir.path(), &[name, "--help"]);
        assert!(out.status.success(), "{name}");
        assert_eq!(out.stdout, run(dir.path(), &["help", name]).stdout);
    }
}

#[test]
fn plans_use_the_right_build_and_never_execute_in_preview() {
    for (file, runner, jar, image) in [
        (
            "pom.xml",
            "spring-boot:run",
            "package",
            "spring-boot:build-image",
        ),
        ("build.gradle", "bootRun", "bootJar", "bootBuildImage"),
        ("build.gradle.kts", "bootRun", "bootJar", "bootBuildImage"),
    ] {
        let d = tempfile::tempdir().unwrap();
        fs::write(d.path().join(file), "").unwrap();
        for (args, expected) in [
            (&["run", "--profile", "local", "--dry-run"][..], runner),
            (&["build", "--dry-run"], jar),
            (&["build", "--image", "demo:v1", "--dry-run"], image),
        ] {
            let out = run(d.path(), args);
            assert!(out.status.success(), "{out:?}");
            assert!(String::from_utf8_lossy(&out.stdout).contains(expected));
        }
    }
}

#[test]
fn scaffolds_require_apply_and_preserve_existing_work() {
    let d = tempfile::tempdir().unwrap();
    fs::write(d.path().join("pom.xml"), "").unwrap();
    for (kind, file, needle) in [
        ("dockerfile", "Dockerfile", "java"),
        (
            "actions",
            ".github/workflows/springkit.yml",
            "workflow_dispatch",
        ),
    ] {
        let path = d.path().join(file);
        let out = run(d.path(), &["generate", kind]);
        assert!(out.status.success(), "{out:?}");
        assert!(!path.exists());
        assert!(
            run(d.path(), &["generate", kind, "--apply"])
                .status
                .success()
        );
        assert!(fs::read_to_string(&path).unwrap().contains(needle));
        fs::write(&path, "original").unwrap();
        assert!(
            !run(d.path(), &["generate", kind, "--apply"])
                .status
                .success()
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), "original");
    }
}

#[test]
fn reject_ambiguous_builds_remote_deployments_and_symlinked_workflows() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    fs::write(dir.join("pom.xml"), "").unwrap();
    fs::write(dir.join("build.gradle"), "").unwrap();
    assert!(!run(dir, &["build", "--dry-run"]).status.success());
    fs::remove_file(dir.join("pom.xml")).unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::os::unix::fs::symlink(outside.path(), dir.join(".github")).unwrap();
    assert!(
        !run(dir, &["generate", "actions", "--apply"])
            .status
            .success()
    );
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), 0);
    for args in [
        &["deploy", "--image", "demo", "--compose", "compose.yaml"][..],
        &["deploy", "--image", "--privileged"],
        &["deploy", "--image", "demo", "--port", "0"],
        &["deploy", "--ssh", "host"],
        &["status", "--path", "http://example.org"],
        &["generate", "actions", "--java", "21\nrun: data"],
    ] {
        assert!(!run(dir, args).status.success(), "{args:?}");
    }
    let remote = Command::new(env!("CARGO_BIN_EXE_springkit"))
        .current_dir(dir)
        .env("PATH", "")
        .env_remove("DOCKER_CONTEXT")
        .env("DOCKER_HOST", "ssh://example.org")
        .args(["deploy", "--image", "demo", "--apply"])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&remote.stderr).contains("local Docker"));
    assert!(run(dir, &["deploy", "--image", "demo"]).status.success());
}

#[test]
fn actuator_reports_down_and_handles_missing_metrics_without_exposing_details() {
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        thread,
    };
    let socket = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = socket.local_addr().unwrap().port().to_string();
    let server = thread::spawn(move || {
        for stream in socket.incoming().take(6) {
            let mut stream = stream.unwrap();
            let mut request = String::new();
            let mut reader = BufReader::new(&stream);
            reader.read_line(&mut request).unwrap();
            for line in reader.lines() {
                if line.unwrap().is_empty() {
                    break;
                }
            }
            let (status, body) = match request.split_whitespace().nth(1).unwrap() {
                "/manage/health" => (
                    "503 Service Unavailable",
                    r#"{"status":"DOWN","components":{"db":{"status":"DOWN","details":{"url":"private"}}}}"#,
                ),
                "/manage/metrics/http.server.requests" => (
                    "200 OK",
                    r#"{"measurements":[{"statistic":"TOTAL_TIME","value":0.5},{"statistic":"COUNT","value":4}]}"#,
                ),
                _ => ("404 Not Found", "{}"),
            };
            write!(
                stream,
                "HTTP/1.1 {status}\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            )
            .unwrap();
        }
    });
    let out = run(
        Path::new("."),
        &["status", "--path", "/manage", "--port", &port],
    );
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.contains("DOWN") && text.contains("db") && text.contains("125.0 ms"));
    assert!(!text.contains("private"));
    server.join().unwrap();
}

#[test]
fn failed_start_restores_only_the_previous_local_container_and_logs_filter_by_level() {
    use std::{net::TcpListener, os::unix::fs::PermissionsExt};
    let d = tempfile::tempdir().unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let script = d.path().join("docker");
    fs::write(
        &script,
        r#"#!/bin/sh
echo "$@" >> calls
case "$1" in
  ps) echo "current|running|$PORT|false|previous|tag2"
      echo "previous|exited|$PORT|false||tag1";;
  create) echo candidate;;
  start) if [ "$2" = candidate ]; then exit 1; fi;;
  inspect) if [ "$4" = current ]; then echo true; else echo false; fi;;
  logs) echo "INFO no error here"; echo "ERROR test" >&2;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(script, fs::Permissions::from_mode(0o755)).unwrap();
    let cli = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_springkit"))
            .current_dir(d.path())
            .env("PATH", d.path())
            .env_remove("DOCKER_CONTEXT")
            .env("DOCKER_HOST", "unix:///docker.sock")
            .env("PORT", listener.local_addr().unwrap().port().to_string())
            .args(args)
            .output()
            .unwrap()
    };
    assert!(cli(&["rollback"]).status.success());
    assert!(
        !cli(&["rollback", "--to", "unrelated", "--apply"])
            .status
            .success()
    );
    let calls = d.path().join("calls");
    assert!(!fs::read_to_string(&calls).unwrap().contains("stop "));
    let failure = cli(&["deploy", "--image", "demo:2", "--apply"]);
    assert!(!failure.status.success());
    assert!(
        String::from_utf8_lossy(&failure.stderr).contains("Restored current"),
        "{failure:?}"
    );
    let actions = fs::read_to_string(&calls).unwrap();
    assert!(actions.contains("stop current\nstart candidate"));
    assert!(actions.contains("start current"));
    let out = cli(&["logs", "--level", "error", "--follow"]);
    assert!(out.status.success());
    assert_eq!(out.stdout, b"ERROR test\n");
}
