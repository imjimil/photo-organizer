"""Set TestFlight's "What to Test" for a just-uploaded Mac build from this version's CHANGELOG.md entry.

Usage: testflight_notes.py <bundle id> <build number> <version>
Env: APPLE_API_KEY, APPLE_API_ISSUER, and the key at ~/private_keys/AuthKey_<key>.p8 (as altool uses).
"""

import json
import os
import re
import sys
import time
import urllib.error
import urllib.request
from pathlib import Path

import jwt

API = "https://api.appstoreconnect.apple.com/v1"


def notes(version: str) -> str:
    entry, on = [], False
    for line in Path("CHANGELOG.md").read_text().splitlines():
        if line.startswith("## "):
            on = line == f"## {version}"
        elif on:
            entry.append(line)
    text = re.sub(r"\*\*(.+?)\*\*", r"\1", "\n".join(entry)).strip()  # TestFlight shows plain text
    if not text:
        sys.exit(f"CHANGELOG.md has no '## {version}' entry")
    return text[:4000]


def call(method: str, path: str, body: dict | None = None) -> dict:
    key = os.environ["APPLE_API_KEY"]
    token = jwt.encode(
        {"iss": os.environ["APPLE_API_ISSUER"], "iat": int(time.time()), "exp": int(time.time()) + 600, "aud": "appstoreconnect-v1"},
        (Path.home() / "private_keys" / f"AuthKey_{key}.p8").read_text(),
        algorithm="ES256",
        headers={"kid": key},
    )
    req = urllib.request.Request(API + path, method=method, data=json.dumps(body).encode() if body else None,
                                 headers={"Authorization": f"Bearer {token}", "Content-Type": "application/json"})
    with urllib.request.urlopen(req) as r:
        return json.loads(r.read() or b"{}")


def main() -> None:
    bundle, build_number, version = sys.argv[1:4]
    text = notes(version)
    app = call("GET", f"/apps?filter[bundleId]={bundle}")["data"][0]["id"]
    # The build shows up in the API a few minutes after upload.
    for _ in range(60):
        builds = call("GET", f"/builds?filter[app]={app}&filter[version]={build_number}&filter[preReleaseVersion.platform]=MAC_OS")["data"]
        if builds:
            break
        time.sleep(30)
    else:
        sys.exit(f"build {build_number} did not appear in App Store Connect within 30 minutes")
    build = builds[0]["id"]
    existing = call("GET", f"/builds/{build}/betaBuildLocalizations")["data"]
    mine = next((loc for loc in existing if loc["attributes"]["locale"] == "en-US"), None)
    if mine:
        call("PATCH", f"/betaBuildLocalizations/{mine['id']}",
             {"data": {"type": "betaBuildLocalizations", "id": mine["id"], "attributes": {"whatsNew": text}}})
    else:
        call("POST", "/betaBuildLocalizations",
             {"data": {"type": "betaBuildLocalizations", "attributes": {"locale": "en-US", "whatsNew": text},
                       "relationships": {"build": {"data": {"type": "builds", "id": build}}}}})
    print(f"What to Test set for build {build_number} ({version})")


if __name__ == "__main__":
    try:
        main()
    except urllib.error.HTTPError as e:
        sys.exit(f"App Store Connect: {e.code} {e.read().decode()[:500]}")
