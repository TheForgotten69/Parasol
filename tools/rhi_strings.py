#!/usr/bin/env python3
"""The translations of RHI's own words that Parasol says too: rhi_strings.py <RHI's Languages> <out>.

RHI is GPL-3.0, as Parasol is. Where RHI names itself, Parasol does. What Parasol says in other
words than RHI, with the same meaning, is in reworded.json. A translation in <out> that RHI does
not have stays for as long as Parasol says its text.
"""

import json
import pathlib
import re
import sys

SOURCES = ("crates/app/src", "crates/core/src")
LISTS = ("proton.json", "native-addons.json")
REWORDED = pathlib.Path(__file__).with_name("reworded.json")
LITERAL = re.compile(r'"((?:[^"\\]|\\.)*)"', re.S)
SHOWN = re.compile(r'\b(lf?)\(\s*"((?:[^"\\]|\\.)*)"', re.S)


def text_of(literal):
    literal = re.sub(r"\\\n\s*", "", literal)
    return literal.replace('\\"', '"').replace("\\n", "\n").replace("\\\\", "\\")


def renamed(text, old, new):
    return re.sub(rf"\b{old}\b", new, text)


def main(languages, out):
    said, shown = set(), set()
    for source in SOURCES:
        for path in sorted(pathlib.Path(source).rglob("*.rs")):
            code = path.read_text().split("\nmod tests {")[0]
            said.update(text_of(m) for m in LITERAL.findall(code))
            shown.update(text_of(m) for _, m in SHOWN.findall(code))
    for name in LISTS:
        told = json.loads(pathlib.Path("crates/core/assets/lists", name).read_text())
        for one in told if isinstance(told, list) else told["addons"]:
            shown.update(filter(None, (one["about"], one.get("group"))))
    said |= shown
    english = json.loads((languages / "en.json").read_text())
    known = {text: renamed(text, "Parasol", "RHI") for text in said}
    known.update((ours, theirs) for ours, theirs in json.loads(REWORDED.read_text()).items() if ours in said)
    known = {ours: theirs for ours, theirs in known.items() if theirs in english and len(ours) > 1}
    out.mkdir(parents=True, exist_ok=True)
    for path in sorted(languages.glob("*.json")):
        if path.stem == "en":
            continue
        words = json.loads(path.read_text())
        kept = json.loads((out / path.name).read_text()) if (out / path.name).exists() else {}
        ours = {text: other for text, other in kept.items() if text in said}
        ours |= {
            text: renamed(words[theirs], "RHI", "Parasol")
            for text, theirs in sorted(known.items())
            if words.get(theirs) and words[theirs] != theirs
        }
        body = json.dumps(ours, ensure_ascii=False, indent=0, sort_keys=True)
        (out / path.name).write_text(body + "\n")
        print(f"{path.stem}: {len(ours)}, without {len(shown - ours.keys())}")


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]))
