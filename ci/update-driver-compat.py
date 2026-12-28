#!/usr/bin/env python3
"""Regenerate resources/driver-compat.json from upstream sources (SPEC §2).

kanata and the Karabiner driver work together only when both speak the same
client protocol. Both sides publish that number:

  kanata tag -> Cargo.lock -> karabiner-driverkit crate -> bundled version.json
  driver tag -> version.json

Existing entries are kept (a release tag does not change), so a normal run only
fetches new releases. Anything unexpected is an error: this script never guesses
and writes nothing unless every new release resolves.

Needs the GitHub CLI (`gh`), authenticated. Usage:
  ci/update-driver-compat.py           # add new releases
  ci/update-driver-compat.py --all     # rebuild every entry from upstream
"""

import hashlib
import io
import json
import re
import subprocess
import sys
import tarfile
import tomllib
import urllib.request
from concurrent.futures import ThreadPoolExecutor
from functools import lru_cache
from pathlib import Path

TABLE = Path(__file__).resolve().parent.parent / "resources" / "driver-compat.json"
SCHEMA = 1
KANATA_REPO = "jtroo/kanata"
DRIVER_REPO = "pqrs-org/Karabiner-DriverKit-VirtualHIDDevice"
CRATE = "karabiner-driverkit"
REGISTRY = "registry+https://github.com/rust-lang/crates.io-index"
# Oldest releases covered: KANATA_VERSION_FLOOR in kanatad, and the first
# driver whose version.json we rely on.
KANATA_FLOOR = (1, 7, 0)
DRIVER_FLOOR = (3, 0, 0)


def gh(*args):
    return subprocess.run(
        ["gh", "api", *args], check=True, capture_output=True, text=True, timeout=60
    ).stdout


def key(version):
    return tuple(int(part) for part in version.split("."))


def releases(repo, floor):
    tags = gh(
        "--paginate",
        f"repos/{repo}/releases?per_page=100",
        "--jq",
        ".[] | select(.draft or .prerelease | not) | .tag_name",
    ).split()
    versions = [t[1:] for t in tags if re.fullmatch(r"v\d+\.\d+\.\d+", t)]
    found = [v for v in versions if key(v) >= floor]
    if not found:
        raise ValueError(f"{repo}: no releases found")
    return found


def raw_file(repo, version, path):
    return gh(
        f"repos/{repo}/contents/{path}?ref=v{version}",
        "-H",
        "Accept: application/vnd.github.raw",
    )


def protocol_of(version_json, where):
    protocol = version_json["client_protocol_version"]
    if type(protocol) is not int or protocol < 1:
        raise ValueError(f"{where}: unexpected client_protocol_version {protocol!r}")
    return protocol


@lru_cache(maxsize=None)
def crate_version_json(version, checksum):
    url = f"https://static.crates.io/crates/{CRATE}/{CRATE}-{version}.crate"
    request = urllib.request.Request(url, headers={"User-Agent": "driver-compat-updater"})
    with urllib.request.urlopen(request, timeout=30) as response:
        data = response.read()
    if hashlib.sha256(data).hexdigest() != checksum:
        raise ValueError(f"{CRATE} {version}: checksum differs from kanata's Cargo.lock")
    member = f"{CRATE}-{version}/c_src/Karabiner-DriverKit-VirtualHIDDevice/version.json"
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as archive:
        return json.load(archive.extractfile(member))


def kanata_entry(version):
    lock = tomllib.loads(raw_file(KANATA_REPO, version, "Cargo.lock"))
    packages = [p for p in lock["package"] if p["name"] == CRATE]
    if len(packages) != 1 or packages[0].get("source") != REGISTRY:
        raise ValueError(f"kanata {version}: expected one crates.io {CRATE} package")
    bundled = crate_version_json(packages[0]["version"], packages[0]["checksum"])
    driver = bundled["package_version"]
    key(driver)
    return {"protocol": protocol_of(bundled, f"kanata {version}"), "driver": driver}


def driver_entry(version):
    data = json.loads(raw_file(DRIVER_REPO, version, "version.json"))
    if data["package_version"] != version:
        raise ValueError(f"driver {version}: version.json names {data['package_version']}")
    return protocol_of(data, f"driver {version}")


def merged(existing, versions, resolve, pool):
    missing = [v for v in versions if v not in existing]
    entries = {**existing, **dict(zip(missing, pool.map(resolve, missing)))}
    return dict(sorted(entries.items(), key=lambda item: key(item[0])))


def main():
    old = {"kanata": {}, "driver": {}}
    if TABLE.exists() and "--all" not in sys.argv[1:]:
        old = json.loads(TABLE.read_text())
    with ThreadPoolExecutor(8) as pool:
        table = {
            "schema": SCHEMA,
            "kanata": merged(
                old["kanata"], releases(KANATA_REPO, KANATA_FLOOR), kanata_entry, pool
            ),
            "driver": merged(
                old["driver"], releases(DRIVER_REPO, DRIVER_FLOOR), driver_entry, pool
            ),
        }
    for version, entry in table["kanata"].items():
        if table["driver"].get(entry["driver"]) != entry["protocol"]:
            raise ValueError(f"kanata {version}: driver {entry['driver']} disagrees on protocol")
    TABLE.write_text(json.dumps(table, indent=2) + "\n")
    print(f"{len(table['kanata'])} kanata and {len(table['driver'])} driver releases")


if __name__ == "__main__":
    main()
