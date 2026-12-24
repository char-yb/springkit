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
