#!/usr/bin/env python3
"""Checks the texts of the app and writes them into an app bundle.

The texts live in spec/strings/*.json, the ones of the system's own dialogs in macos/Resources/InfoPlist.json, the names
of services for other apps in macos/Resources/ServicesMenu.json, and those that Shortcuts and Control Center show in
macos/Resources/Controls/Texts.json. Each key has a text for every language:
{ "action.copy": { "zh-Hant": "複製", "en": "Copy", … } }.
"""

from __future__ import annotations

import argparse
import json
import plistlib
import re
import sys
from collections import Counter
from pathlib import Path

import swift_texts

LANGUAGES = ("zh-Hant", "zh-Hans", "en", "ja")
# Written last. Until then --allow-missing shows another language instead.
FALLBACKS = {"zh-Hans": "zh-Hant", "ja": "en"}

ROOT = Path(__file__).resolve().parents[2]
TEXTS = ROOT / "spec" / "strings"
SYSTEM_TEXTS = ROOT / "macos" / "Resources" / "InfoPlist.json"
SERVICE_TEXTS = ROOT / "macos" / "Resources" / "ServicesMenu.json"
CONTROL_TEXTS = ROOT / "macos" / "Resources" / "Controls" / "Texts.json"
INFO_PLIST = ROOT / "macos" / "Resources" / "App" / "Info.plist"
SOURCES = ROOT / "macos" / "Sources"
CONTROLS = SOURCES / "Controls"

# `L` fills in %@ and %d, with a position where languages order them differently. Everything else stays as it is.
PLACEHOLDER = re.compile(r"%(?:([1-9])\$)?([@d])|%%|%")
TOKEN = re.compile(r"\{[a-z]+\}")
# `\(\.$kind)` in the source is `${kind}` in the table.
PARAMETER = re.compile(r"\\\(\\\.\$(\w+)\)")
START_OF_KEY = re.compile(r"[a-z][A-Za-z0-9]*\.[A-Za-z0-9.]*")


class Table:
    """Texts by key and language, with everything that is wrong with them."""

    def __init__(self, allow_missing: bool):
        self.allow_missing = allow_missing
        self.texts: dict[str, dict[str, str]] = {}
        self.origins: dict[str, str] = {}
        self.problems: list[str] = []

    def load(self, path: Path) -> None:
        name = str(path.relative_to(ROOT))

        def unique(pairs):
            for key, count in Counter(key for key, _ in pairs).items():
                if count > 1:
                    self.problems.append(f"{name}: {key} appears {count} times")
            return dict(pairs)

        try:
            entries = json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=unique)
        except ValueError as error:
            self.problems.append(f"{name}: {error}")
            return
        missing: dict[str, list[str]] = {}
        for key, texts in entries.items():
            if key in self.origins:
                self.problems.append(f"{name}: {key} is already in {self.origins[key]}")
                continue
            if not isinstance(texts, dict) or not all(isinstance(text, str) and text for text in texts.values()):
                self.problems.append(f"{name}: {key} needs a text for each language")
                continue
            self.origins[key] = name
            self.texts[key] = texts
            for language in sorted(set(texts) - set(LANGUAGES)):
                self.problems.append(f"{name}: {key} has the unknown language {language}")
            for language in LANGUAGES:
                if language not in texts and not (self.allow_missing and language in FALLBACKS):
                    missing.setdefault(language, []).append(key)
            self.compare_languages(name, key, texts)
        for language, keys in missing.items():
            self.problems.append(f"{name}: {language} is missing for {len(keys)} texts: {', '.join(keys)}")

    def compare_languages(self, name: str, key: str, texts: dict[str, str]) -> None:
        reference = texts.get("en") or next(iter(texts.values()), "")
        for language, text in texts.items():
            values = placeholders(text)
            if values is None:
                self.problems.append(f"{name}: {key} [{language}] numbers some placeholders but not all")
            elif values != placeholders(reference):
                self.problems.append(f"{name}: {key} [{language}] has other placeholders than en")
            if set(TOKEN.findall(text)) != set(TOKEN.findall(reference)):
                self.problems.append(f"{name}: {key} [{language}] has other {{tokens}} than en")

    def text(self, key: str, language: str) -> str:
        texts = self.texts[key]
        return texts.get(language) or texts[FALLBACKS[language]]


def placeholders(text: str) -> set[tuple[int, str]] | None:
    """Position and type of every value the text takes, or None when only some of them are numbered."""
    marks = [mark for mark in PLACEHOLDER.finditer(text) if mark.group(2)]
    numbered = [mark for mark in marks if mark.group(1)]
    if numbered and len(numbered) != len(marks):
        return None
    return {(int(mark.group(1) or index), mark.group(2)) for index, mark in enumerate(marks, 1)}


