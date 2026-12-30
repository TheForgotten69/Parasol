#!/usr/bin/env python3
"""Writes RHI's shader packs, which are C# source, as the JSON Parasol reads.

    tools/rhi_packs.py ShaderPackService.cs packs.json

Exits with an error, and writes nothing, when the source no longer has the form it knows."""
import json
import re
import sys

KINDS = {"GhRelease": "release", "DirectUrl": "file"}
FEWEST = 50
STRING = r'"((?:[^"\\]|\\.)*)"'
FIELD = re.compile(
    r"\b(?P<name>[A-Z]\w*)\s*:\s*"
    rf"(?:(?P<text>{STRING})|(?P<list>new\[\]\s*\{{[^}}]*\}})|(?P<word>[\w.]+))"
)


def fail(why):
    sys.exit(f"RHI's shader packs could not be read: {why}")


def text(literal):
    return json.loads(f'"{literal}"')


def packs(source):
    start = source.find("DefaultPacks")
    end = source.find("\n    };", start)
    if start < 0 or end < 0:
        fail("DefaultPacks is not where it was")
    # A comment may follow a value; an address holds `//` too, but never after a space.
    body = re.sub(r"\s//.*", "", source[start:end])
    entries = re.split(r"\n\s+new(?: ShaderPack)?\(", body)[1:]
    if len(entries) != len(re.findall(r"\bId\s*:", body)):
        fail("an entry is written another way")
    return [pack(entry) for entry in entries]


def pack(entry):
    found = {}
    for field in FIELD.finditer(entry):
        if field["text"] is not None:
            value = text(field["text"][1:-1])
        elif field["list"]:
            value = [text(one) for one in re.findall(STRING, field["list"])]
        else:
            value = field["word"].rsplit(".", 1)[-1]
        found.setdefault(field["name"], value)
    for needed in ("Id", "DisplayName", "Kind", "Url"):
        if needed not in found:
            fail(f"{found.get('Id', entry[:60])!r} has no {needed}")
    if found["Kind"] not in KINDS:
        fail(f"{found['Id']} is of the unknown kind {found['Kind']}")
    if not re.fullmatch(r"\w+", found["Id"]):
        fail(f"{found['Id']!r} cannot name a folder")
    if found["Url"] and not found["Url"].startswith("https://"):
        fail(f"{found['Id']} has the address {found['Url']!r}")
    out = {
        "id": found["Id"],
        "name": found["DisplayName"],
        "kind": KINDS[found["Kind"]],
        "url": found["Url"],
        "asset": found.get("AssetExt"),
        "about": found.get("Description"),
        "category": found.get("Category"),
        "requires": found.get("Requires"),
        "default": found.get("IsMinimum") == "true" or None,
    }
    return {key: value for key, value in out.items() if value is not None}


def main():
    _, source, target = sys.argv
    with open(source, encoding="utf-8-sig") as file:
        found = [pack for pack in packs(file.read()) if pack["url"]]
    ids = {pack["id"] for pack in found}
    if len(found) < FEWEST or len(ids) != len(found):
        fail(f"{len(found)} packs with {len(ids)} names")
    for one in found:
        if missing := set(one.get("requires", [])) - ids:
            fail(f"{one['id']} requires {missing}, which is not there")
    if not any(pack.get("default") for pack in found):
        fail("none is chosen by default")
    with open(target, "w", encoding="utf-8") as file:
        json.dump({"packs": found}, file, indent=1, ensure_ascii=False)
        file.write("\n")
    print(f"{len(found)} packs")


if __name__ == "__main__":
    main()
