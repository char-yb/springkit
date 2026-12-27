[SpringKit](../README.md) / Maintainers

# Publishing a release

Set the same version in `Cargo.toml` and `Cargo.lock`. Run `make release-docs` to regenerate the README walkthrough label and all four project screenshots from the offline TUI fixture. Review the rendered screens and include them with the version bump. Keep historical minimum versions accurate.

Before publishing, run `make check-release-docs SPRINGKIT_RELEASE_TAG=vX.Y.Z` with the intended tag. Both the native and crates.io release jobs repeat this check. Publish a stable GitHub Release at the verified commit with the matching tag. A Git tag alone does not trigger a formula update. Drafts and prereleases are ignored.

Each published stable release triggers native builds for Apple Silicon and Intel Macs and for ARM64 and x86-64 Linux. The workflow builds the tagged source using the lockfile, checks the CLI on each platform and uploads the binaries, `SHA256SUMS` and `install.sh` to the release. Each Mac tests the installer in a temporary home directory on its build runner, using the local binary in place of the pending download. After publication, the workflow downloads all six public files and compares them byte for byte with the release files. Both Linux architectures also run the public installer in temporary home directories. Allow the workflow to finish before sharing the new release. After the native release workflow succeeds, the [Pages workflow](../.github/workflows/installer-pages.yml) checks all four public binaries against the checksums and installer, then publishes the version-specific script. A missing or invalid file leaves the previous installer in place. Keep older release assets available for cached installers.

## Homebrew

Before uploading, both Mac build runners install their own binary through a temporary tap and run the formula tests. The test uses the release URL and seeds Homebrew’s cache with the locally built executable. A failed install blocks publication. Older tags without this test script can still be backfilled manually.

After the native workflow succeeds, the [Homebrew workflow](../.github/workflows/update-formula.yml) runs on Ubuntu. It checks the newest stable tag against the archived Cargo files and compares all four public binaries with `SHA256SUMS`. It commits the version and four digests to the [formula](../Formula/springkit.rb) on `main`. A pending build or incomplete release leaves the previous formula in place.

The updater also checks twice an hour and when its code changes. To verify the latest stable release again, run `gh workflow run update-formula.yml -f tag=vX.Y.Z` with the actual tag. This checks the published files against the pinned digests without requesting another Mac. Confirm the formula version before announcing Homebrew availability.

## crates.io

After the first manual publication, configure [Trusted Publishing](https://crates.io/docs/trusted-publishing/) in the crate settings once. Select GitHub, set the owner to `char-yb`, the repository to `springkit` and the workflow filename to `publish-crates.yml`. Leave the environment blank.

Update the version in `Cargo.toml` and `Cargo.lock`, then publish a stable GitHub release tagged `vX.Y.Z` at that commit. The workflow checks the tag, runs tests and verifies the package before requesting a short-lived publishing token. It installs the published version and checks the CLI. Drafts and prereleases do not publish to crates.io.
