<div align="center">

<img src="assets/icon/icon-1024.png" width="128" alt="Screenshot icon">

# Screenshot

**Screenshots that look as if Apple had made them, from an app you never notice.**<br>
Native, open source, and 16 MB small while it waits.

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

[![Release](https://img.shields.io/github/v/release/zoefix/screenshot?style=flat-square)](https://github.com/zoefix/screenshot/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/zoefix/screenshot/ci.yml?branch=main&style=flat-square&label=tests)](https://github.com/zoefix/screenshot/actions/workflows/ci.yml)
![macOS 26 and later](https://img.shields.io/badge/macOS-26%2B-black?style=flat-square&logo=apple)
![Windows 10 22H2 and later](https://img.shields.io/badge/Windows-10%2022H2%2B-black?style=flat-square)
[![License: MIT](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

<img src="docs/images/select.webp" width="900" alt="Selecting a part of the screen: the rest is dimmed, tools float below the selection">

</div>

## Install

### On a Mac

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

### On Windows

**Windows 11, or Windows 10 22H2.** Download the installer and open it. It needs no administrator.

- [Screenshot-Windows-x64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-x64.exe) for most computers
- [Screenshot-Windows-arm64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-arm64.exe) for ARM processors, such as Snapdragon

Your browser and Windows will warn you, because we sign the installer ourselves and pay no company to vouch for us. Keep the file, then click **More info** and **Run anyway**. Computers with Smart App Control do not open it at all.

The shortcut is <kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>1</kbd>, and <kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>2</kbd> for a recording. Nearly everything you see below works on Windows as well. What is different:

- **Translations need a model or an agent,** because Windows has none of its own. Choose one in the settings first. Only Simplified and Traditional Chinese are turned into each other without one.
- **Shortcuts and Control Center belong to macOS.** Other programs can use the [addresses](#start-it-from-anywhere) of the app instead.
- **No MOV, ProRes or transparent MP4,** because Windows has nothing that makes them. Movies with a transparent background are WebP or APNG.
- **Tried on a real computer with Windows 11,** but for Windows 10 only on virtual machines.

## Take a screenshot

Press <kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>. The screen freezes, including open menus and videos. Click a window, a card or a button to take exactly that, or drag to draw an area. <kbd>↩</kbd> copies it, ready to paste.

| Key | While you choose | Key | When the area is there |
| --- | --- | --- | --- |
| <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> | the next larger or smaller element | <kbd>↩</kbd> or <kbd>C</kbd> | copy |
| <kbd>T</kbd> | translate it where it is | <kbd>R</kbd> | record it |
| <kbd>O</kbd> | take the text instead of an image | <kbd>S</kbd> | save |
| <kbd>C</kbd> | copy the color under the pointer | <kbd>E</kbd> | open in the editor |
| <kbd>M</kbd> | measure the space between edges | <kbd>F</kbd> | change the style |
| <kbd>↩</kbd> | the whole screen | <kbd>⇧</kbd> and drag | add another area |
| <kbd>⇧</kbd>, <kbd>⌥</kbd>, <kbd>Space</kbd> while dragging | square, from the center, move | arrows, with <kbd>⇧</kbd> or <kbd>⌘</kbd> | move by a pixel, by ten, resize |

Hold <kbd>?</kbd> to see all keys. A thumbnail then waits in the corner for a few seconds. Drag it into any app, copy it again, draw on it, or save it.

## Draw on it

<img src="docs/images/annotate.webp" width="900" alt="Arrow, highlighter, frame, number and pixelated text, drawn right in the selection">

Right where you selected, without another window. <kbd>1</kbd> to <kbd>0</kbd> pick the tools: arrow, rectangle, ellipse, pen, highlighter, text, numbers, redaction, spotlight and magnifier.

- **Hide what is private.** Pixelate it, blur it, or put a solid bar over it. One click finds e-mail addresses, phone numbers, card numbers and keys and covers them all. The pixels are replaced, not just hidden below a layer.
- **Change your mind later.** What you draw stays apart from the image. Open a capture again tomorrow to move an arrow, crop, turn or flip it.

## Take the text

<img src="docs/images/text.webp" width="760" alt="A pinned image whose text lights up while everything else is dark">

Press <kbd>O</kbd>, before or after you draw an area, and its text is on the clipboard.

- **Select it right in the picture.** In pinned images, in the history and in the editor <kbd>O</kbd> makes the text light up. Drag over a part of it, double-click a word, press <kbd>⌘</kbd><kbd>C</kbd>, just as on a web page.
- **It arrives in shape.** Paragraphs lose the line breaks of the page, code keeps its indentation, and a table goes into a spreadsheet as a table. QR codes and bar codes are read along with it.
- **From any image.** Also from the one on the clipboard, and in the Finder: right-click an image and choose *Services → Copy Text from Image*.

All of it happens on your Mac, in a program that ends when it is done.

## Read it in your language

<img src="docs/images/translate.webp" width="900" alt="A page and its translation next to each other: the words stand exactly where the original was, in the same size and color">

Press <kbd>T</kbd>, before or after you draw an area. The words change right where they are, in the same size and color, as if the page had been made in your language.

- **Free, offline and private.** Your Mac translates 20 languages by itself, usually in less than a second. Nothing leaves it. Windows cannot do that, so choose one of the next two there.
- **Better with a model.** Add a key for OpenAI, Anthropic, Google, DeepSeek, Kimi, Qwen, GLM, MiniMax, Grok, Mistral, OpenRouter or any compatible service. The translation of your Mac is there at once, and the model, which sees the whole picture, then improves it sentence by sentence. You choose the model, how long it thinks and what it gets to see.
- **Or with what you already have.** Codex, Antigravity, DeepSeek Harness and Qwen Code translate on your plan, without a key. With the models in Ollama and LM Studio, nothing leaves your computer.
- **What should stay, stays.** Code, addresses, numbers, shortcuts, icons and the names in your glossary.
- **Look behind it.** Hold <kbd>⌥</kbd> to see the original, or put both next to each other. Click a sentence to copy or change it.
- **Careful with secrets.** Card numbers and keys go to a model only if you say so, and even then they are covered. Apps such as your bank can be left out altogether.

## Keep it at hand

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/history-dark.webp">
  <img src="docs/images/history.webp" width="760" alt="The history: captures sorted by day, with a search field">
</picture>

- **Scrolling captures.** Press <kbd>L</kbd> and scroll: a page, a chat or a table becomes one long image, with its header and footer only once. If you allow it, the page scrolls by itself: press the play button and watch.
- **Pinned images.** Press <kbd>P</kbd> and the image stays in front of everything. Scroll to resize it, hold <kbd>⌥</kbd> as well to see through it, or let clicks pass to what is below.
- **History.** Captures stay on your Mac for 30 days, or as long as you like. Find one by its app, by its date or, if you turn that on, by the text in it.

## Record the screen

<img src="docs/images/record.webp" width="900" alt="Recording an area: red corners, a round window with the camera, the keys that are pressed, and a bar with small controls">

Press <kbd>⇧</kbd><kbd>⌘</kbd><kbd>2</kbd>, or <kbd>R</kbd> in a selection. Record an area, a window or a whole screen, with a clock in the menu bar and controls that are never in the movie.

- **Everything it takes to explain something.** The sound of your Mac and your voice, each on a track of its own. Your camera in a round window, a ring around every click, the shortcuts you press, and a pen to draw on the screen while you talk.
- **When it has just happened.** Turn on replay, and the last 15, 30 or 60 seconds are there to be saved.
- **Finished on the spot.** Trim, crop, change speed and volume, add round corners and a backdrop, or make it fit into 10 MB for a chat.
- **Nothing gets lost.** The movie is written second by second. If the Mac crashes, everything up to that second is saved the next time the app opens.
- **MP4, MOV, GIF, WebP and APNG**, with H.264, HEVC or ProRes, also with a transparent background, or only the sound as M4A or WAV.

## Made to be sent

| Transparent | Backdrop |
| --- | --- |
| <img src="docs/images/output-transparent.webp" alt="Rounded corners and a soft shadow on a transparent background"> | <img src="docs/images/output-backdrop.webp" alt="The same image on a gradient"> |

- **The system's own look.** Corners and shadow were measured on real macOS windows: the same continuous curve, and a shadow of the same shape. It comes at half the size, so that little empty space is left around the image, and one slider takes it from nothing up to the full size.
- **Backdrops** for apps that turn images into JPEG and lose the transparency: gradients, your wallpaper, a picture of your own, or any color. Pick the proportions, such as 16:9 for slides, put your name below the image, and keep the whole look as a preset.
- **HDR.** On a display that can show it, HEIC and JPEG files keep what is brighter than white in videos and photos. Everywhere else they look as usual.
- **PNG, JPEG, HEIC, AVIF, WebP, TIFF and PDF**, at the full or the standard resolution, in sRGB or the full color of your display.
- **File names and folders** follow a template, with a folder per app if you like.

## Start it from anywhere

- **Shortcuts, Spotlight and Siri.** Take a screenshot, copy text, translate, record or save the last seconds, as a step of any shortcut.
- **Control Center.** Add buttons for screenshots, recordings, text and translations there, or right to the menu bar.
- **Scripts and other apps.** Open an address, for example with `open -g "screenshot://capture/area?delay=3"` on a Mac, or `start screenshot://capture/area?delay=3` on Windows.

<details>
<summary>All addresses</summary>

| Address | What it does |
| --- | --- |
| `screenshot://capture/area`, `…/window`, `…/screen`, `…/last` | takes a screenshot, like the shortcuts |
| `screenshot://capture/text`, `…/translation`, `…/recording` | lets you choose what to read, translate or record |
| `screenshot://recording/stop`, `screenshot://replay/save` | ends and keeps the recording, saves the last seconds |
| `screenshot://clipboard/edit`, `…/pin`, `…/text`, `…/translation` | uses the image on the clipboard |
| `screenshot://history`, `screenshot://settings` | opens these windows |

Captures can wait 1 to 60 seconds, except for recordings. A recording still begins only with its own button.
</details>

## Made for everyone

- **Nothing needs a mouse.** Draw an area, put an arrow on it, read it, translate it, record it: every function has a key, and <kbd>?</kbd> shows them all.
- **VoiceOver and Narrator find everything**: windows and areas, each annotation, each translated sentence, thumbnails and pinned images, with all that can be done to them.
- **It follows your computer.** Increase contrast, reduce transparency, reduce motion, differentiate without color, and the contrast themes of Windows: what you have set once is true here as well.

## Light on purpose

The app that waits in the menu bar does only what has to be instant. Settings, encoders and updates run in small programs of their own and end when they are done, so the memory they needed goes back to macOS instead of piling up.

| Measured on a MacBook Pro (M5 Pro) | |
| --- | --- |
| Memory after starting | 16 MB |
| Memory after 200 captures of a 5K screen, compared with the first five | no more than before |
| From the shortcut to choosing an area, with three displays of up to 5K | 59 ms |
| From pressing <kbd>↩</kbd> to clipboard, file and thumbnail (1960 × 1280 pixels) | 35 ms |
| Finding every element on a 5K screen | 2.5 ms |
| Recording a 5K screen with 60 pictures per second | 85 MB, 9% of one core |

The memory check is part of the automatic tests: a change that makes the app grow does not get in.

## Privacy

- **One permission: Screen & System Audio Recording.** It is used only when you press the shortcut. Microphone, camera and Input Monitoring, for showing keys, are asked for only when you turn these on for a recording. Permission to control your Mac is asked for only if you let scrolling captures scroll by themselves.
- **You decide what is kept.** Turn the history off, set a limit, or leave out the apps that are nobody's business, such as your bank.
- **Nothing leaves your Mac unless you ask for it.** No account, no analytics, no server. The app looks for a new version on GitHub, which you can turn off, and talks to a model only if you have chosen one for translations. Your keys are in the keychain, or in the Credential Manager of Windows, and each goes to its own service and nowhere else.
- **Updates are verified** against the size and SHA-256 of the release and the Apple developer signature of the installed app before they replace anything. On Windows, a signature that only the maintainer can make takes the place of the one from Apple.

## Settings

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.webp">
  <img src="docs/images/settings.webp" width="720" alt="The output style settings with a live preview">
</picture>

Built from the system's own controls, in English, 繁體中文, 简体中文 and 日本語.

## What comes next

| | |
| --- | --- |
| **On the Mac** | Areas, windows, screens, elements, colors, styles, formats, thumbnails, annotations, redaction, text, translation, pinned images, history, scrolling captures, screen recording, HDR, Shortcuts, Control Center |
| **On Windows** | Areas, windows, screens, elements, colors, styles, formats, thumbnails, annotations, redaction, text, translation, pinned images, history, scrolling captures, screen recording |
| **Later** | Linux |

The complete design is in [`spec/`](spec/DESIGN.md) (Traditional Chinese).

## Build it yourself

You need Xcode 26 or later and Rust.

```sh
git clone https://github.com/zoefix/screenshot.git
cd screenshot
macos/scripts/build-app.sh --host-only
open dist/Screenshot.app
```

The interface is Swift, with AppKit in the menu bar app and SwiftUI in the settings, the history and the editor. Everything that touches pixels is a Rust core in [`core/`](core), tested on macOS, Linux and Windows. `swift run --package-path macos ScreenshotProbe pictures <folder>` draws every screen of the app without needing any permission.

The app for Windows is in [`windows/`](windows): Rust for the part that waits, C# and WinUI 3 for the settings, the history and the editor. [Its tests](.github/workflows/windows.yml) show every step to build it.

## Made by

[zoefix](https://github.com/zoefix) and [Claude](https://claude.com)

## License

[MIT](LICENSE)
