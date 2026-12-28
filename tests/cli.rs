use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_springkit"))
        .args(args)
        .output()
        .unwrap()
}

#[test]
fn guide_works_outside_a_terminal() {
    let guide = run(&[]);
    assert!(guide.status.success());
    let text = std::str::from_utf8(&guide.stdout).unwrap();
    assert!(text.contains("springkit [command]"));
    assert!(text.contains("springkit init"));
    assert!(text.contains("springkit update"));
    for args in [&["help"], &["--help"], &["-h"]] {
        assert_eq!(run(args).stdout, guide.stdout);
    }
    assert!(guide.stderr.is_empty());
}

#[test]
fn subcommand_help_and_version_are_offline() {
    let help = run(&["init", "--help"]);
    assert!(help.status.success());
    assert_eq!(help.stdout, run(&["help", "init"]).stdout);
    assert!(String::from_utf8_lossy(&help.stdout).contains("folder"));
    let version = run(&["--version"]);
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8_lossy(&version.stdout).trim(),
        concat!("springkit ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn reject_invalid_commands_and_noninteractive_init() {
    for args in [
        &["unknown"][..],
        &["help", "unknown"],
        &["init", "extra"],
        &["--help", "init"],
    ] {
        let out = run(args);
        assert_eq!(out.status.code(), Some(2));
        assert!(String::from_utf8_lossy(&out.stderr).contains("springkit --help"));
    }
    let init = run(&["init"]);
    assert_eq!(init.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&init.stderr).contains("interactive terminal"));
}

#[test]
fn typos_suggest_a_correction_without_running_it() {
    for (args, expected) in [
        (&["--vrsion"][..], "--version"),
        (&["inti"], "init"),
        (&["help", "monitr"], "monitor"),
        (&["doctro"], "doctor"),
        (&["deps", "serach", "web"], "search"),
        (&["deps", "add", "web", "--aply"], "--apply"),
        (&["init", "--presett", "demo"], "--preset"),
        (&["docker", "postgers:15432"], "postgres:15432"),
        (&["docker", "--preset", "demo", "--aply"], "--apply"),
        (&["docker", "redis", "--aply"], "--apply"),
        (&["preset", "lsit"], "list"),
        (&["run", "--profle", "dev"], "--profile"),
        (&["generate", "dockerfil"], "dockerfile"),
    ] {
        let out = run(args);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && out.stdout.is_empty(), "{args:?}");
        assert!(
            error.contains(&format!("'{expected}'")),
            "{args:?}: {error}"
        );
    }
}

#[test]
fn unrelated_input_and_valid_tokens_get_no_correction() {
    for args in [
        &["unknown"][..],
        &["init", "extra"],
        &["deps", "search"],
        &["init", "--preset"],
    ] {
        assert!(!String::from_utf8_lossy(&run(args).stderr).contains("Did you mean"));
    }
}

#[test]
fn headless_init_explains_flags_and_rejects_unsafe_inputs_offline() {
    let help = run(&["init", "--help"]);
    let help = String::from_utf8_lossy(&help.stdout);
    for flag in ["--no-interactive", "--dry-run", "--accept-warnings"] {
        assert!(help.contains(flag));
    }
    for args in [
        &["init", "--accept-warnings"][..],
        &["init", "--no-interactive", "--name", "../escape"],
        &["init", "--dry-run", "--dependencies", "web,web"],
    ] {
        let out = run(args);
        assert!(!out.status.success());
        assert!(!String::from_utf8_lossy(&out.stderr).contains("interactive terminal"));
    }
}

#[test]
fn copy_rejects_ambiguous_sources_before_network_access() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["pom.xml", "build.gradle"] {
        std::fs::write(dir.path().join(name), "").unwrap();
    }
    let result = run(&["init", "--from", dir.path().to_str().unwrap(), "--dry-run"]);
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Expected exactly one"));
}
