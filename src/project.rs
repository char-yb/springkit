//! Build an unpublished project in a private sibling directory.
use anyhow::{Context, Result, bail, ensure};
use rustix::fs::{CWD, RenameFlags, renameat_with};
use std::{
    collections::HashSet,
    fs::{self, File, Permissions},
    io::{self, Cursor, Read},
    os::unix::fs::PermissionsExt,
    path::Path,
};
use tempfile::TempDir;

pub const MAX_EXPANDED: u64 = 128 << 20;
const MAX_ENTRIES: usize = 4096;

pub fn check_destination(dest: &Path) -> Result<()> {
    let parent = dest.parent().context("Missing output directory")?;
    ensure!(parent.is_dir(), "Choose an existing parent folder");
    match dest.symlink_metadata() {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
        Ok(_) => bail!("Destination already exists: {}", dest.display()),
    }
}

// ZipArchive indexes files by name and can collapse duplicates. Check the
// ordinary ZIP directory count before allocating its index. ZIP64 is unnecessary
// for the bounded starter archives supported here.
fn entry_count(bytes: &[u8]) -> Result<usize> {
    let footer = bytes
        .windows(22)
        .rev()
        .take(65536)
        .find(|w| w.starts_with(b"PK\x05\x06"))
        .context("Missing ZIP directory")?;
    let count = usize::from(u16::from_le_bytes([footer[10], footer[11]]));
    ensure!(
        count <= MAX_ENTRIES && footer[8..10] == footer[10..12],
        "Unsupported ZIP entry count"
    );
    Ok(count)
}

pub fn prepare(dest: &Path, bytes: &[u8], build: &str, mut remaining: u64) -> Result<TempDir> {
    check_destination(dest)?;
    let count = entry_count(bytes)?;
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).context("Invalid project ZIP")?;
    ensure!(zip.len() == count, "Duplicate ZIP entries");
    let stage = tempfile::Builder::new()
        .prefix(".springkit-")
        .permissions(Permissions::from_mode(0o700))
        .tempdir_in(dest.parent().context("Missing output directory")?)?;
    let mut seen = HashSet::new();
    for i in 0..count {
        let mut file = zip.by_index(i)?;
        let raw_name = file.name()?;
        let name = raw_name.strip_suffix('/').unwrap_or(&raw_name);
        ensure!(
            !name.contains(['\\', ':', '\0'])
                && !name.split('/').any(|s| matches!(s, "" | "." | "..")),
            "Unsafe ZIP path"
        );
        let mode = file.unix_mode().unwrap_or_default() & 0o170000;
        ensure!(
            mode == 0 || mode == if file.is_dir() { 0o040000 } else { 0o100000 },
            "Unsupported ZIP file type"
        );
        let path = stage.path().join(name);
        ensure!(seen.insert(path.clone()), "Duplicate output path");
        if file.is_dir() {
            fs::create_dir_all(path)?;
            continue;
        }
        ensure!(
            file.size() <= remaining,
            "Expanded project exceeds size limit"
        );
        let executable = matches!(name, "gradlew" | "mvnw");
        fs::create_dir_all(path.parent().context("Missing entry parent")?)?;
        let mut output = File::create_new(path)?;
        let size = io::copy(&mut (&mut file).take(remaining + 1), &mut output)?;
        ensure!(size == file.size(), "Unexpected ZIP entry size");
        remaining -= size;
        if executable {
            output.set_permissions(Permissions::from_mode(0o755))?;
        }
    }
    ensure!(stage.path().join(build).is_file(), "Missing root {build}");
    Ok(stage)
}

pub fn publish(stage: TempDir, dest: &Path) -> Result<()> {
    renameat_with(CWD, stage.path(), CWD, dest, RenameFlags::NOREPLACE)
        .context("Cannot publish project without replacing existing files")?;
    let _ = stage.keep();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::entry_count;

    #[test]
    fn directory_count_includes_4096_entries() {
        for count in [4096u16, 4097] {
            let mut footer = [0; 22];
            footer[..4].copy_from_slice(b"PK\x05\x06");
            footer[8..10].copy_from_slice(&count.to_le_bytes());
            footer[10..12].copy_from_slice(&count.to_le_bytes());
            assert_eq!(entry_count(&footer).is_ok(), count == 4096);
        }
    }
}
