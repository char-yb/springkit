[SpringKit](../README.md) / Maintainers

# Publishing a release

Set the same version in `Cargo.toml` and `Cargo.lock`, then publish a stable GitHub Release with a matching tag such as `v0.2.0`. A Git tag alone does not trigger a formula update. Drafts and prereleases are ignored.

The [Homebrew workflow](https://github.com/char-yb/springkit/actions/workflows/update-formula.yml) runs when a stable release is published. It checks the highest stable release against the archived Cargo files, computes the SHA-256 checksum and commits the updated [formula](../Formula/springkit.rb) to `main` in this repository. It also checks for missed releases twice an hour and when the updater changes. Confirm that the formula points to the new release before announcing Homebrew availability.

Each published stable release triggers native builds for Apple Silicon and Intel Macs and for ARM64 and x86-64 Linux. The workflow builds the tagged source using the lockfile, checks the CLI on each platform and uploads the binaries, `SHA256SUMS` and `install.sh` to the release. Each Mac tests the installer in a temporary home directory on its build runner, using the local binary in place of the pending download. After publication, the workflow downloads all six public files and compares them byte for byte with the release files. Both Linux architectures also run the public installer in temporary home directories. Allow the workflow to finish before sharing the new release. After the native release workflow succeeds, the [Pages workflow](../.github/workflows/installer-pages.yml) checks all four public binaries against the checksums and installer, then publishes the version-specific script. A missing or invalid file leaves the previous installer in place. Keep older release assets available for cached installers.

After the first manual publication, configure [Trusted Publishing](https://crates.io/docs/trusted-publishing/) in the crate settings once. Select GitHub, set the owner to `char-yb`, the repository to `springkit` and the workflow filename to `publish-crates.yml`. Leave the environment blank.

Update the version in `Cargo.toml` and `Cargo.lock`, then publish a stable GitHub release tagged `vX.Y.Z` at that commit. The workflow checks the tag, runs tests and verifies the package before requesting a short-lived publishing token. It installs the published version and checks the CLI. Drafts and prereleases do not publish to crates.io.
