"""Update only SpringKit's pinned release fields. Never run downloaded code."""
import argparse
import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
from pathlib import Path

FORMULA = Path("Formula/springkit.rb")
ARCHIVE_BASE = "https://github.com/char-yb/springkit/archive/refs/tags/"
PLATFORMS = ("macos-arm64", "macos-x86_64", "linux-arm64", "linux-x86_64")
RELEASE_BASE = "https://github.com/char-yb/springkit/releases/download"
VERSION = re.compile(r"v?(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)")


def version(tag):
    match = VERSION.fullmatch(tag)
    if not match:
        raise ValueError("Expected a stable X.Y.Z or vX.Y.Z tag")
    return tuple(map(int, match.groups()))


def newest(tags):
    return max((tag for tag in tags if VERSION.fullmatch(tag)), key=version, default=None)


def stable_tag(releases):
    return newest(
        release["tag_name"] for release in releases
        if not release["draft"] and not release["prerelease"]
    )


def current(formula):
    numbers = re.findall(r'^  version "([^"]+)"$', formula, re.MULTILINE)
    if len(numbers) != 1 or formula.count(RELEASE_BASE + '/v#{version}/springkit-#{platform}"') != 1:
        raise ValueError("Expected a single version and canonical release URL")
    return version(numbers[0])


def render(formula, tag, hashes):
    current(formula)
    version(tag)
    if not tag.startswith("v"):
        raise ValueError("Expected a vX.Y.Z tag")
    formula = re.sub(r'^  version "[^"]+"$', f'  version "{tag[1:]}"', formula, flags=re.MULTILINE)
    for platform in PLATFORMS:
        digest = hashes[platform]
        if not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError(f"Invalid checksum for {platform}")
        formula, count = re.subn(
            rf'(^    "{platform}" +=> ")[0-9a-f]{{64}}",$',
            rf'\g<1>{digest}",', formula, flags=re.MULTILINE,
        )
        if count != 1:
            raise ValueError(f"Expected one checksum for {platform}")
    return formula


def verify_archive(data, expected):
    import tomllib

    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        root = archive.next()
        if not root or not root.isdir() or not root.name.startswith("springkit-"):
            raise ValueError("Unexpected source archive")

        def read(name):
            member = archive.getmember(f"{root.name}/{name}")
            if not member.isfile() or member.size > 4 * 1024 * 1024:
                raise ValueError(f"Invalid {name}")
            return tomllib.loads(archive.extractfile(member).read().decode())

        package = read("Cargo.toml")["package"]
        locked = read("Cargo.lock")["package"]
        if package["name"] != "springkit" or package["version"] != expected:
            raise ValueError("Cargo.toml does not match the release")
        if not any(p["name"] == "springkit" and p["version"] == expected for p in locked):
            raise ValueError("Cargo.lock does not match the release")


def download(url):
    return subprocess.check_output([
        "curl", "--fail", "--silent", "--show-error", "--location", "--proto", "=https",
        "--retry", "3", "--max-time", "90", "--max-filesize", "67108864", url,
    ])


def update(formula, tag):
    if version(tag) < current(formula):
        return formula
    verify_archive(download(f"{ARCHIVE_BASE}{tag}.tar.gz"), tag.removeprefix("v"))
    base = f"{RELEASE_BASE}/{tag}"
    hashes = {}
    for platform in PLATFORMS:
        data = download(f"{base}/springkit-{platform}")
        if not data:
            raise ValueError(f"Empty binary for {platform}")
        hashes[platform] = hashlib.sha256(data).hexdigest()
    expected = "".join(f"{digest}  springkit-{key}\n" for key, digest in hashes.items())
    if download(f"{base}/SHA256SUMS") != expected.encode():
        raise ValueError("Release checksums do not match the downloaded binaries")
    return render(formula, tag, hashes)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--preview", nargs=2, metavar=("TAG", "ASSET"))
    parser.add_argument("--tag")
    args = parser.parse_args()
    formula = FORMULA.read_text()
    if args.preview:
        tag, asset = args.preview
        path = Path(asset)
        platform = path.name.removeprefix("springkit-")
        if platform not in PLATFORMS or not path.stat().st_size:
            raise ValueError("Expected a nonempty SpringKit binary")
        hashes = dict.fromkeys(PLATFORMS, "0" * 64)
        hashes[platform] = hashlib.sha256(path.read_bytes()).hexdigest()
        print(render(formula, tag, hashes), end="")
        return

    releases = [release for page in json.load(sys.stdin) for release in page]
    tag = stable_tag(releases)
    if args.tag and tag != args.tag:
        raise ValueError("Requested tag is not the latest stable release")
    if tag is None or (not args.tag and version(tag) <= current(formula)):
        print("No newer stable release.")
        return
    runs = subprocess.check_output([
        "gh", "run", "list", "--workflow", "release-binaries.yml", "--branch", tag,
        "--event", "release", "--status", "success", "--limit", "1", "--json", "databaseId",
    ])
    if not json.loads(runs):
        if args.tag:
            raise ValueError("No successful native release run for this tag")
        print("Waiting for a successful native release workflow.")
        return
    release = next(item for item in releases if item["tag_name"] == tag)
    required = {"SHA256SUMS", "install.sh", *(f"springkit-{p}" for p in PLATFORMS)}
    if not required.issubset(a["name"] for a in release["assets"] if a["state"] == "uploaded"):
        if args.tag:
            raise ValueError("Release assets are incomplete")
        print("Waiting for release assets.")
        return
    result = update(formula, tag)
    if version(tag) == current(formula):
        if result != formula:
            raise ValueError("Published checksums differ from the pinned formula")
        print(f"Verified {tag}.")
        return
    FORMULA.write_text(result)
    print(f"Updated SpringKit to {tag}.")


if __name__ == "__main__":
    main()
