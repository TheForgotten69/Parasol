#!/usr/bin/env python3
"""Adds to checksums.json the downloads whose own project gives no checksum: checksums.py <checksums.json>.

ReShade's installers, files GitHub took before it kept checksums, and RenoDX add-ons that are on their
project's page alone. All but those of a page are at an address that names one version, so a checksum
once written is never changed: a file that changes later is refused.
The DLSS files and dgVoodoo that RHI lists are here too, by GitHub's own checksums: GitHub answers an
address without a token 60 times an hour, and each of these would take one.
GITHUB_TOKEN is used where it is set."""
import concurrent.futures
import hashlib
import json
import os
import pathlib
import re
import sys
import urllib.error
import urllib.request

RAW = "https://raw.githubusercontent.com"
LISTS = f"{RAW}/RankFTW/rhi-repo/main/database"
RESHADE = "https://reshade.me"
RELEASE = re.compile(r"https://github\.com/([^/]+/[^/]+)/releases/(?:download/([^/]+)|(latest)/download)/([^/\"\s]+)")


PAGE = re.compile(r"https://([^./\"]+)\.github\.io/([^/\"]+)/([^/\"\s]+\.addon(?:32|64))")


def read(url):
    headers = {"User-Agent": "Parasol"}
    if url.startswith("https://api.github.com/") and os.environ.get("GITHUB_TOKEN"):
        headers["Authorization"] = f"Bearer {os.environ['GITHUB_TOKEN']}"
    if url.startswith(RESHADE):
        headers["Referer"] = f"{RESHADE}/"
    with urllib.request.urlopen(urllib.request.Request(url, headers=headers), timeout=60) as answer:
        return answer.read()


def installers(manifest):
    page = read(f"{RESHADE}/").decode()
    newest = re.search(r"/downloads/ReShade_Setup_([\d.]+)_Addon\.exe", page)
    if not newest:
        sys.exit("reshade.me names no version with add-on support")
    versions = {newest[1], *manifest["legacyReShadeAvailable"], *manifest["legacyReShadeVersions"].values()}
    return {f"{RESHADE}/downloads/ReShade_Setup_{version}_Addon.exe" for version in versions}


def assets_of(repository, tag):
    try:
        return json.loads(read(f"https://api.github.com/repos/{repository}/releases/{tag}"))["assets"]
    except urllib.error.HTTPError as problem:
        if problem.code == 404:
            return []
        raise


def sum_of(url):
    """None for an address that gives no file now: one dead link holds up no other."""
    try:
        return hashlib.sha256(read(url)).hexdigest()
    except OSError as problem:
        print(f"{url}: {problem}", file=sys.stderr)
        return None


def named(place):
    repository, tag, names = place
    return [asset for asset in assets_of(repository, tag) if asset["name"] in names]


def on_page_alone(place):
    owner, project, names = place
    released = {asset["name"] for asset in assets_of(f"{owner}/{project}", "tags/snapshot") if asset.get("digest")}
    return {f"https://{owner}.github.io/{project}/{name}" for name in names - released}


def grouped(found):
    places = {}
    for *place, name in found:
        places.setdefault(tuple(place), set()).add(name)
    return [(*place, names) for place, names in places.items()]


def main(target):
    known = json.loads(target.read_text()) if target.exists() else {}
    manifest = read(f"{RAW}/RankFTW/RHI/main/manifest-v2.json").decode()
    addons = manifest + read(f"{RAW}/crosire/reshade-shaders/list/Addons.ini").decode()
    mods = manifest + read(f"{LISTS}/RenoDXdb.json").decode()
    fixed = read(f"{RAW}/RankFTW/RHI/main/dlss_manifest.json").decode()
    fixed += json.dumps(json.loads(manifest)["dgVoodooVersions"])
    fixed = {(one[1], f"tags/{one[2]}", one[4]) for one in RELEASE.finditer(fixed) if one[0] not in known}
    releases = {(at, latest or f"tags/{tag}", name) for at, tag, latest, name in RELEASE.findall(addons)}
    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        wanted = installers(json.loads(manifest))
        for assets in pool.map(named, grouped(sorted(releases))):
            wanted |= {asset["browser_download_url"] for asset in assets if not asset.get("digest")}
        pages = set().union(*pool.map(on_page_alone, grouped(sorted(set(PAGE.findall(mods))))))
        told = {}
        for assets in pool.map(named, grouped(sorted(fixed))):
            digests = {asset["browser_download_url"]: asset.get("digest") for asset in assets}
            told |= {url: digest.removeprefix("sha256:") for url, digest in digests.items() if digest}
        # A page's file changes under its address, and one that is in a release since has its
        # checksum there: an old one here would refuse it.
        known = {url: one for url, one in known.items() if url in pages or not PAGE.fullmatch(url)}
        new = sorted((wanted - known.keys()) | pages)
        sums = {url: one for url, one in zip(new, pool.map(sum_of, new)) if one}
    changed = sum(known.get(url) != one for url, one in sums.items())
    known.update(sums)
    known.update(told)
    target.write_text(json.dumps(known, indent=1, sort_keys=True) + "\n")
    print(f"{changed + len(told)} new or changed, {len(known)} in all")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]))
