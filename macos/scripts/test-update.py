#!/usr/bin/env python3
"""Updates a small stand-in for Screenshot.app with the real updater, from a feed on this Mac.

Every case runs in a folder of its own. Installed apps are never touched: the updater and this script tell processes
apart by the path of their app. Needs a session with a desktop, because the apps are opened and quit for real.
"""

from __future__ import annotations

import argparse
import contextlib
import hashlib
import http.server
import json
import os
import platform
import plistlib
import shutil
import signal
import subprocess
import sys
import tempfile
import threading
import time
import uuid
import zipfile
from dataclasses import dataclass
from pathlib import Path
from typing import Callable

SCRIPTS = Path(__file__).resolve().parent
MACOS = SCRIPTS.parent
BUNDLE_ID = "io.github.zoefix.screenshot"
REPOSITORY = "https://github.com/zoefix/screenshot"
ARCHIVE = "Screenshot-macOS.zip"
CHECKSUMS = "SHA256SUMS.txt"
LIBRARIES = ("libscreenshot_core.dylib", "libScreenshotKit.dylib")
INSTALLED_VERSION = "1.0.0"
REGISTER = (
    "/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
)


@dataclass
class Case:
    name: str
    # The reason the updater has to give, or None when the update has to work.
    failure: str | None = None
    # What the release says, and what its archive holds.
    offered: str = "1.1.0"
    packed: str = "1.1.0"
    change_app: Callable[[Path], None] = lambda app: None
    change_files: Callable[[Path], None] = lambda folder: None
    is_cut_short: bool = False
    is_read_only: bool = False
    is_busy: bool = False


def tamper(app: Path) -> None:
    (app / "Contents/Resources/notes.txt").write_text("changed after signing\n")


def write_outside(folder: Path) -> None:
    with zipfile.ZipFile(folder / ARCHIVE, "a") as archive:
        archive.writestr("Screenshot.app/../../outside.txt", "outside\n")
    write_checksums(folder)


def spoil_checksums(folder: Path) -> None:
    (folder / CHECKSUMS).write_text(f"{'0' * 64}  {ARCHIVE}\n")


CASES = [
    Case("update"),
    Case("wrong checksum", failure="checksum", change_files=spoil_checksums),
    Case("wrong version", failure="version", packed="1.2.0"),
    Case("downgrade", failure="version", offered="0.9.0", packed="0.9.0"),
    Case("tampered app", failure="signature", change_app=tamper),
    Case("file outside the app", failure="archive", change_files=write_outside),
    Case("interrupted download", failure="download", is_cut_short=True),
    Case("read-only folder", failure="notWritable", is_read_only=True),
    Case("app that does not quit", failure="unknown", is_busy=True),
]


class Failure(Exception):
    pass


def expect(condition: bool, message: str) -> None:
    if not condition:
        raise Failure(message)


def wait_for(condition: Callable[[], object], what: str, seconds: float = 60):
    deadline = time.monotonic() + seconds
    while time.monotonic() < deadline:
        if result := condition():
            return result
        time.sleep(0.05)
    raise Failure(f"waited {seconds:.0f} seconds for {what}")


def run(*command: object) -> str:
    result = subprocess.run([str(word) for word in command], capture_output=True, text=True)
    if result.returncode:
        raise Failure(f"{command[0]} ended with {result.returncode}: {result.stderr.strip() or result.stdout.strip()}")
    return result.stdout


# Building


def build_updater() -> Path:
    if not (MACOS / ".core/lib").is_dir():
        subprocess.run([SCRIPTS / "build-core.sh", "--host-only"], check=True)
    command = ["swift", "build", "--package-path", str(MACOS), "--product", "ScreenshotUpdater"]
    subprocess.run(command, check=True)
    return Path(run(*command, "--show-bin-path").splitlines()[-1]) / "ScreenshotUpdater"


