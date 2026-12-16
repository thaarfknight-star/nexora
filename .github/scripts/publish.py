#!/usr/bin/env python3
"""Publish Nexora GitHub Release from dist-release/ and update the rolling update-feed release."""
import json
import os
import re
import sys
import urllib.error
import urllib.request
from datetime import datetime, timezone
from pathlib import Path

OWNER_REPO = os.environ.get("GITHUB_REPOSITORY", "thaarfknight-star/nexora")
TOKEN = os.environ.get("GH_TOKEN") or os.environ.get("GITHUB_TOKEN", "")
TAG = os.environ.get("TAG", "")
FEED_TAG = "update-feed"
REQUIRE_SIG = os.environ.get("REQUIRE_UPDATER_SIGNATURE", "0") == "1"
UA = "Nexora-Release-Publisher"

def gh_api(method, path, payload=None, content_type="application/json", raw_bytes=None):
    url = path if path.startswith("https://") else f"https://api.github.com{path}"
    data = raw_bytes if raw_bytes is not None else (json.dumps(payload).encode("utf-8") if payload is not None else None)
    req = urllib.request.Request(
        url,
        data=data,
        method=method,
        headers={
            "Authorization": f"Bearer {TOKEN}",
            "Accept": "application/vnd.github+json",
            "User-Agent": UA,
            "Content-Type": content_type,
        },
    )
    with urllib.request.urlopen(req, timeout=60) as r:
        body = r.read().decode("utf-8")
        return json.loads(body) if body else {}

def extract_notes(version: str) -> str:
    cl = Path("CHANGELOG.md")
    if not cl.exists():
        return f"Nexora v{version}"
    content = cl.read_text(encoding="utf-8")
    pattern = re.compile(r"^##\s+\[?v?([^\s\]-]+)[^\n]*\n(.*?)(?=^##\s+|\Z)", re.MULTILINE | re.DOTALL)
    for m in pattern.finditer(content):
        if m.group(1) == version:
            return m.group(2).strip()
    return f"Nexora v{version}"

def ensure_release(tag: str, name: str, body: str):
    rel = None
    try:
        rel = gh_api("GET", f"/repos/{OWNER_REPO}/releases/tags/{tag}")
    except urllib.error.HTTPError as e:
        if e.code != 404:
            raise
    if not rel:
        releases = gh_api("GET", f"/repos/{OWNER_REPO}/releases?per_page=100")
        rel = next((r for r in releases if r.get("tag_name") == tag), None)
    if not rel:
        return gh_api("POST", f"/repos/{OWNER_REPO}/releases", {
            "tag_name": tag,
            "name": name,
            "body": body,
            "draft": False,
            "prerelease": False,
        })
    return gh_api("PATCH", f"/repos/{OWNER_REPO}/releases/{rel['id']}", {
        "name": name,
        "body": body,
        "draft": False,
        "prerelease": False,
    })

def upload_asset(upload_base: str, existing_assets: list, name: str, data: bytes, content_type: str):
    for a in existing_assets:
        if a["name"] == name:
            gh_api("DELETE", f"/repos/{OWNER_REPO}/releases/assets/{a['id']}")
    return gh_api("POST", f"{upload_base}?name={name}", content_type=content_type, raw_bytes=data)

def main() -> int:
    if not TAG or not TOKEN:
        print("TAG and GH_TOKEN are required.", file=sys.stderr)
        return 1

    version = TAG.lstrip("v")
    dist = Path("dist-release")
    exe_files = sorted(dist.glob("Nexora-*-setup.exe"))
    if not exe_files:
        print("No Nexora-*-setup.exe found in dist-release/.", file=sys.stderr)
        return 1
    exe_path = exe_files[0]
    sig_path = Path(f"{exe_path}.sig")
    sha_path = Path(f"{exe_path}.sha256")

    signature = sig_path.read_text(encoding="utf-8").strip() if sig_path.exists() else ""
    sha256 = sha_path.read_text(encoding="utf-8").strip() if sha_path.exists() else ""
    if REQUIRE_SIG and not signature:
        print("ERROR: REQUIRE_UPDATER_SIGNATURE=1 but .sig file is missing!", file=sys.stderr)
        return 1

    notes = extract_notes(version)
    rel = ensure_release(TAG, f"Nexora {TAG}", notes)
    upload_base = rel["upload_url"].split("{")[0]
    assets = rel.get("assets", [])

    exe_up = upload_asset(upload_base, assets, exe_path.name, exe_path.read_bytes(), "application/octet-stream")
    if sig_path.exists():
        upload_asset(upload_base, assets, sig_path.name, sig_path.read_bytes(), "text/plain")
    if sha_path.exists():
        upload_asset(upload_base, assets, sha_path.name, sha_path.read_bytes(), "text/plain")

    now_iso = datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    feed = {
        "version": version,
        "notes": notes,
        "pub_date": now_iso,
        "platforms": {
            "windows-x86_64": {
                "signature": signature,
                "sha256": sha256,
                "url": exe_up["browser_download_url"],
            }
        },
    }
    feed_bytes = json.dumps(feed, indent=2, ensure_ascii=False).encode("utf-8")
    upload_asset(upload_base, assets, "latest.json", feed_bytes, "application/json")

    # Update rolling update-feed release
    feed_rel = ensure_release(FEED_TAG, "Nexora Update Feed", "Rolling signed update feed for Nexora.")
    feed_upload_base = feed_rel["upload_url"].split("{")[0]
    feed_assets = feed_rel.get("assets", [])
    upload_asset(feed_upload_base, feed_assets, "update-feed.json", feed_bytes, "application/json")
    upload_asset(feed_upload_base, feed_assets, "latest.json", feed_bytes, "application/json")

    print(f"Published Nexora {TAG} | asset={exe_path.name} ({exe_path.stat().st_size} bytes) | sig_len={len(signature)} | sha256={sha256}")
    return 0

if __name__ == "__main__":
    sys.exit(main())
