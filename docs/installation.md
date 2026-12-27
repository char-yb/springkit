[SpringKit](../README.md) / Installation

# Install SpringKit

## Quick install with curl

On a new Mac, open **Terminal** and paste this line. It also works on Linux. You do not need Homebrew, Rust, Cargo, Git, a JDK or administrator access.

```sh
curl -fsSL https://char-yb.github.io/springkit | sh
```

Open a new terminal to check the version and create your first project.

```sh
springkit --version
springkit init
```

To start immediately in the same terminal, run `"$HOME/.local/bin/springkit" init`. For future updates, run [`springkit update`](#update-springkit).

The [Pages installer](https://char-yb.github.io/springkit/) serves the last verified build while a new release is in progress. The installer selects the macOS or Linux binary for ARM64 or x86-64, verifies its SHA-256 digest and installs it at `~/.local/bin/springkit`. It requires `curl` and either `sha256sum` or `shasum`. If `~/.local/bin` is missing from `PATH`, the installer adds it to `~/.zshrc` (or `$ZDOTDIR/.zshrc`) for Zsh or `~/.bashrc` for Bash. For other shells, add that directory to your path manually.

To remove the binary, run `rm "$HOME/.local/bin/springkit"`. Keep the PATH entry if you use other tools in that directory. You can also [download the binaries and SHA256SUMS](https://github.com/char-yb/springkit/releases/latest) directly.

Choose one installation method. If you already use Homebrew or Cargo, update through the same tool to avoid duplicate installations.

## Update SpringKit

Available in SpringKit v0.4.2 and later.

```sh
springkit update --dry-run
springkit update
springkit --version
```

The optional preview prints the method and path without contacting a server. The update targets the executable you launched. If you have multiple copies, run `type -a springkit` and use the full path to select one.

- **curl** checks the latest verified release on GitHub Pages. It verifies the SHA-256 checksum before replacing `~/.local/bin/springkit` and skips equal or older versions. A manually copied binary at this location is treated as a curl install unless Cargo tracks it.
- **Homebrew** checks that the active `brew` manages this installation, then runs `brew update` and `brew upgrade char-yb/springkit/springkit`.
- **Cargo** reads the installation record and keeps the same installation root and source (crates.io or the official GitHub repository's default branch). For local builds, pinned branches or other sources, repeat your original install command.

If your current version doesn't recognize `update`, first rerun the [curl installer](#quick-install-with-curl), [Homebrew upgrade](#homebrew) or [Cargo install](#cargo) matching your installation.

## Homebrew

Homebrew downloads the prebuilt executable for macOS or Linux (ARM64 or x86-64) and verifies its SHA-256 checksum. No Rust toolchain is required. Register the tap and install SpringKit in one step.

```sh
brew tap char-yb/springkit https://github.com/char-yb/springkit.git && brew install char-yb/springkit/springkit
```

The full name [trusts only this formula](https://docs.brew.sh/Tap-Trust). After the first install, you can use `brew install springkit`. To upgrade, run [`springkit update`](#update-springkit) or `brew update && brew upgrade springkit`. To remove, run `brew uninstall springkit` and `brew untap char-yb/springkit`.

<details>
<summary>Using the retired homebrew-springkit tap? Migrate your installation</summary>

The old tap repository has been removed. If `brew update` reports `Repository not found` for SpringKit, migrate the local tap before retrying. You can keep your installed CLI and generated projects. Cargo users can skip this section.

Check the address stored in Homebrew's local copy. This works even when the old remote is unavailable.

```sh
tap="$(brew --repository char-yb/springkit)" &&
git -C "$tap" config --local --get remote.origin.url
```

| Repository in the URL | Next step |
| --- | --- |
| `char-yb/springkit` | Already configured. Run `brew update && brew upgrade springkit`. |
| `char-yb/homebrew-springkit` | Follow the one-time migration below. |
| No local tap directory | Use the [first install command](#homebrew) to register the source repository. |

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

Verify that the address is `https://github.com/char-yb/springkit.git` and the installed version matches the [current formula](../Formula/springkit.rb). If the version differs, run `type -a springkit` to check whether another installation comes first on your `PATH`.

```sh
git -C "$tap" config --get remote.origin.url
springkit --version
springkit init --help
```

</details>

## Cargo

With a current stable [Rust toolchain](https://rust-lang.org/tools/install/), install or update [SpringKit from crates.io](https://crates.io/crates/springkit) without cloning the repository.

```sh
cargo install springkit
```

Check the installation with `springkit --version`. Run `springkit` for help or `springkit init` to create a project. For future updates, run [`springkit update`](#update-springkit).

### Install from source

To build the latest commit from GitHub, run the following command.

```sh
cargo install --locked --git https://github.com/char-yb/springkit.git springkit
```

If your Git configuration rewrites GitHub URLs to an SSH alias, prefix the install command with `CARGO_NET_GIT_FETCH_WITH_CLI=true`. Rerun the command to update. If you already have a checkout, run `cargo install --locked --path .` there instead. If the shell cannot find SpringKit, add `export PATH="$HOME/.cargo/bin:$PATH"` to your shell profile for the default Cargo installation. To remove it, run `cargo uninstall springkit`.