def build_fixture(folder: Path) -> Path:
    source, program = SCRIPTS / "update-fixture.swift", folder / "Fixture"
    target = f"{platform.machine()}-apple-macos26.0"
    run("xcrun", "swiftc", "-swift-version", "6", "-parse-as-library", "-target", target, source, "-o", program)
    return program


def make_app(app: Path, version: str, programs: tuple[Path, Path], log_folder: Path, **wishes: str) -> None:
    fixture, updater = programs
    studio = app / "Contents/Helpers/Screenshot Studio.app"
    for bundle, identifier in ((app, BUNDLE_ID), (studio, BUNDLE_ID + ".studio")):
        (bundle / "Contents/MacOS").mkdir(parents=True)
        (bundle / "Contents/Resources").mkdir()
        (bundle / "Contents/Resources/notes.txt").write_text(f"{version}\n")
        shutil.copy2(fixture, bundle / "Contents/MacOS/Screenshot")
        information = {
            "CFBundleExecutable": "Screenshot",
            "CFBundleIdentifier": identifier,
            "CFBundleName": "Screenshot Update Test",
            "CFBundlePackageType": "APPL",
            "CFBundleShortVersionString": version,
            "CFBundleVersion": version,
            "FixtureFolder": str(log_folder),
            "LSMinimumSystemVersion": "26.0",
            "LSUIElement": True,
        }
        if bundle == app:
            information.update(wishes)
        (bundle / "Contents/Info.plist").write_bytes(plistlib.dumps(information))
    helper = app / "Contents/Helpers/screenshot-updater"
    shutil.copy2(updater, helper)
    parts = [helper, studio, app]
    for library in (updater.parent.parent / "Frameworks" / name for name in LIBRARIES):
        if library.is_file():
            (app / "Contents/Frameworks").mkdir(exist_ok=True)
            parts.insert(0, Path(shutil.copy2(library, app / "Contents/Frameworks")))
    for code in parts:
        # Without a certificate the hardened runtime would refuse the library.
        run("codesign", "--sign", "-", "--force", code)


# Serving


def write_checksums(folder: Path) -> None:
    digest = hashlib.sha256((folder / ARCHIVE).read_bytes()).hexdigest()
    (folder / CHECKSUMS).write_text(f"{digest}  {ARCHIVE}\n")


