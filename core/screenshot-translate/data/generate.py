#!/usr/bin/env python3
"""Turns the dictionaries of OpenCC into the tables beside this file.

    python3 generate.py <folder with the sources of OpenCC>

README.md describes the tables.
"""

from __future__ import annotations

import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
LINE_LIMIT = 128


class Dictionaries:
    def __init__(self, sources: Path):
        folder = sources / "data" / "dictionary"
        if not folder.is_dir():
            sys.exit(f"There are no dictionaries in {folder}")
        self.folder = folder

    def entries(self, name: str) -> tuple[list[tuple[str, list[str]]], dict[str, str]]:
        """Keys with their values, and the values that OpenCC prefers when it reads the dictionary backwards."""
        entries, preferred = [], {}
        for line in (self.folder / f"{name}.txt").read_text(encoding="utf-8").splitlines():
            if line.startswith("# @reverse-prefer:"):
                words = line.partition(":")[2].split()
                preferred[words[0]] = words[-1]
            elif line.strip() and not line.startswith("#"):
                key, values = line.split("\t", 1)
                entries.append((key, values.split(" ")))
        return entries, preferred

    def forwards(self, name: str) -> dict[str, str]:
        return {key: values[0] for key, values in self.entries(name)[0]}

    def backwards(self, name: str) -> dict[str, str]:
        entries, preferred = self.entries(name)
        table: dict[str, str] = {}
        for key, values in entries:
            for value in values:
                table.setdefault(value, key)
        return table | preferred


def longest(table: dict[str, str], text: str) -> str:
    limit = min(len(text), max(map(len, table)))
    return next((text[:length] for length in range(limit, 0, -1) if text[:length] in table), "")


def simplify(text: str, phrases: dict[str, str], characters: dict[str, str]) -> str:
    result = ""
    while text:
        phrase = longest(phrases, text)
        result += phrases[phrase] if phrase else characters.get(text[0], text[0])
        text = text[len(phrase) or 1:]
    return result


def write(name: str, table: dict[str, str], characters: dict[str, str] | None = None) -> int:
    lines: list[str] = []
    for key, value in sorted(table.items()):
        if any(mark in key + value for mark in "\t\n =") or not key or not value:
            sys.exit(f"{name}: {key} does not fit into a table")
        one_by_one = "".join(characters.get(letter, letter) for letter in key) if characters is not None else None
        entry = key[1:] if value == one_by_one and len(key) > 1 else f"{key[1:]}={value}"
        longer = f"{lines[-1]} {entry}" if lines and lines[-1][0] == key[0] else ""
        if longer and len(longer.encode()) <= LINE_LIMIT:
            lines[-1] = longer
        else:
            lines.append(f"{key[0]}\t{entry}")
    data = ("\n".join(lines) + "\n").encode()
    (HERE / f"{name}.txt").write_bytes(data)
    return len(data)


def main() -> None:
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    source = Dictionaries(Path(sys.argv[1]))

    def characters(table: dict[str, str]) -> dict[str, str]:
        return {key: value for key, value in table.items() if key != value}

    st_characters = characters(source.forwards("STCharacters"))
    ts_characters = characters(source.forwards("TSCharacters"))
    tw_variants = characters(source.forwards("TWVariants"))
    tw_variants_back = characters(source.backwards("TWVariants"))
    ts_phrases = source.forwards("TSPhrases")

    # OpenCC finds the words of Taiwan and Hong Kong in simplified texts as well, unless they are very short.
    st_phrases: dict[str, str] = {}
    for name in ("HKPhrases", "TWPhrases"):
        for phrase in source.forwards(name):
            simplified = simplify(phrase, ts_phrases, ts_characters)
            if len(simplified) >= 3:
                st_phrases.setdefault(simplified, phrase)
    st_phrases |= source.forwards("STPhrases")

    size = write("STPhrases", st_phrases, st_characters)
    size += write("STCharacters", st_characters)
    size += write("TWPhrases", source.forwards("TWPhrases"), tw_variants)
    size += write("TWVariantsPhrases", source.forwards("TWVariantsPhrases"), tw_variants)
    size += write("TWVariants", tw_variants)
    size += write("TWPhrasesRev", source.forwards("TWPhrasesRev"), tw_variants_back)
    size += write("TWVariantsRevPhrases", source.forwards("TWVariantsRevPhrases"), tw_variants_back)
    size += write("TWVariantsRev", tw_variants_back)
    size += write("TSPhrases", ts_phrases, ts_characters)
    size += write("TSCharacters", ts_characters)
    print(f"{size:,} bytes")


if __name__ == "__main__":
    main()
