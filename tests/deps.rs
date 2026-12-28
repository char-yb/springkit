use std::{fs, process::Command};

fn run(dir: &std::path::Path, args: &[&str], success: bool) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_springkit"))
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    assert_eq!(out.status.success(), success, "{out:?}");
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn preview_apply_and_reverse_one_declaration() {
    for (name, source, inserted) in [
        (
            "pom.xml",
            "<project>\n\t<dependencies>\n\t</dependencies>\n</project>",
            "<artifactId>demo</artifactId>",
        ),
        (
            "build.gradle",
            "dependencies {\n}\n",
            "implementation 'dev.example:demo'",
        ),
        (
            "build.gradle.kts",
            "dependencies {\r\n}\r\n",
            "implementation(\"dev.example:demo\")",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(name);
        fs::write(&file, source).unwrap();
        let add = ["deps", "add", "dev.example:demo", "--apply"];
        let remove = ["deps", "remove", "dev.example:demo", "--apply"];
        assert!(run(dir.path(), &add[..3], true).contains(inserted));
        assert_eq!(fs::read_to_string(&file).unwrap(), source);
        run(dir.path(), &add, true);
        let updated = fs::read_to_string(&file).unwrap();
        assert!(updated.contains(inserted));
        assert_eq!(updated.contains("\r\n"), source.contains("\r\n"));
        assert!(run(dir.path(), &["inspect"], true).contains("dev.example:demo"));
        run(dir.path(), &add, false);
        run(dir.path(), &remove[..3], true);
        assert_eq!(fs::read_to_string(&file).unwrap(), updated);
        run(dir.path(), &remove, true);
        assert_eq!(fs::read_to_string(&file).unwrap(), source);
        run(dir.path(), &remove, false);
    }
}

#[test]
fn refuse_ambiguous_or_unsafe_edits() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("build.gradle");
    let add = ["deps", "add", "a:b", "--apply"];
    run(dir.path(), &add, false);
    for source in [
        "dependencies {\n}\ndependencies {\n}\n",
        "dependencies {\n    implementation libs.web\n}\n",
        "dependencies {\n    testImplementation 'a:b'\n}\n",
    ] {
        fs::write(&file, source).unwrap();
        run(dir.path(), &add, false);
        assert_eq!(fs::read_to_string(&file).unwrap(), source);
    }
    fs::write(&file, "dependencies {\n}\n").unwrap();
    run(dir.path(), &["deps", "add", "a:b'", "--apply"], false);
    fs::write(dir.path().join("pom.xml"), "<project/>").unwrap();
    run(dir.path(), &add, false);
    fs::remove_file(&file).unwrap();
    std::os::unix::fs::symlink("pom.xml", &file).unwrap();
    run(dir.path(), &add, false);
}

#[test]
fn preserve_scoped_versioned_and_nested_entries() {
    let dir = tempfile::tempdir().unwrap();
    let remove = ["deps", "remove", "a:b", "--apply"];
    for (name, source) in [
        (
            "build.gradle",
            "dependencies {\n    implementation 'a:b:1'\n}\n",
        ),
        (
            "build.gradle",
            "dependencies {\n    testImplementation 'a:b'\n}\n",
        ),
        (
            "build.gradle",
            "subprojects {\ndependencies {\n    implementation 'a:b'\n}\n}\n",
        ),
        (
            "pom.xml",
            "<project>\n<dependencies>\n<dependency><groupId>a</groupId><artifactId>b</artifactId><scope>test</scope></dependency>\n</dependencies>\n</project>",
        ),
        (
            "pom.xml",
            "<project><dependencyManagement><dependencies>\n<dependency><groupId>a</groupId><artifactId>b</artifactId></dependency>\n</dependencies></dependencyManagement></project>",
        ),
    ] {
        let file = dir.path().join(name);
        fs::write(&file, source).unwrap();
        run(dir.path(), &remove, false);
        assert_eq!(fs::read_to_string(&file).unwrap(), source);
        fs::remove_file(file).unwrap();
    }
}

#[test]
fn catalog_commands_need_an_unambiguous_boot_version() {
    let dir = tempfile::tempdir().unwrap();
    let help = run(dir.path(), &["deps", "--help"], true);
    assert!(help.contains("deps search") && help.contains("deps check"));
    let file = dir.path().join("build.gradle.kts");
    let source = "plugins {\n    id(\"org.springframework.boot\") version bootVersion\n}\ndependencies {\n}\n";
    fs::write(&file, source).unwrap();
    for args in [
        &["deps", "search", "web"][..],
        &["deps", "check"],
        &["deps", "check", "web"],
        &["deps", "add", "web", "--apply"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_springkit"))
            .current_dir(dir.path())
            .args(args)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(1));
        assert!(String::from_utf8_lossy(&out.stderr).contains("Spring Boot version"));
    }
    assert_eq!(fs::read_to_string(file).unwrap(), source);
}

#[test]
fn updates_skip_unresolved_versions_and_never_modify_builds() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("pom.xml");
    let source = r#"<project>
  <dependencies>
    <dependency><groupId>org.example</groupId><artifactId>one</artifactId><version>${project.version}</version></dependency>
    <dependency><groupId>org.example</groupId><artifactId>two</artifactId></dependency>
  </dependencies>
</project>"#;
    fs::write(&file, source).unwrap();
    let out = run(dir.path(), &["deps", "updates"], true);
    assert!(out.contains("org.example:one") && out.contains("org.example:two"));
    assert!(out.contains("0 checked"));
    run(dir.path(), &["deps", "updates", "--apply"], false);
    assert_eq!(fs::read_to_string(file).unwrap(), source);
}
