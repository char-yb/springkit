"""Update only SpringKit's pinned release fields. Never run downloaded code."""
import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
import tomllib
from pathlib import Path

FORMULA = Path("Formula/springkit.rb")
ARCHIVE_BASE = "https://github.com/char-yb/springkit/archive/refs/tags/"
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
    urls = re.findall(r'^  url "([^"]+)"$', formula, re.MULTILINE)
    if len(urls) != 1:
        raise ValueError("Expected exactly one formula URL")
    tag = urls[0].removeprefix(ARCHIVE_BASE).removesuffix(".tar.gz")
    if urls[0] != source_url(tag):
        raise ValueError("Expected a SpringKit release archive")
    return version(tag)


def source_url(tag):
    return f"{ARCHIVE_BASE}{tag}.tar.gz"


def verify_archive(data, expected):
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


def update(formula, tag, data):
    if version(tag) <= current(formula):
        return formula
    number = tag.removeprefix("v")
    verify_archive(data, number)
    for field, value in {
        "url": source_url(tag),
        "sha256": hashlib.sha256(data).hexdigest(),
    }.items():
        formula, count = re.subn(
            rf'^  {field} "[^"]+"$', f'  {field} "{value}"', formula, flags=re.MULTILINE
        )
        if count != 1:
            raise ValueError(f"Expected exactly one {field} field")
    return formula


def main():
    tag = stable_tag(release for page in json.load(sys.stdin) for release in page)
    formula = FORMULA.read_text()
    if tag is None:
        print("No stable SpringKit release found.")
        return
    if version(tag) <= current(formula):
        print(f"Already up to date with {tag}.")
        return
    data = subprocess.check_output([
        "curl", "--fail", "--silent", "--show-error", "--location", "--proto", "=https",
        "--retry", "3", "--max-time", "90", "--max-filesize", "67108864", source_url(tag),
    ])
    FORMULA.write_text(update(formula, tag, data))
    print(f"Updated SpringKit to {tag}.")


if __name__ == "__main__":
    main()
