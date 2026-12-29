<div align="center">

<img src="assets/icon/icon-1024.png" width="128" alt="Screenshot icon">

# Screenshot

**Screenshots that look as if Apple had made them, from an app you never notice.**<br>
Native, open source, and 15 MB small while it waits.

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

[![Release](https://img.shields.io/github/v/release/zoefix/screenshot?style=flat-square)](https://github.com/zoefix/screenshot/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/zoefix/screenshot/ci.yml?branch=main&style=flat-square&label=tests)](https://github.com/zoefix/screenshot/actions/workflows/ci.yml)
![macOS 26 and later](https://img.shields.io/badge/macOS-26%2B-black?style=flat-square&logo=apple)
[![License: MIT](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

<img src="docs/images/select.webp" width="900" alt="Selecting a part of the screen: the rest is dimmed, tools float below the selection">

</div>

## Install

**macOS 26 or later**, Apple silicon and Intel. Paste into Terminal:

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh
```

The script downloads the latest release from GitHub, checks its SHA-256, Apple's notarization and the developer's signature, installs the app and opens it. Or download [Screenshot-macOS.zip](https://github.com/zoefix/screenshot/releases/latest), unpack it and move Screenshot to Applications.

<details>
<summary>Uninstall</summary>

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh -s -- --uninstall
```

Add `--purge` to remove settings and caches as well.
</details>

## Take a screenshot

Press <kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>. The screen freezes, including open menus and videos. Click a window, a card or a button to take exactly that, or drag to draw an area. <kbd>↩</kbd> copies it, ready to paste.

| Key | While you choose | Key | When the area is there |
| --- | --- | --- | --- |
| <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> | the next larger or smaller element | <kbd>↩</kbd> or <kbd>C</kbd> | copy |
| <kbd>C</kbd> | copy the color under the pointer | <kbd>S</kbd> | save |
| <kbd>↩</kbd> | the whole screen | <kbd>F</kbd> | change the style |
| <kbd>⇧</kbd>, <kbd>⌥</kbd>, <kbd>Space</kbd> while dragging | square, from the center, move | arrows, with <kbd>⇧</kbd> or <kbd>⌘</kbd> | move by a pixel, by ten, resize |

A thumbnail then waits in the corner for a few seconds. Drag it into any app, copy it again, or save it.

## Made to be sent

| Transparent | Backdrop |
| --- | --- |
| <img src="docs/images/output-transparent.webp" alt="Rounded corners and a soft shadow on a transparent background"> | <img src="docs/images/output-backdrop.webp" alt="The same image on a gradient"> |

- **The system's own look.** Corners and shadow were measured on real macOS windows: the same continuous curve, the same blur, offset and darkness. Nothing to adjust, though you can.
- **Backdrops** for apps that turn images into JPEG and lose the transparency: six built-in ones, your wallpaper, or any color.
- **PNG, JPEG, HEIC, AVIF, WebP, TIFF and PDF**, at the full or the standard resolution, in sRGB or the full color of your display.
- **File names and folders** follow a template, with a folder per app if you like.

## Light on purpose

The app that waits in the menu bar does only what has to be instant. Settings, encoders and updates run in small programs of their own and end when they are done, so the memory they needed goes back to macOS instead of piling up.

| Measured on a MacBook Pro (M5 Pro) | |
| --- | --- |
| Memory after starting | 15 MB |
| Memory after 200 captures of a 5K screen, compared with the first five | no more than before |
| From the shortcut to choosing an area, with three displays of up to 5K | 59 ms |
| From pressing <kbd>↩</kbd> to clipboard, file and thumbnail (1960 × 1280 pixels) | 35 ms |
| Finding every element on a 5K screen | 2.5 ms |

The memory check is part of the automatic tests: a change that makes the app grow does not get in.

## Privacy

- **One permission: Screen & System Audio Recording.** It is used only when you press the shortcut. No Accessibility, no input monitoring.
- **Nothing leaves your Mac.** No account, no analytics, no server. The only connection is the check for a new version on GitHub, and you can turn it off.
- **Updates are verified** against the size and SHA-256 of the release and the Apple developer signature of the installed app before they replace anything.

## Settings

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.webp">
  <img src="docs/images/settings.webp" width="720" alt="The output style settings with a live preview">
</picture>

Built from the system's own controls, in English, 繁體中文, 简体中文 and 日本語.

## What comes next

| | |
| --- | --- |
| **Now** | Areas, windows, screens, elements, colors, styles, formats, thumbnails |
| **Next** | Annotations, redaction, pinned images, history, scrolling captures, text recognition |
| **Then** | Screen recording with sound, camera and trimming, as MP4, MOV, GIF, WebP, APNG and WebM |
| **After that** | Translation right inside the screenshot, on the device or with a model of your choice |
| **Later** | Windows and Linux, on the same core |

The complete design is in [`spec/`](spec/DESIGN.md) (Traditional Chinese).

## Build it yourself

You need Xcode 26 or later and Rust.

```sh
git clone https://github.com/zoefix/screenshot.git
cd screenshot
macos/scripts/build-app.sh --host-only
open dist/Screenshot.app
```

The interface is Swift, with AppKit in the menu bar app and SwiftUI in the settings. Everything that touches pixels is a Rust core in [`core/`](core), tested on macOS, Linux and Windows. `swift run --package-path macos ScreenshotProbe pictures <folder>` draws every screen of the app without needing any permission.

## Made by

[zoefix](https://github.com/zoefix) and [Claude](https://claude.com)

## License

[MIT](LICENSE)
