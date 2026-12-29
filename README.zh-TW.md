<div align="center">

<img src="assets/icon/icon-1024.png" width="128" alt="Screenshot 圖示">

# Screenshot

**像 Apple 自己做的截圖，出自一個平常幾乎不會注意到的 App。**<br>
原生、開源，待機時只有 15 MB。

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

[![發布版本](https://img.shields.io/github/v/release/zoefix/screenshot?style=flat-square)](https://github.com/zoefix/screenshot/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/zoefix/screenshot/ci.yml?branch=main&style=flat-square&label=tests)](https://github.com/zoefix/screenshot/actions/workflows/ci.yml)
![macOS 26 或更新版本](https://img.shields.io/badge/macOS-26%2B-black?style=flat-square&logo=apple)
[![授權條款：MIT](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

<img src="docs/images/select.webp" width="900" alt="選取螢幕的一部分：周圍變暗，工具浮在選取範圍下方">

</div>

## 安裝

**macOS 26 或更新版本**，支援 Apple 晶片與 Intel。貼到終端機執行：

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh
```

腳本會從 GitHub 下載最新版本，驗證 SHA-256、Apple 公證與開發者簽章，完成安裝並開啟。也可以直接下載 [Screenshot-macOS.zip](https://github.com/zoefix/screenshot/releases/latest)，解壓縮後將 Screenshot 移到「應用程式」。

<details>
<summary>解除安裝</summary>

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh -s -- --uninstall
```

加上 `--purge` 會一併移除設定與快取。
</details>

## 截圖

按下 <kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>，畫面隨即凍結，打開的選單和影片也會停住。點一下視窗、卡片或按鈕就能單獨擷取，或是拖曳框出範圍。按 <kbd>↩</kbd> 複製，馬上就能貼上。

| 按鍵 | 選取時 | 按鍵 | 選好範圍後 |
| --- | --- | --- | --- |
| <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> | 換成更大或更小的元件 | <kbd>↩</kbd> 或 <kbd>C</kbd> | 複製 |
| <kbd>C</kbd> | 複製滑鼠下的顏色 | <kbd>S</kbd> | 儲存 |
| <kbd>↩</kbd> | 整個螢幕 | <kbd>F</kbd> | 換樣式 |
| 拖曳時按住 <kbd>⇧</kbd>、<kbd>⌥</kbd>、<kbd>Space</kbd> | 正方形、從中心展開、移動 | 方向鍵，搭配 <kbd>⇧</kbd> 或 <kbd>⌘</kbd> | 移動 1 像素、10 像素、調整大小 |

接著縮圖會在角落停留幾秒。可以直接拖到任何 App，也可以再複製或儲存。

## 截好就能傳

| 透明 | 墊底 |
| --- | --- |
| <img src="docs/images/output-transparent.webp" alt="透明背景上的圓角與柔和陰影"> | <img src="docs/images/output-backdrop.webp" alt="同一張圖放在漸層背景上"> |

- **與系統視窗相同的外觀**。圓角與陰影都從真實的 macOS 視窗實測而來：相同的連續曲線，相同的模糊、位移與濃度。不必調整，但想要的話都能改。
- **墊底**，給會把圖片轉成 JPEG 而失去透明度的 App 使用：內建六款、你的桌布，或任意顏色。
- **PNG、JPEG、HEIC、AVIF、WebP、TIFF 與 PDF**，可選與螢幕相同或標準解析度，色彩支援 sRGB 或保留螢幕的完整色彩。
- **檔名與資料夾**依範本產生，有需要也能依 App 分資料夾。

## 刻意做輕

留在選單列待機的 App，只負責必須即時回應的事。設定、編碼與更新各自放在獨立的小程式裡，做完就結束，用過的記憶體直接還給 macOS，不會越積越多。

| MacBook Pro（M5 Pro）實測 | |
| --- | --- |
| 啟動後的記憶體 | 15 MB |
| 連續擷取 200 次 5K 螢幕後的記憶體（與前五次相比） | 沒有比之前多 |
| 從按下快捷鍵到可以選取範圍（三個螢幕，最高 5K） | 59 ms |
| 從按下 <kbd>↩</kbd> 到進入剪貼簿、存檔與顯示縮圖（1960 × 1280 像素） | 35 ms |
| 找出 5K 螢幕上所有元件 | 2.5 ms |

這項記憶體檢查已納入自動測試：會讓記憶體增加的改動無法合併。

## 隱私

- **只需要一個權限：螢幕與系統錄音**。只在你按下快捷鍵時使用。不需要輔助使用，也不需要輸入監控。
- **什麼都不會離開你的 Mac**。沒有帳號、沒有分析追蹤、沒有伺服器。唯一會連網的時候，是向 GitHub 查詢有沒有新版本，而且可以關閉。
- **更新前會先驗證**，替換任何檔案之前，都會先比對該版本的檔案大小、SHA-256，以及已安裝 App 的 Apple 開發者簽章。

## 設定

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.webp">
  <img src="docs/images/settings.webp" width="720" alt="附即時預覽的輸出樣式設定">
</picture>

使用系統原生元件打造，支援 English、繁體中文、简体中文與日本語。

## 接下來

| | |
| --- | --- |
| **現在** | 區域、視窗、螢幕、元件、取色、樣式、格式、縮圖 |
| **下一步** | 標註、遮蔽、釘選圖片、歷史紀錄、捲動長截圖、文字辨識 |
| **接著** | 螢幕錄影（含聲音、鏡頭與修剪），輸出為 MP4、MOV、GIF、WebP、APNG 與 WebM |
| **再之後** | 直接在截圖內翻譯，可在裝置端執行，或使用你選擇的模型 |
| **未來** | Windows 與 Linux，共用同一個核心 |

完整的設計文件在 [`spec/`](spec/DESIGN.md)（繁體中文）。

## 自行編譯

需要 Xcode 26 或更新版本與 Rust。

```sh
git clone https://github.com/zoefix/screenshot.git
cd screenshot
macos/scripts/build-app.sh --host-only
open dist/Screenshot.app
```

介面以 Swift 撰寫：選單列 App 使用 AppKit，設定使用 SwiftUI。所有處理像素的邏輯都放在 [`core/`](core) 的 Rust 核心中，並在 macOS、Linux 與 Windows 上測試。執行 `swift run --package-path macos ScreenshotProbe pictures <folder>` 會畫出 App 的每個畫面，不需要任何權限。

## 製作

[zoefix](https://github.com/zoefix) 與 [Claude](https://claude.com)

## 授權條款

[MIT](LICENSE)