@contextlib.contextmanager
def serve(folder: Path, is_cut_short: bool):
    class Handler(http.server.SimpleHTTPRequestHandler):
        def __init__(self, *arguments, **options):
            super().__init__(*arguments, directory=str(folder), **options)

        def log_message(self, *arguments):
            pass

        def do_GET(self):
            if not is_cut_short or self.path != "/" + ARCHIVE:
                super().do_GET()
                return
            content = (folder / ARCHIVE).read_bytes()
            self.send_response(200)
            self.send_header("Content-Length", str(len(content)))
            self.end_headers()
            self.wfile.write(content[: len(content) // 2])
            self.close_connection = True

    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Handler)
    server.daemon_threads = True
    threading.Thread(target=server.serve_forever, daemon=True).start()
    try:
        yield f"http://127.0.0.1:{server.server_address[1]}"
    finally:
        server.shutdown()
        server.server_close()


def describe_release(files: Path, address: str, version: str) -> dict:
    """Writes the feed as GitHub would and returns what the updater has to make of it."""
    sizes = {name: (files / name).stat().st_size for name in (ARCHIVE, CHECKSUMS)}
    downloads = f"{REPOSITORY}/releases/download/v{version}"
    feed = {
        "tag_name": f"v{version}",
        "name": f"Screenshot {version}",
        "body": "- Tested",
        "html_url": f"{REPOSITORY}/releases/tag/v{version}",
        "published_at": "2027-01-15T08:00:00Z",
        "draft": False,
        "prerelease": False,
        "assets": [
            {"name": name, "size": size, "browser_download_url": f"{downloads}/{name}"} for name, size in sizes.items()
        ],
    }
    (files / "latest.json").write_text(json.dumps(feed))
    return {
        "version": version,
        "title": feed["name"],
        "notes": feed["body"],
        "page": feed["html_url"],
        "archive": f"{address}/{ARCHIVE}",
        "archiveSize": sizes[ARCHIVE],
        "checksums": f"{address}/{CHECKSUMS}",
    }


# Watching


def lines(path: Path) -> list[dict]:
    text = path.read_text() if path.exists() else ""
    # The last line may still be on its way.
    return [json.loads(line) for line in text.split("\n")[:-1]]


def is_running(process: int) -> bool:
    try:
        os.kill(process, 0)
        return True
    except ProcessLookupError:
        return False


def version_of(app: Path) -> str:
    return plistlib.loads((app / "Contents/Info.plist").read_bytes())["CFBundleShortVersionString"]


def workspaces(folder: Path) -> set[Path]:
    """The updater's temporary folders. The system chooses where they are, depending on the volume."""
    volume = folder
    while not volume.is_mount():
        volume = volume.parent
    places = [
        Path(run("getconf", "DARWIN_USER_TEMP_DIR").strip()), Path(tempfile.gettempdir()),
        volume / f".TemporaryItems/folders.{os.getuid()}",
    ]
    return {path for place in places for path in place.glob("TemporaryItems/NSIRD_screenshot-updater_*")}


def open_app(app: Path, log: Path) -> dict:
    before = len(lines(log))

    def opened():
        # Refused for a moment after an earlier case, until the system has noticed that its app is gone.
        return subprocess.run(["open", "-n", "-g", str(app)], capture_output=True).returncode == 0

    def started():
        return next((entry for entry in lines(log)[before:] if entry["what"] == "started"), None)

    wait_for(opened, f"the system to open {app.name}", seconds=10)
    return wait_for(started, f"{app.name} to start")


def quit_fixtures(root: Path) -> None:
    """Ends whatever still runs from the folder of this test, and nothing else."""
    for line in run("ps", "-axo", "pid=,comm=").splitlines():
        process, _, program = line.strip().partition(" ")
        if program.strip().startswith(f"{root}/"):
            with contextlib.suppress(ProcessLookupError):
                os.kill(int(process), signal.SIGKILL)


# Testing


def run_case(case: Case, root: Path, programs: tuple[Path, Path]) -> None:
    folder = root / case.name.replace(" ", "-")
    installed, new, files = folder / "installed/Screenshot.app", folder / "new/Screenshot.app", folder / "files"
    files.mkdir(parents=True)
    log = folder / "log.jsonl"

    make_app(new, case.packed, programs, folder)
    case.change_app(new)
    run("ditto", "-c", "-k", "--norsrc", "--noextattr", "--noacl", "--keepParent", new, files / ARCHIVE)
    write_checksums(files)
    case.change_files(files)

    with serve(files, case.is_cut_short) as address:
        release = describe_release(files, address, case.offered)
        make_app(
            installed, INSTALLED_VERSION, programs, folder, FixtureFeed=f"{address}/latest.json",
            FixtureRelease=json.dumps(release), FixtureIsBusy="yes" if case.is_busy else "")
        check_feed(installed, f"{address}/latest.json", release)
        before = workspaces(folder)
        if case.is_read_only:
            installed.parent.chmod(0o555)
        try:
            if case.failure:
                expect_failure(case, installed, folder, open_app(installed, log))
            else:
                studio = open_app(installed / "Contents/Helpers/Screenshot Studio.app", log)
                expect_update(case, installed, folder, open_app(installed, log), studio)
            wait_for(lambda: workspaces(folder) <= before, "the updater to clean up", seconds=10)
        finally:
            installed.parent.chmod(0o755)


def check_feed(installed: Path, feed: str, release: dict) -> None:
    helper = installed / "Contents/Helpers/screenshot-updater"
    environment = {**os.environ, "SCREENSHOT_UPDATE_FEED": feed}
    result = subprocess.run([helper, "check"], capture_output=True, text=True, env=environment, timeout=60)
    events = [json.loads(line) for line in result.stdout.splitlines()]
    answer = "available" if release["version"] > INSTALLED_VERSION else "upToDate"
    expect([next(iter(event)) for event in events] == ["checking", answer], f"looking for updates gave {events}")
    if answer == "available":
        found = events[-1][answer]["_0"]
        expect({key: found.get(key) for key in release} == release, f"found another release: {found}")


def expect_update(case: Case, installed: Path, folder: Path, old: dict, studio: dict) -> None:
    log = folder / "log.jsonl"

    def successor():
        entries = [entry for entry in lines(log) if entry["what"] == "started" and entry["version"] == case.offered]
        return next(iter(entries), None)

    def explanation() -> str:
        return f"the new version; the updater said {lines(folder / 'events.jsonl')[-1:]}"

    try:
        started = wait_for(successor, "")
    except Failure as error:
        raise Failure(f"{error}{explanation()}") from None
    expect(started["bundle"] == BUNDLE_ID, "something else than the app was opened")
    expect(os.path.samefile(started["path"], installed), f"the new version was opened at {started['path']}")
    expect(version_of(installed) == case.offered, "the new version is not in place")
    run("codesign", "--verify", "--deep", "--strict", installed)
    for process in (old, studio):
        expect(not is_running(process["process"]), f"{process['bundle']} still runs")
        quits = [entry["process"] for entry in lines(log) if entry["what"] == "quit"]
        expect(process["process"] in quits, f"{process['bundle']} was not asked to quit")
    steps = [next(iter(event)) for event in lines(folder / "events.jsonl")]
    order = sorted(set(steps), key=steps.index)
    expect(order[:3] == ["downloading", "verifying", "installing"], f"the steps were {order}")


def expect_failure(case: Case, installed: Path, folder: Path, old: dict) -> None:
    log, events = folder / "log.jsonl", folder / "events.jsonl"
    ended = wait_for(lambda: [entry for entry in lines(log) if entry["what"] == "updater ended"], "the updater to end")
    expect(ended[0]["status"] != 0, "the updater did not report a failure in its exit status")
    last = wait_for(lambda: [event for event in lines(events) if "failed" in event], "an explanation", seconds=5)[-1]
    expect(last["failed"]["_0"] == case.failure, f"the reason was {last['failed']}")
    starts = [entry["process"] for entry in lines(log) if entry["what"] == "started"]
    expect(starts == [old["process"]] and is_running(old["process"]), "the old version did not simply keep running")
    expect(version_of(installed) == INSTALLED_VERSION, "the old version is not in place")
    run("codesign", "--verify", "--deep", "--strict", installed)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--updater", type=Path, help="the updater to test (default: build it from the sources)")
    parser.add_argument("--case", action="append", help="run only the case of this name")
    parser.add_argument("--output", type=Path, default=MACOS / ".build/update-test", help="where to work")
    options = parser.parse_args()
    cases = [case for case in CASES if not options.case or case.name in options.case]
    if not cases:
        parser.error("cases: " + ", ".join(case.name for case in CASES))

    root = options.output.resolve() / uuid.uuid4().hex[:8]
    root.mkdir(parents=True)
    failures = 0
    try:
        updater = options.updater.resolve() if options.updater else build_updater()
        programs = (build_fixture(root), updater)
        for case in cases:
            began = time.monotonic()
            try:
                run_case(case, root, programs)
                print(f"ok      {case.name} ({time.monotonic() - began:.1f} s)", flush=True)
            except (Failure, OSError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
                failures += 1
                print(f"FAILED  {case.name}: {error}", flush=True)
            finally:
                quit_fixtures(root)
    finally:
        for app in root.rglob("*.app"):
            # The system remembers every app it has opened, and these have the identifiers of the real ones.
            subprocess.run([REGISTER, "-u", str(app)], capture_output=True)
    if failures:
        print(f"{failures} of {len(cases)} cases failed; their files are in {root}", file=sys.stderr)
        return 1
    shutil.rmtree(root)
    return 0


if __name__ == "__main__":
    sys.exit(main())
