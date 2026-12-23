use crate::project::{prepare, publish};
use std::io::Write;
use std::{
    fs,
    io::Cursor,
    os::unix::fs::{PermissionsExt, symlink},
};

fn archive(paths: &[&str]) -> Vec<u8> {
    let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for p in paths {
        if *p == "link" {
            z.add_symlink(
                "link",
                "../outside",
                zip::write::SimpleFileOptions::default(),
            )
            .unwrap();
        } else {
            z.start_file(*p, zip::write::SimpleFileOptions::default())
                .unwrap();
            z.write_all(b"example").unwrap();
        }
    }
    z.finish().unwrap().into_inner()
}

#[test]
fn safe_publication() {
    for (file, wrapper) in [("pom.xml", "mvnw"), ("build.gradle.kts", "gradlew")] {
        let root = tempfile::tempdir().unwrap();
        let dest = root.path().join("demo");
        let bytes = archive(&[file, wrapper, "src/main/example"]);
        let stage = prepare(&dest, &bytes, file, 100).unwrap();
        fs::create_dir(&dest).unwrap();
        assert!(publish(stage, &dest).is_err());
        assert!(dest.is_dir());
        fs::write(dest.join("keep"), "old").unwrap();
        assert!(prepare(&dest, &bytes, file, 100).is_err());
        assert_eq!(fs::read_to_string(dest.join("keep")).unwrap(), "old");
        let dest = root.path().join("other");
        publish(prepare(&dest, &bytes, file, 100).unwrap(), &dest).unwrap();
        assert!(dest.join(file).is_file());
        assert_ne!(
            dest.join(wrapper).metadata().unwrap().permissions().mode() & 0o100,
            0
        );
    }
}

#[test]
fn bad_archives_and_cancellation() {
    let root = tempfile::tempdir().unwrap();
    let dest = root.path().join("demo");
    for p in ["../bad", "/bad", "C:/bad", "link", "a/../b", "a\\b", "a//b"] {
        assert!(
            prepare(&dest, &archive(&["pom.xml", p]), "pom.xml", 100).is_err(),
            "{p}"
        );
    }
    let bytes = archive(&["pom.xml"]);
    assert!(prepare(&dest, &bytes, "pom.xml", 6).is_err());
    assert!(prepare(&dest, &bytes, "build.gradle", 100).is_err());
    assert!(prepare(&dest, b"corrupt", "pom.xml", 100).is_err());
    drop(prepare(&dest, &bytes, "pom.xml", 100).unwrap());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    symlink("missing", &dest).unwrap();
    assert!(prepare(&dest, &bytes, "pom.xml", 100).is_err());
    assert!(dest.is_symlink());
}

#[test]
fn reject_duplicate_paths_and_special_files() {
    let root = tempfile::tempdir().unwrap();
    let dest = root.path().join("demo");
    let mut bytes = archive(&["pom.xml", "pom.tmp"]);
    for index in (0..bytes.len() - 6).rev() {
        if &bytes[index..index + 7] == b"pom.tmp" {
            bytes[index..index + 7].copy_from_slice(b"pom.xml");
        }
    }
    assert!(prepare(&dest, &bytes, "pom.xml", 100).is_err());
    let mut bytes = archive(&["pom.xml"]);
    let pos = bytes.windows(4).position(|w| w == b"PK\x01\x02").unwrap();
    bytes[pos + 5] = 3;
    bytes[pos + 40..pos + 42].copy_from_slice(&0o010644u16.to_le_bytes());
    assert!(prepare(&dest, &bytes, "pom.xml", 100).is_err());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}
