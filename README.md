<h1 align="center">
  <img src="https://cdn.jsdelivr.net/gh/devicons/devicon@v2.16.0/icons/spring/spring-original.svg" width="40" height="40" alt="Spring">
  SpringKit
</h1>

<p align="center">Create Spring Boot projects and review dependencies from your terminal.</p>

<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#guides">Guides</a> ·
  <a href="https://github.com/char-yb/springkit/releases">Releases</a> ·
  <a href="#development">Development</a>
</p>

SpringKit is a Rust CLI for [Spring Initializr](https://start.spring.io/). Choose your build, language and dependencies with the keyboard, review the generated project and check advisories before saving. SpringKit runs without a JVM on macOS and Linux (ARM64 and x86-64). Building the generated application requires a JDK.

## Quick start

Install the latest verified release with curl.

```sh
curl -fsSL https://char-yb.github.io/springkit | sh
```

Open a new terminal, then run the generator in the directory where you keep your projects.

```sh
springkit --version
springkit init
```

When a new version is available, run [`springkit update`](docs/installation.md#update-springkit) (v0.4.2 and later). Use `springkit update --dry-run` to preview the installation method and path without changing anything.

Starting with v0.4.1, SpringKit suggests corrections for mistyped commands and options. For example, `springkit --vrsion` suggests `--version` without running it.

In the development build, press **I** for **Import project** or **T** for **Team templates**. [Preview and apply settings](docs/init.md#load-settings-in-the-tui) from either pane or Review.

Confirm **Package** with **Enter** to move to Dependencies. Press **/** to search and **Space** to select a dependency.

Click **Review** or press **Ctrl+R** from either pane. In Review, click **Generate** or press **Enter** or **G**. **P** changes the destination. SpringKit saves to `./<artifactId>` by default and never overwrites an existing project.

In v0.3.0 and later, use **← / →** to switch panes and **↑ / ↓** to move between rows. You can also click fields, dependencies and footer actions, or scroll with the mouse wheel.

Selected dependencies show `[v]`. In this [v0.4.9 Kotlin walkthrough](docs/init.md), the search shows only Spring Data JPA, but Spring Web stays selected too.

![SpringKit shows two selected dependencies for order-api and one match for Spring Data JPA](docs/screenshots/dependencies.svg)

Prefer [Homebrew](docs/installation.md#homebrew), [Cargo](docs/installation.md#cargo) or a [release binary](https://github.com/char-yb/springkit/releases/latest)? Homebrew now installs a prebuilt binary without compiling Rust. Choose one installation method to avoid conflicting copies.

## Guides

| I want to… | Start here |
| --- | --- |
| Install, update or uninstall SpringKit | [Installation](docs/installation.md) |
| Create a Kotlin or Java service and review warnings | [Project walkthrough](docs/init.md) |
| Inspect an existing build or preview a dependency edit | [Existing projects](docs/existing-projects.md) |
| Find a starter and check Spring Boot compatibility | [Dependency search and checks](docs/dependency-checks.md) |
| Set up local databases or Redis only when needed | [Optional Docker services](docs/docker.md) |
| Run, build or deploy an app locally | [Local operations](docs/operations.md) |
| Monitor Actuator, follow logs or roll back an image | [Monitoring and recovery](docs/operations.md#monitor-a-local-application) |
| Reuse settings or share them with a team | [Presets](docs/presets.md) |
| Check tools, local ports and Redis | [Doctor](docs/doctor.md) |

## Scripted generation

Preview the exact Initializr request without opening a terminal UI or writing files.

```sh
springkit init --name order-api --build gradle-kotlin --language kotlin --dependencies web,data-jpa --dry-run
```

Use `--no-interactive` to download and check the project. Read the [report and save policy](docs/init.md#scripted-generation) before adding `--accept-warnings`. Plain `springkit init` still opens the TUI.

Reuse [settings from a local project](docs/init.md#reuse-a-local-project) with `springkit init --from ../order-api --name payment-api --dry-run`. Review the package before generating.

## Team templates

Run `springkit template list` and `springkit template show api` from a repository with [shared JSON templates](docs/presets.md#team-templates). Use `springkit init --template api --name order-api` to customize one without importing it.

## Presets and Doctor

These optional commands require [SpringKit v0.4.0 or later](docs/installation.md). In `springkit init`, press **S** in Review to save reusable settings. You can also start with an empty preset.

```sh
springkit preset save my-backend
springkit doctor --preset my-backend
springkit init --preset my-backend
```

Plain `springkit init` keeps its existing defaults. Run `springkit doctor` independently to check your local tools and port 8080.

## Existing projects

These commands require SpringKit v0.2.0 or later. Check with `springkit --version` and [update your installation](docs/installation.md) if needed.

From a module containing `pom.xml`, `build.gradle` or `build.gradle.kts`, try the following read-only workflow.

```sh
springkit inspect
springkit deps search "Spring Web"
springkit deps check web
springkit deps add web
```

Use [`springkit deps updates`](docs/existing-projects.md#check-for-updates) for a read-only check of Spring Boot and pinned dependencies. This sends group and artifact names to Maven Central.

The last command in the example previews one starter declaration. Only `--apply` writes changes. Run `springkit deps check` to review all recognized direct declarations or `springkit deps --help` for edit syntax.

## Optional Docker services

Docker services and local operations require [SpringKit v0.3.0 or later](docs/installation.md).

Skip this step if you already have a development environment. The picker starts with every service off and opens only when you run `springkit docker` without arguments.

```sh
springkit docker                         # Choose services and ports interactively
springkit docker postgres:15432 redis    # Or preview a specific combination
```

![Docker picker with PostgreSQL on port 15432 and Redis on port 6379 selected](docs/screenshots/docker.png)

[Save the Compose file and connect Spring Boot](docs/docker.md). The `docker` generator leaves containers, application settings and existing Compose files untouched.

## Local operations

From a trusted Spring Boot module, preview a build and a local deployment. Each command works independently.

```sh
springkit run --profile local --dry-run
springkit build --image demo:v1 --dry-run
springkit deploy --image demo:v1
```

[Run and build, generate a Dockerfile or workflow, and deploy locally](docs/operations.md). Use `springkit help <command>` for options.

For a running application with Actuator on port 8081, run `springkit monitor --port 8081` to [watch health and request metrics](docs/operations.md#monitor-a-local-application).

![SpringKit monitoring order-api on port 8081 with health UP, JVM memory, latency and throughput](docs/screenshots/monitor.png)

## Network and privacy

- `init` uses Initializr and external metadata services. [See what gets sent and how advisory checks work](docs/init.md#release-and-advisory-checks).
- `inspect` and edits by Maven coordinate work offline. Search, checks and additions by ID send the Boot version to Initializr. Search terms and build files stay local.
- `init`, `inspect` and `deps` never run your build. `run` and `build` execute project code unless you pass `--dry-run`. Use only trusted wrappers, Dockerfiles and Compose files.
- `status` and `monitor` read Actuator over IPv4 loopback. Docker operations require a local Unix socket. SpringKit has no remote deployment or Kubernetes integration.

## Development

Use stable Rust and the system `script` utility. Tests use local fixtures and loopback HTTP.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

[Report an issue](https://github.com/char-yb/springkit/issues) · [Release guide](docs/releases.md) · [MIT License](LICENSE) · [Spring icon by Devicon](https://github.com/devicons/devicon/tree/v2.16.0/icons/spring)
