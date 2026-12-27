#![cfg(unix)]
use std::{fs, os::unix::fs::PermissionsExt, path::Path, process::Command};

fn installed(root: &Path, home: &Path) -> Command {
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let exe = bin.join("springkit");
    fs::copy(env!("CARGO_BIN_EXE_springkit"), &exe).unwrap();
    let mut cmd = Command::new(exe);
    cmd.env("HOME", home).env("PATH", home).arg("update");
    cmd
}

#[test]
fn preview_local_install_and_refuse_unknown_paths() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let out = installed(&home.join(".local"), home)
        .arg("--dry-run")
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stdout).contains("curl"));
    let out = installed(&home.join("other"), home).output().unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("installation"));
}

#[test]
fn cargo_record_takes_priority_and_preserves_root() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let root = home.join(".local");
    let mut cmd = installed(&root, home);
    let cargo = home.join("cargo");
    fs::write(&cargo, "#!/bin/sh\nprintf '%s\\n' \"$@\" > \"$HOME/log\"\n").unwrap();
    fs::set_permissions(&cargo, fs::Permissions::from_mode(0o755)).unwrap();
    let record = root.join(".crates2.json");
    let metadata = |source: &str| {
        serde_json::json!({"installs":{format!("springkit {} ({source})",env!("CARGO_PKG_VERSION")):{"bins":["springkit"]}}}).to_string()
    };
    fs::write(&record, metadata("path+file:///tmp/dev")).unwrap();
    assert!(!cmd.output().unwrap().status.success());
    assert!(!home.join("log").exists());
    fs::write(
        &record,
        metadata("registry+https://github.com/rust-lang/crates.io-index"),
    )
    .unwrap();
    let out = cmd.output().unwrap();
    assert!(out.status.success(), "{out:?}");
    let args = fs::read_to_string(home.join("log")).unwrap();
    assert!(args.contains("--registry\ncrates-io\n"));
    fs::write(
        &record,
        metadata("git+https://github.com/char-yb/springkit.git#abcdef"),
    )
    .unwrap();
    assert!(cmd.output().unwrap().status.success());
    assert!(
        fs::read_to_string(home.join("log"))
            .unwrap()
            .contains("--git\nhttps://github.com/char-yb/springkit.git\n")
    );
    assert!(
        args.contains("install\n") && args.contains("springkit\n") && args.contains("--locked\n")
    );
    assert!(args.contains(&format!(
        "--root\n{}\n",
        root.canonicalize().unwrap().display()
    )));
}

#[test]
fn brew_checks_ownership_and_stops_on_update_failure() {
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path();
    let root = home.join("Cellar/springkit/0.4.1");
    let mut cmd = installed(&root, home);
    let brew = home.join("brew");
    fs::write(
        &brew,
        r#"#!/bin/sh
echo "$*" >> "$HOME/log"
case "$1" in
    --prefix) echo "$PREFIX" ;;
    update) exit "$RESULT" ;;
esac
"#,
    )
    .unwrap();
    fs::set_permissions(&brew, fs::Permissions::from_mode(0o755)).unwrap();
    let log = home.join("log");
    let check = "--prefix char-yb/springkit/springkit\n";
    assert!(
        !cmd.env("PREFIX", home)
            .env("RESULT", "0")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(fs::read_to_string(&log).unwrap(), check);
    fs::remove_file(&log).unwrap();
    assert!(
        !cmd.env("PREFIX", &root)
            .env("RESULT", "1")
            .output()
            .unwrap()
            .status
            .success()
    );
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!("{check}update\n")
    );
    fs::remove_file(&log).unwrap();
    assert!(cmd.env("RESULT", "0").output().unwrap().status.success());
    assert_eq!(
        fs::read_to_string(&log).unwrap(),
        format!("{check}update\nupgrade char-yb/springkit/springkit\n")
    );
}