def check_usage(table: Table) -> None:
    """Compares the texts with the calls of `L` in the Swift sources."""
    used: set[str] = set()
    for path in sorted(SOURCES.rglob("*.swift")):
        if "Generated" in path.parts:
            continue
        tokens = swift_texts.Reader(path.read_text(encoding="utf-8")).tokens()
        for literal in swift_texts.literals(tokens):
            # Keys also travel through variables. A family such as "update.failed.\(reason)" uses all of its texts.
            if len(literal.pieces) == 1 or START_OF_KEY.fullmatch(literal.pieces[0]):
                used.update(matching(table, literal.pattern))
        for call in swift_texts.calls(tokens):
            for pattern in call.keys:
                keys = matching(table, pattern)
                used.update(keys)
                where = f"{path.relative_to(ROOT)}:{call.line}"
                if not keys:
                    table.problems.append(f"{where}: there is no text {readable(pattern)}")
                for key in keys:
                    check_values(table, where, key, call.argument_count)
    for key in sorted(set(table.texts) - used):
        table.problems.append(f"{table.origins[key]}: nobody uses {key}")


def check_values(table: Table, where: str, key: str, count: int) -> None:
    text = table.texts[key].get("en", "")
    expected = len(placeholders(text) or ())
    if expected != count:
        table.problems.append(f"{where}: {key} takes {expected} values, not {count}")
    marks = [mark.group() for mark in PLACEHOLDER.finditer(text) if not mark.group(2)]
    if count and "%" in marks:
        table.problems.append(f"{where}: {key} has a % that is neither %@ nor %d nor %%")
    if not count and "%%" in marks:
        table.problems.append(f"{where}: {key} takes no values, so its %% shows as two signs")


def matching(table: Table, pattern: str) -> list[str]:
    return [key for key in table.texts if re.fullmatch(pattern, key)]


def readable(pattern: str) -> str:
    return re.sub(r"\\(.)", r"\1", pattern.replace("[^.]+", "…").replace(".+", "…"))


def check_system_texts(table: Table) -> None:
    """The English texts are in Info.plist as well, for systems that speak none of our languages."""
    with INFO_PLIST.open("rb") as file:
        information = plistlib.load(file)
    for key, texts in table.texts.items():
        if information.get(key) != texts.get("en"):
            table.problems.append(f"{table.origins[key]}: {key} differs from {INFO_PLIST.relative_to(ROOT)}")


def check_service_texts(table: Table) -> None:
    """Other apps look the names up by the English ones in Info.plist."""
    with INFO_PLIST.open("rb") as file:
        services = plistlib.load(file).get("NSServices", [])
    names = {service["NSMenuItem"]["default"] for service in services}
    if names != set(table.texts) or any(texts.get("en") != key for key, texts in table.texts.items()):
        table.problems.append(f"{SERVICE_TEXTS.relative_to(ROOT)} differs from {INFO_PLIST.relative_to(ROOT)}")


def check_control_texts(table: Table) -> None:
    """The system looks these up by the English ones in the source."""
    source = PARAMETER.sub(r"${\1}", "".join(path.read_text(encoding="utf-8") for path in sorted(CONTROLS.glob("*.swift"))))
    for key, texts in table.texts.items():
        if texts.get("en") != key:
            table.problems.append(f"{table.origins[key]}: {key} has another English text")
        if f'"{key}"' not in source:
            table.problems.append(f"{table.origins[key]}: nobody uses {key}")


def write(table: Table, folder: Path, name: str) -> None:
    for language in LANGUAGES:
        target = folder / f"{language}.lproj"
        target.mkdir(parents=True, exist_ok=True)
        with (target / name).open("wb") as file:
            plistlib.dump({key: table.text(key, language) for key in table.texts}, file, fmt=plistlib.FMT_BINARY)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--check", action="store_true", help="compare languages, and texts with the Swift sources")
    parser.add_argument("--output", type=Path, metavar="FOLDER", help="write <language>.lproj/*.strings into FOLDER")
    parser.add_argument("--controls", type=Path, metavar="FOLDER", help="the same for the texts of the controls")
    parser.add_argument("--allow-missing", action="store_true", help="let zh-Hans and ja fall back to zh-Hant and en")
    options = parser.parse_args()
    if not options.check and not options.output and not options.controls:
        parser.error("nothing to do: pass --check, --output or --controls")

    texts, system_texts, service_texts, control_texts = tables = [Table(options.allow_missing) for _ in range(4)]
    for path in sorted(TEXTS.glob("*.json")):
        texts.load(path)
    system_texts.load(SYSTEM_TEXTS)
    service_texts.load(SERVICE_TEXTS)
    control_texts.load(CONTROL_TEXTS)
    if options.check:
        check_usage(texts)
        check_system_texts(system_texts)
        check_service_texts(service_texts)
        check_control_texts(control_texts)

    problems = [problem for table in tables for problem in table.problems]
    if problems:
        print("\n".join(problems), file=sys.stderr)
        return 1
    if options.output:
        write(texts, options.output, "Localizable.strings")
        write(system_texts, options.output, "InfoPlist.strings")
        write(service_texts, options.output, "ServicesMenu.strings")
    if options.controls:
        write(control_texts, options.controls, "Localizable.strings")
    count = sum(len(table.texts) for table in tables)
    print(f"{count} texts in {len(LANGUAGES)} languages")
    return 0


if __name__ == "__main__":
    sys.exit(main())
