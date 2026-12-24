<h1 align="center">
  <img src="https://cdn.jsdelivr.net/gh/devicons/devicon@v2.16.0/icons/spring/spring-original.svg" width="40" height="40" alt="Spring">
  SpringKit
</h1>

<p align="center">A keyboard-driven terminal UI for Spring Initializr, written in Rust.</p>

SpringKit creates a Spring Boot project by default in `./<artifactId>` using [Spring Initializr](https://start.spring.io/). It runs without a JVM. You may need a JDK to build the generated project.

## Install SpringKit

### Quick install with curl (recommended)

On a new Mac, open **Terminal** and paste this line. It also works on Linux. You do not need Homebrew, Rust, Cargo, Git, a JDK or administrator access.

```sh
curl -fsSL https://github.com/char-yb/springkit/releases/latest/download/install.sh | sh
```

Open a new terminal to check the version and create your first project.

```sh
springkit --version
springkit init
```

To start immediately in the same terminal, run `"$HOME/.local/bin/springkit" init`.

The [installer](https://github.com/char-yb/springkit/releases/latest/download/install.sh) selects the macOS or Linux binary for ARM64 or x86-64, verifies its SHA-256 digest and installs it at `~/.local/bin/springkit`. It requires `curl` and either `sha256sum` or `shasum`. If `~/.local/bin` is missing from `PATH`, the installer adds it to `~/.zshrc` (or `$ZDOTDIR/.zshrc`) for Zsh or `~/.bashrc` for Bash. For other shells, add that directory to your path manually.

Rerun the install command to update. To remove the binary, run `rm "$HOME/.local/bin/springkit"`. Keep the PATH entry if you use other tools in that directory. You can also [download the binaries and SHA256SUMS](https://github.com/char-yb/springkit/releases/latest) directly.

Choose one installation method. If you already use Homebrew or Cargo, update through the same tool to avoid duplicate installations.

### Homebrew

Homebrew is optional. On a fresh Mac, use the curl command above. `brew install springkit` alone requires both Homebrew and the SpringKit tap.

#### First install

With [Homebrew](https://brew.sh/) installed, run this line on macOS or Linux. You do not need to clone SpringKit or install Cargo yourself.

```sh
brew tap char-yb/springkit https://github.com/char-yb/springkit.git && brew install springkit
```

Homebrew fetches the [formula](Formula/springkit.rb) from this repository, verifies the source checksum and installs Rust as a build dependency. The first build may take a few minutes. Run `springkit` for help or `springkit init` to create a project.

Verify the installation and start a project.

```sh
springkit --version
springkit init
```

#### Already registered the SpringKit tap?

SpringKit is distributed through this repository's tap. The first install command registers the tap URL because SpringKit is not in Homebrew Core. Once the tap is registered, you can install with just the formula name.

```sh
brew install springkit
```

Use `brew update && brew upgrade springkit` to update an existing installation. If a different tap provides the same name, use `char-yb/springkit/springkit` to select this formula explicitly.

**Already installed with Homebrew?** [Check your tap before upgrading](#migrate-an-existing-homebrew-installation).

#### Migrate an existing Homebrew installation

The old tap repository has been removed. If `brew update` reports `Repository not found` for SpringKit, migrate the local tap before retrying. You can keep your installed CLI and generated projects. Cargo users can skip this section.

Check the address stored in Homebrew's local copy. This works even when the old remote is unavailable.

```sh
tap="$(brew --repository char-yb/springkit)" &&
git -C "$tap" config --local --get remote.origin.url
```

| Repository in the URL | Next step |
| --- | --- |
| `char-yb/springkit` | Already configured. [Upgrade normally](#upgrade-or-remove-springkit). |
| `char-yb/homebrew-springkit` | Follow the one-time migration below. |
| No local tap directory | Use the [first install command](#first-install) to register the source repository. |

Keep the same terminal open. Check that the tap is on a clean `main` branch with no local commits ahead of the remote and no branch named `springkit-legacy`. If the address is unfamiliar or any check fails, stop and review your local changes before continuing.

```sh
git -C "$tap" status -sb
git -C "$tap" branch -vv
```

Switch the tap to the source repository, keep the old branch as `springkit-legacy`, and upgrade. The first command skips Homebrew's automatic update for that command only, so it can change the remote before fetching updates.

```sh
HOMEBREW_NO_AUTO_UPDATE=1 brew tap --custom-remote char-yb/springkit https://github.com/char-yb/springkit.git &&
git -C "$tap" branch -m main springkit-legacy &&
git -C "$tap" switch -c main --track origin/main &&
brew upgrade char-yb/springkit/springkit
```

Verify that the address is `https://github.com/char-yb/springkit.git` and the installed version matches the [current formula](Formula/springkit.rb). If the version differs, run `type -a springkit` to check whether another installation comes first on your `PATH`.

```sh
git -C "$tap" config --get remote.origin.url
springkit --version
springkit init --help
```

#### Upgrade or remove SpringKit

For subsequent upgrades, run `brew update && brew upgrade char-yb/springkit/springkit`.

To remove SpringKit, run `brew uninstall char-yb/springkit/springkit` followed by `brew untap char-yb/springkit`.

### Cargo

With a current stable [Rust toolchain](https://rust-lang.org/tools/install/), install or update [SpringKit from crates.io](https://crates.io/crates/springkit) without cloning the repository.

```sh
cargo install springkit
```

Check the installation with `springkit --version`. Run `springkit` for help or `springkit init` to create a project.

#### Install from source

To build the latest commit from GitHub, run the following command.

```sh
cargo install --locked --git https://github.com/char-yb/springkit.git springkit
```

If your Git configuration rewrites GitHub URLs to an SSH alias, prefix the install command with `CARGO_NET_GIT_FETCH_WITH_CLI=true`. Rerun the command to update. If you already have a checkout, run `cargo install --locked --path .` there instead. If the shell cannot find SpringKit, add `export PATH="$HOME/.cargo/bin:$PATH"` to your shell profile for the default Cargo installation. To remove it, run `cargo uninstall springkit`.

## Commands

Run `springkit` to see the command guide. Help and version information work offline.

| Command | Result |
| --- | --- |
| `springkit` or `springkit --help` | List available commands |
| `springkit init` | Open the interactive project generator |
| `springkit help init` or `springkit init --help` | Show generator shortcuts |
| `springkit --version` | Print the installed version |

## Create your first project

Open an interactive terminal with internet access. The current directory is the default parent folder. Press **P** in Project or Review to change it.

```sh
mkdir -p "$HOME/projects"
cd "$HOME/projects"
springkit init
```

This walkthrough creates a Kotlin service called `order-api` with Gradle Kotlin DSL, Spring Web and Spring Data JPA. The examples show a 96 × 22 terminal. Available versions, defaults and advisories change over time.

### 1. Configure the project

![SpringKit starts with the Build field highlighted in Project and the dependency catalog on the right.](docs/screenshots/project.png)

Use **↑ / ↓** to move between fields. Press **← / →** to cycle through choices or **Enter** to open the list. In a text field, press **Enter**, **Ctrl+U** to clear the old value, then type and press **Enter** again. **Esc** discards an edit.

| Field | Choose or enter |
| --- | --- |
| Build | Gradle - Kotlin |
| Language | Kotlin |
| Group | `dev.example` |
| Artifact | `order-api` |

Build and language are independent. For a Java project with Maven, select **Maven** and **Java** instead. Name follows Artifact and Package becomes `dev.example.orderapi`. Edit either to override it. Press **R** on that field to restore automatic updates.

At 88 columns or more, both panes are visible. In a narrower terminal, press **Tab** or **Shift+Tab** to switch panes. The minimum size is 40 × 12.

#### Choose where to save

Press **P** in either pane or in Review. Type an existing parent folder or press **Tab** to open the macOS folder picker or a Linux desktop dialog (Zenity or KDialog). If a dialog is unavailable, enter the path directly. Relative paths start in the directory where you launched SpringKit. You can also use an absolute path or `~/projects`. Enter spaces without shell quotes.

```text
Parent folder
~/projects▏

Project destination
~/projects/order-api

Tab Browse   Enter Apply   Esc Cancel
```

Choosing a folder fills the input. Check the preview and press **Enter** to apply it or **Esc** to keep the previous location. **Ctrl+U** clears the field to use the current directory. SpringKit appends the Artifact name automatically. The parent path stays local. If the destination already exists, change the parent or Artifact before generating.

### 2. Select dependencies

Press **/** and type `spring web`. Press **Enter** to focus the results, then **Space** on Spring Web. Repeat with `spring data jpa`. Search matches names, IDs and categories locally.

![Spring Data JPA is checked. The header shows two selections even though the filter only shows one result.](docs/screenshots/dependencies.png)

The header shows **2 selected** because Spring Web stays selected across searches. Press **Space** again to remove a selection or **Esc** to clear the filter. You can also continue with no dependencies.

### 3. Review the request

Press **Enter** in Dependencies to review every field, both dependency IDs and the destination. Scroll with **↑ / ↓**. Press **Esc** to edit or **Enter** to request the archive and start the checks.

![Review lists the destination ./order-api, Kotlin, Gradle Kotlin DSL and the selected data-jpa and web IDs.](docs/screenshots/review.png)

### 4. Decide whether to save

SpringKit checks the staged project's dependency metadata before creating the destination. An advisory can come from a build plugin. A partial graph means some transitive versions remain unverified.

![Dependency warnings show a Commons Lang advisory, incomplete coverage and the default No decision.](docs/screenshots/consent.png)

**The default is No.** Scroll through the report. If you are unsure, press **N** or **Esc** to discard the staged copy and return to review. Press **Esc** again to change settings. Only **Y** accepts the displayed risks and saves this project. **Enter** never accepts a warning.

On success the terminal returns to your shell and prints the created path.

```text
Created ./order-api
```

With the example above, run `cd "$HOME/projects/order-api"` to inspect `build.gradle.kts`, `gradlew` and `src/main/kotlin/dev/example/orderapi/`. SpringKit never runs the wrapper, installs project dependencies or launches the application.

## Release and advisory checks

- Java choices are limited to [Oracle-designated LTS releases](https://www.oracle.com/java/technologies/java-se-support-roadmap.html) offered by Initializr. The current list is 8, 11, 17, 21 and 25. SpringKit keeps an eligible default, otherwise it prefers the highest offered LTS release. An absent default requires an explicit choice. With no recognized Java LTS option, generation is blocked.
- At startup SpringKit fetches the public [endoflife.date catalog](https://endoflife.date/docs/api/v1/). When it identifies a maintained LTS line among the offered Spring Boot releases, choices are restricted to that line or other eligible LTS lines. A stable release or [extended commercial support](https://spring.io/support-policy/) alone does not establish LTS.
- Initializr controls library versions through the build and dependency management. SpringKit reads the generated Maven or Gradle declarations and uses the Boot BOM for recognized managed versions. It leaves those constraints intact. The report distinguishes LTS, end of life, no LTS designation and unknown status. When no LTS choice is exposed, you can cancel or accept an exception for this project only.
- Package coordinates and versions are sent to Maven Central, [deps.dev](https://docs.deps.dev/api/v3/) and [OSV](https://osv.dev/) for version and advisory lookup. These checks do not send project names, descriptions or source files. Results include advisory IDs and CVE aliases when available. Missing versions, service failures and partial coverage require explicit approval.
- The report covers recognized declarations and candidate transitive versions. It cannot reproduce every Maven or Gradle resolution rule without running the build. SpringKit queries up to 32 root graphs and checks up to 2,000 package versions. For missing graphs it follows explicit compile and runtime dependencies across publishers, including build plugin dependencies. The fallback starts up to 96 POM requests, with six in flight at most, and stops scheduling new batches after 20 seconds. It reports incomplete coverage when graphs are unavailable. Maven inheritance, exclusions, conflict resolution and Gradle variants can change the actual versions. An empty advisory result only covers the versions queried.

Esc cancels generation before publication. At the top level Esc asks before discarding changes. Ctrl+C exits from any screen.

## Network and output

SpringKit loads metadata at startup and checks dependencies when a Boot version is selected. Search and navigation work locally. Incompatible selections move to the top with a `[!]` marker. Remove them with Space or choose a compatible Boot version. If loading fails, press R to retry.

Confirmation sends an encoded form to Spring Initializr. A failed generation keeps the draft available for retry or editing. The archive is limited to 32 MiB, 128 MiB expanded and 4,096 entries. SpringKit checks paths, file types and the root build file in a private temporary directory. It publishes the directory without overwriting an existing file, folder or symlink.

## Publishing a release

Set the same version in `Cargo.toml` and `Cargo.lock`, then publish a stable GitHub Release with a matching tag such as `v0.2.0`. A Git tag alone does not trigger a formula update. Drafts and prereleases are ignored.

The [Homebrew workflow](https://github.com/char-yb/springkit/actions/workflows/update-formula.yml) runs when a stable release is published. It checks the highest stable release against the archived Cargo files, computes the SHA-256 checksum and commits the updated [formula](Formula/springkit.rb) to `main` in this repository. It also checks for missed releases twice an hour and when the updater changes. Confirm that the formula points to the new release before announcing Homebrew availability.

## Development

```sh
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests use fixtures, loopback HTTP and the system `script` utility for terminal restoration. They require no external service.

## Publishing releases

Each published stable release triggers native builds for Apple Silicon and Intel Macs and for ARM64 and x86-64 Linux. The workflow builds the tagged source using the lockfile, checks the CLI on each platform and uploads the binaries, `SHA256SUMS` and `install.sh` to the release. It then tests the public installer with a temporary home directory on each platform. Allow the workflow to finish before sharing the new release.

After the first manual publication, configure [Trusted Publishing](https://crates.io/docs/trusted-publishing/) in the crate settings once. Select GitHub, set the owner to `char-yb`, the repository to `springkit` and the workflow filename to `publish-crates.yml`. Leave the environment blank.

Update the version in `Cargo.toml` and `Cargo.lock`, then publish a stable GitHub release tagged `vX.Y.Z` at that commit. The workflow checks the tag, runs tests and verifies the package before requesting a short-lived publishing token. It installs the published version and checks the CLI. Drafts and prereleases do not publish to crates.io.

[MIT License](LICENSE) · [Spring icon by Devicon](https://github.com/devicons/devicon/tree/v2.16.0/icons/spring)
