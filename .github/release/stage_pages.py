"""Stage a version-pinned Pages installer only after checking all public assets."""
import hashlib
import json
import re
import sys
from pathlib import Path

PLATFORMS = ("macos-arm64", "macos-x86_64", "linux-arm64", "linux-x86_64")


def stage(tag: str, assets: Path, site: Path) -> None:
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+", tag):
        raise ValueError("Expected a stable vX.Y.Z tag")

    script = Path(__file__).with_name("install.sh.in").read_text().replace("@TAG@", tag)
    checksums = []
    hashes = {}
    for platform in PLATFORMS:
        name = f"springkit-{platform}"
        binary = (assets / name).read_bytes()
        if not binary:
            raise ValueError(f"Empty binary: {name}")
        digest = hashlib.sha256(binary).hexdigest()
        checksums.append(f"{digest}  {name}\n")
        hashes[platform] = digest
        key = platform.upper().replace("-", "_")
        script = script.replace(f"@SHA_{key}@", digest)

    if (assets / "SHA256SUMS").read_bytes() != "".join(checksums).encode():
        raise ValueError("Release checksums do not match the downloaded binaries")
    if (assets / "install.sh").read_bytes() != script.encode():
        raise ValueError("Installer does not match the release tag, template and checksums")

    site.mkdir(parents=True, exist_ok=True)
    (site / "update.json").write_text(json.dumps({"version": tag[1:], "sha256": hashes}))
    candidate = site / "index.tmp"
    candidate.write_text(script)
    candidate.replace(site / "index.html")


if __name__ == "__main__":
    stage(sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]))
