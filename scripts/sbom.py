"""Build a deterministic CycloneDX source inventory including test and optional packages."""
import base64
import json
from pathlib import Path
import re
import tomllib
from urllib.parse import quote

root = Path(__file__).resolve().parents[1]
packages = json.loads((root / "package-lock.json").read_bytes())["packages"]
crates = tomllib.loads((root / "Cargo.lock").read_text(encoding="utf8"))["package"]
components = {}


def add(ecosystem, name, version, algorithm, checksum):
    length = {"SHA-256": 64, "SHA-512": 128}[algorithm]
    if len(checksum) != length or not re.fullmatch("[0-9a-f]+", checksum):
        raise ValueError(f"Invalid digest for {name}")
    url = f"pkg:{ecosystem}/{quote(name)}@{quote(version, safe='')}"
    component = {
        "type": "library",
        "name": name,
        "version": version,
        "purl": url,
        "bom-ref": url,
        "hashes": [{"alg": algorithm, "content": checksum}],
    }
    if components.setdefault(url, component) != component:
        raise ValueError(f"Conflicting content for {url}")


for location, package in packages.items():
    if not location:
        continue
    name = package.get("name", location.rsplit("node_modules/", 1)[-1])
    alg, value = package["integrity"].split("-", 1)
    add("npm", name, package["version"], {"sha512": "SHA-512", "sha256": "SHA-256"}[alg],
        base64.b64decode(value, validate=True).hex())

app = packages[""]
for crate in crates:
    if crate["name"] == app["name"] and "source" not in crate:
        if crate["version"] != app["version"]:
            raise ValueError("Version mismatch")
        continue
    add("cargo", crate["name"], crate["version"], "SHA-256", crate["checksum"])

speech = json.loads((root / "scripts/speech.json").read_bytes())
for asset in speech["assets"]:
    add("generic", "tinyasr/" + asset["source"], speech["revision"], "SHA-256", asset["sha256"])

document = {
    "bomFormat": "CycloneDX",
    "specVersion": "1.6",
    "version": 1,
    "metadata": {
        "component": {"type": "application", "name": app["name"], "version": app["version"]}
    },
    "components": [components[key] for key in sorted(components)],
}
out = root / "output" / "relay.cdx.json"
out.parent.mkdir(exist_ok=True)
out.write_bytes((json.dumps(document, indent=2) + "\n").encode())
print(f"Inventoried {len(components)} unique locked dependencies")
