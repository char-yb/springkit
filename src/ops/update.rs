//! Update only the running installation, never the first springkit on PATH.
use anyhow::{Context, Result, bail, ensure};
use std::{env, fs, path::Path, process::Command};

const FORMULA: &str = "char-yb/springkit/springkit";
const GIT: &str = "https://github.com/char-yb/springkit.git";

enum Method {
    Brew,
    CargoRegistry,
    CargoGit,
    Local,
}

fn detect(exe: &Path, root: &Path) -> Result<Method> {
    if root
        .parent()
        .is_some_and(|p| p.ends_with("Cellar/springkit"))
    {
        return Ok(Method::Brew);
    }

    // A custom cargo install --root can even target ~/.local.
    let record = root.join(".crates2.json");
    if record.try_exists()? {
        let data: serde_json::Value = serde_json::from_slice(&fs::read(record)?)?;
        let installs = data["installs"]
            .as_object()
            .context("Invalid Cargo installation record")?;
        for (id, info) in installs {
            if !info["bins"].as_array().is_some_and(|bins| {
                bins.iter()
                    .any(|b| b == "springkit" || b == "springkit.exe")
            }) {
                continue;
            }
            let source = id
                .strip_prefix(concat!("springkit ", env!("CARGO_PKG_VERSION"), " ("))
                .and_then(|s| s.strip_suffix(')'))
                .context("Cargo record does not match this SpringKit version")?;
            return match source {
                "registry+https://github.com/rust-lang/crates.io-index"
                | "sparse+https://index.crates.io/" => Ok(Method::CargoRegistry),
                s if s
                    .split_once('#')
                    .is_some_and(|(url, _)| url == format!("git+{GIT}")) =>
                {
                    Ok(Method::CargoGit)
                }
                _ => bail!(
                    "Custom Cargo installation. Repeat your original cargo install command from its trusted source."
                ),
            };
        }
    }
    if let Some(home) = env::home_dir() {
        let local = home.join(".local/bin/springkit");
        if !local.is_symlink() && local.canonicalize().as_deref().ok() == Some(exe) {
            return Ok(Method::Local);
        }
    }
    bail!(
        "Unknown installation at {}. Update using the original installer. See https://github.com/char-yb/springkit/blob/main/docs/installation.md",
        exe.display()
    )
}

pub(super) fn run(dry_run: bool) -> Result<()> {
    let exe = env::current_exe()?.canonicalize()?;
    ensure!(
        exe.ends_with("bin/springkit") || exe.ends_with("bin/springkit.exe"),
        "Unknown installation at {}. Use the original installer.",
        exe.display()
    );
    let root = exe
        .parent()
        .and_then(Path::parent)
        .context("Missing installation root")?;
    let method = detect(&exe, root)?;
    let name = match method {
        Method::Brew => "Homebrew",
        Method::CargoRegistry => "Cargo (crates.io)",
        Method::CargoGit => "Cargo (GitHub)",
        Method::Local => "curl",
    };
    println!(
        "SpringKit {} · {name} · {}",
        env!("CARGO_PKG_VERSION"),
        exe.display()
    );
    if dry_run {
        return Ok(());
    }
    match method {
        Method::Brew => {
            let prefix = Command::new("brew")
                .args(["--prefix", FORMULA])
                .env("HOMEBREW_NO_AUTO_UPDATE", "1")
                .output()
                .context("Cannot run brew")?;
            ensure!(
                prefix.status.success()
                    && Path::new(std::str::from_utf8(&prefix.stdout)?.trim()).canonicalize()?
                        == root,
                "Homebrew on PATH does not manage this installation"
            );
            checked(Command::new("brew").arg("update"))?;
            checked(Command::new("brew").args(["upgrade", FORMULA]))
        }
        Method::CargoRegistry | Method::CargoGit => {
            let mut cargo = Command::new("cargo");
            cargo
                .current_dir(root)
                .args(["install", "--locked", "--root"])
                .arg(root);
            if matches!(method, Method::CargoGit) {
                cargo.args(["--git", GIT]);
            } else {
                cargo.args(["--registry", "crates-io"]);
            }
            checked(cargo.arg("springkit"))
        }
        Method::Local => local(&exe),
    }
}

fn checked(command: &mut Command) -> Result<()> {
    let tool = command.get_program().to_string_lossy().into_owned();
    let status = command
        .status()
        .with_context(|| format!("Cannot run {tool}"))?;
    ensure!(status.success(), "{tool} failed ({status})");
    Ok(())
}

#[cfg(unix)]
fn local(exe: &Path) -> Result<()> {
    use std::time::Duration;
    let platform = match (env::consts::OS, env::consts::ARCH) {
        ("macos", "aarch64") => "macos-arm64",
        ("macos", "x86_64") => "macos-x86_64",
        ("linux", "aarch64") => "linux-arm64",
        ("linux", "x86_64") => "linux-x86_64",
        _ => bail!("Unsupported platform for the curl installer"),
    };
    let client = reqwest::blocking::Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(120))
        .build()?;
    let manifest: serde_json::Value = serde_json::from_reader(
        client
            .get("https://char-yb.github.io/springkit/update.json")
            .send()?
            .error_for_status()?,
    )?;
    let version = semver::Version::parse(
        manifest["version"]
            .as_str()
            .context("Missing release version")?,
    )?;
    ensure!(
        version.pre.is_empty() && version.build.is_empty(),
        "Expected a stable release"
    );
    if version <= semver::Version::parse(env!("CARGO_PKG_VERSION"))? {
        println!("No newer verified release available.");
        return Ok(());
    }
    let hash = manifest["sha256"][platform]
        .as_str()
        .context("Missing release checksum")?;
    let url = format!(
        "https://github.com/char-yb/springkit/releases/download/v{version}/springkit-{platform}"
    );
    let bytes = client.get(url).send()?.error_for_status()?.bytes()?;
    replace(exe, &bytes, hash)?;
    println!("Installed SpringKit {version}");
    Ok(())
}

#[cfg(unix)]
fn replace(exe: &Path, bytes: &[u8], expected: &str) -> Result<()> {
    use std::{io::Write, os::unix::fs::PermissionsExt};
    let digest = ring::digest::digest(&ring::digest::SHA256, bytes);
    let hash: String = digest.as_ref().iter().map(|b| format!("{b:02x}")).collect();
    ensure!(
        !bytes.is_empty() && hash == expected,
        "SpringKit checksum mismatch. Installation stopped."
    );
    let mut tmp =
        tempfile::NamedTempFile::new_in(exe.parent().context("Missing installation directory")?)?;
    tmp.write_all(bytes)?;
    tmp.as_file()
        .set_permissions(fs::Permissions::from_mode(0o755))?;
    tmp.as_file().sync_all()?;
    tmp.persist(exe)?;
    Ok(())
}

#[cfg(not(unix))]
fn local(_: &Path) -> Result<()> {
    bail!("The curl installer requires macOS or Linux")
}

#[cfg(all(test, unix))]
#[test]
fn only_verified_downloads_replace_the_binary() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("springkit");
    fs::write(&exe, b"original").unwrap();
    let sha = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert!(replace(&exe, b"corrupt", sha).is_err());
    assert_eq!(fs::read(&exe).unwrap(), b"original");
    replace(&exe, b"abc", sha).unwrap();
    assert_eq!(fs::read(&exe).unwrap(), b"abc");
    assert_eq!(
        fs::metadata(&exe).unwrap().permissions().mode() & 0o777,
        0o755
    );
}
