#!/usr/bin/env python3
"""Links the programs of the app so that what all of them share is in one library instead of in each of them.

SwiftPM has compiled everything before this runs. It would make such a library only of another package, and need it for
every test as well.
"""

from __future__ import annotations

import argparse
import json
import subprocess
import sys
from pathlib import Path

LIBRARY = "libScreenshotKit.dylib"
SHARED = ("ScreenshotKit", "ScreenshotCore")
CORE = "screenshot_core"


def run(*command: object) -> str:
    result = subprocess.run([str(part) for part in command], capture_output=True, text=True)
    if result.returncode != 0:
        sys.exit(f"error: {command[0]} failed.\n{result.stderr.strip()}")
    return result.stdout


class Build:
    """What SwiftPM has left behind, for one processor."""

    def __init__(self, scratch: Path, products: Path, sources: dict[str, set[str]], arch: str):
        self.scratch, self.products, self.sources, self.arch = scratch, products, sources, arch

    def objects(self, target: str) -> list[Path]:
        merged = self.products / f"{target}.o"
        if merged.is_file():
            return [merged]
        # Each generation of SwiftPM has names of its own for these folders.
        folders = [
            folder
            for pattern in (f"**/Release/{target}*.build/Objects-normal/{self.arch}", f"{self.arch}-*/release/{target}.build")
            for folder in self.scratch.glob(pattern)
            if folder.is_dir() and (folder.name == f"{target}.build" or folder.parents[1].name.split("-")[0] in (target, f"{target}.build"))
        ]
        # What was compiled from a file that is gone by now is still there.
        found = max(([file for file in sorted(folder.glob("*.o")) if self.is_current(file, target)] for folder in folders), key=len, default=[])
        if not found:
            sys.exit(f"error: Nothing was compiled for {target} ({self.arch}) in {self.scratch}.")
        return found

    def is_current(self, file: Path, target: str) -> bool:
        """`Door.o` or `Door.swift.o` for `Door.swift`."""
        return file.name.removesuffix(".o").removesuffix(".swift") in self.sources[target]

    def symbols(self, files: list[Path], *options: str) -> set[str]:
        lines = run("xcrun", "nm", "-arch", self.arch, *options, *files).splitlines()
        return {line.split()[-1] for line in lines if line.strip() and not line.endswith(":")}


def parts(targets: dict[str, dict], program: str) -> list[str]:
    """All targets that a program consists of, except for what is shared."""
    found: list[str] = []
    waiting = [program]
    while waiting:
        name = waiting.pop(0)
        if name in found or name in SHARED or targets.get(name, {}).get("type") not in ("regular", "executable"):
            continue
        found.append(name)
        waiting += [part["byName"][0] for part in targets[name]["dependencies"] if "byName" in part]
    return found


def shares(targets: dict[str, dict], program: str) -> bool:
    """Whether a program needs anything of what the others have in common."""
    return any(part.get("byName", [None])[0] in SHARED for name in parts(targets, program) for part in targets[name]["dependencies"])


def own_flags(target: dict) -> list[str]:
    """What the package wants the linker to do for a program."""
    settings = [setting["kind"] for setting in target.get("settings", []) if setting["tool"] == "linker"]
    return [word for kind in settings for word in kind.get("unsafeFlags", {}).get("_0", [])]


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--package", type=Path, required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    parser.add_argument("--products", type=Path, required=True, help="where SwiftPM has put the programs")
    parser.add_argument("--core", type=Path, required=True, help="the folder of the library of the core")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--minimum", required=True, help="the oldest macOS")
    parser.add_argument("--arch", action="append", required=True)
    parser.add_argument("programs", nargs="+")
    options = parser.parse_args()

    description = json.loads(run("swift", "package", "--package-path", options.package, "dump-package"))
    targets = {target["name"]: target for target in description["targets"]}
    sources = {
        name: {file.stem for file in (options.package / target.get("path", f"Sources/{name}")).rglob("*.swift")} for name, target in targets.items()
    }
    slices: dict[str, list[Path]] = {name: [] for name in (LIBRARY, *options.programs)}
    for arch in options.arch:
        build = Build(options.scratch, options.products, sources, arch)
        folder = options.output / arch
        folder.mkdir(parents=True, exist_ok=True)
        programs = {name: [file for part in parts(targets, name) for file in build.objects(part)] for name in options.programs}
        shared = [file for name in SHARED for file in build.objects(name)]

        # Only what somebody needs is visible, so the linker leaves out the rest.
        wanted = build.symbols(sorted({file for files in programs.values() for file in files}), "-u")
        exports = folder / "exports"
        exports.write_text("".join(f"{name}\n" for name in sorted(wanted & build.symbols(shared, "-gU"))))
        plain = [
            "xcrun", "swiftc", "-target", f"{arch}-apple-macos{options.minimum}",
            *(word for flag in ("-dead_strip", "-no_warn_duplicate_libraries") for word in ("-Xlinker", flag)),
        ]
        common = [*plain, "-L", options.core, f"-l{CORE}"]
        library = folder / LIBRARY
        run(
            *common, "-emit-library", *shared, "-Xlinker", "-exported_symbols_list", "-Xlinker", exports, "-Xlinker", "-install_name",
            "-Xlinker", f"@rpath/{LIBRARY}", "-o", library)
        slices[LIBRARY].append(library)
        for name, files in programs.items():
            # Some generations of SwiftPM give the beginning of a program a name of its own, so that tests can call it.
            begins = f"_{name}_main" in build.symbols(files, "-gU")
            entry = [word for flag in (("-alias", f"_{name}_main", "_main") if begins else ()) for word in ("-Xlinker", flag)]
            if shares(targets, name):
                # Nobody looks for symbols in a program.
                hidden = ("-Xlinker", "-exported_symbols_list", "-Xlinker", "/dev/null")
                run(*common, *files, "-L", folder, "-lScreenshotKit", *entry, *hidden, "-o", folder / name)
            else:
                run(*plain, *files, *entry, *own_flags(targets[name]), "-o", folder / name)
            slices[name].append(folder / name)
    for name, files in slices.items():
        run("xcrun", "lipo", "-create", *files, "-output", options.output / name)


if __name__ == "__main__":
    main()
