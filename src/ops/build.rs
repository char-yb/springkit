use super::{Template, deploy, invoke, validate_image};
use anyhow::{Context, Result, ensure};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::NamedTempFile;

#[derive(Clone, Copy)]
enum Build {
    Gradle,
    Maven,
}

impl Build {
    fn detect() -> Result<Self> {
        match (
            Path::new("pom.xml").is_file(),
            Path::new("build.gradle").is_file(),
            Path::new("build.gradle.kts").is_file(),
        ) {
            (true, false, false) => Ok(Self::Maven),
            (false, true, false) | (false, false, true) => Ok(Self::Gradle),
            _ => anyhow::bail!(
                "Run from a module with one pom.xml, build.gradle or build.gradle.kts"
            ),
        }
    }
    fn tool(self) -> &'static str {
        let (wrapper, system) = match self {
            Self::Gradle => ("./gradlew", "gradle"),
            Self::Maven => ("./mvnw", "mvn"),
        };
        if Path::new(wrapper).is_file() {
            wrapper
        } else {
            system
        }
    }
    fn jars(self) -> &'static str {
        match self {
            Self::Gradle => "build/libs",
            Self::Maven => "target",
        }
    }
}

pub(super) fn run(profile: Option<String>, port: Option<u16>, dry: bool) -> Result<()> {
    let system = Build::detect()?;
    let mut cmd = Command::new(system.tool());
    cmd.arg(match system {
        Build::Gradle => "bootRun",
        Build::Maven => "spring-boot:run",
    });
    if let Some(profile) = profile {
        cmd.env("SPRING_PROFILES_ACTIVE", profile);
    }
    if let Some(port) = port {
        cmd.env("SERVER_PORT", port.to_string());
    }
    invoke(&mut cmd, dry)
}

pub(super) fn build(image: Option<String>, dockerfile: Option<PathBuf>, dry: bool) -> Result<()> {
    let system = Build::detect()?;
    let mut cmd = Command::new(system.tool());
    if let Some(image) = &image {
        validate_image(image)?;
        if !dry {
            cmd.env("DOCKER_HOST", deploy::local_host()?)
                .env_remove("DOCKER_CONTEXT");
        }
        if dockerfile.is_none() {
            match system {
                Build::Gradle => cmd
                    .arg("bootBuildImage")
                    .arg(format!("--imageName={image}")),
                Build::Maven => cmd
                    .arg("spring-boot:build-image")
                    .arg(format!("-Dspring-boot.build-image.imageName={image}")),
            };
            return invoke(&mut cmd, dry);
        }
    }
    if let Some(file) = &dockerfile {
        ensure!(
            file.is_file(),
            "Dockerfile not found. Try springkit generate dockerfile"
        );
    }
    cmd.arg(match system {
        Build::Gradle => "bootJar",
        Build::Maven => "package",
    });
    invoke(&mut cmd, dry)?;
    if let (Some(image), Some(file)) = (image, dockerfile) {
        let jar = if dry {
            format!("{}/<boot-jar>", system.jars())
        } else {
            let mut jars = Vec::new();
            for entry in fs::read_dir(system.jars())? {
                let path = entry?.path();
                if path.extension().is_some_and(|e| e == "jar")
                    && path.is_file()
                    && !["-plain.jar", "-sources.jar", "-javadoc.jar"]
                        .iter()
                        .any(|suffix| path.to_string_lossy().ends_with(suffix))
                {
                    jars.push(path);
                }
            }
            ensure!(
                jars.len() == 1,
                "Expected one application JAR in {}. Check stale build outputs.",
                system.jars()
            );
            jars[0].display().to_string()
        };
        let mut docker = if dry {
            Command::new("docker")
        } else {
            deploy::docker()?
        };
        invoke(
            docker.args(["build", "-f"]).arg(file).args([
                "-t",
                &image,
                "--build-arg",
                &format!("JAR_FILE={jar}"),
                ".",
            ]),
            dry,
        )?;
    }
    Ok(())
}

pub(super) fn generate(kind: Template, java: &str, apply: bool) -> Result<()> {
    let system = Build::detect()?;
    let (file, content) = match kind {
        Template::Dockerfile => (
            "Dockerfile",
            format!(
                r#"FROM eclipse-temurin:{java}-jre
WORKDIR /app
ARG JAR_FILE={}/*.jar
COPY ["${{JAR_FILE}}", "/app/app.jar"]
USER 10001:10001
EXPOSE 8080
ENTRYPOINT ["java", "-jar", "/app/app.jar"]
"#,
                system.jars()
            ),
        ),
        Template::Actions => {
            let task = match system {
                Build::Gradle => "build",
                Build::Maven => "--batch-mode verify",
            };
            let tool = system.tool();
            (
                ".github/workflows/springkit.yml",
                format!(
                    r#"name: SpringKit build
on: workflow_dispatch
permissions:
  contents: read
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@d23441a48e516b6c34aea4fa41551a30e30af803 # v6
        with:
          persist-credentials: false
      - uses: actions/setup-java@b6effb05e454b25005698d916606bdc6ffcbf961 # v5
        with:
          distribution: temurin
          java-version: '{java}'
      - run: {tool} {task}
"#
                ),
            )
        }
    };
    print!("{content}");
    if !apply {
        eprintln!("Preview only. Append --apply to create {file}.");
        return Ok(());
    }
    let path = Path::new(file);
    for dir in path
        .ancestors()
        .skip(1)
        .filter(|p| !p.as_os_str().is_empty())
    {
        ensure!(!dir.is_symlink(), "Refusing to write through a symlink");
    }
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    fs::create_dir_all(parent)?;
    let mut tmp = NamedTempFile::new_in(parent)?;
    tmp.write_all(content.as_bytes())?;
    tmp.persist_noclobber(path)
        .with_context(|| format!("Cannot create {file}. Existing files are never replaced"))?;
    eprintln!("Created {file}");
    Ok(())
}
