<div align="center">

<img src="assets/icon/icon-1024.png" width="128" alt="Screenshot 圖示">

# Screenshot

**像 Apple 自己做的截圖，出自一個平常幾乎不會注意到的 App。**<br>
原生、開源，待機時只有 16 MB。

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

[![發布版本](https://img.shields.io/github/v/release/zoefix/screenshot?style=flat-square)](https://github.com/zoefix/screenshot/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/zoefix/screenshot/ci.yml?branch=main&style=flat-square&label=tests)](https://github.com/zoefix/screenshot/actions/workflows/ci.yml)
![macOS 26 或更新版本](https://img.shields.io/badge/macOS-26%2B-black?style=flat-square&logo=apple)
![Windows 10 22H2 或更新版本](https://img.shields.io/badge/Windows-10%2022H2%2B-black?style=flat-square)
[![授權條款：MIT](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

<img src="docs/images/select.webp" width="900" alt="選取螢幕的一部分：周圍變暗，工具浮在選取範圍下方">

</div>

## 安裝

### Mac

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

### Windows

**Windows 11，或 Windows 10 22H2。** 下載安裝檔並打開，不需要系統管理員權限。

- 大多數的電腦：[Screenshot-Windows-x64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-x64.exe)
- 使用 ARM 處理器的電腦，例如 Snapdragon：[Screenshot-Windows-arm64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-arm64.exe)

瀏覽器和 Windows 都會警告你，因為安裝檔由我們自己簽章，沒有付費請別的公司擔保。請保留檔案，再依序點「其他資訊」和「仍要執行」。開啟了「智慧型應用程式控制」的電腦則無法安裝。

截圖的快速鍵是 <kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>1</kbd>，錄影是 <kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>2</kbd>。下面介紹的功能，幾乎全部都能在 Windows 上用。不同的只有這些：

- **翻譯需要模型或 Agent**，因為 Windows 沒有內建的翻譯。請先在設定裡選一個。只有簡體與繁體中文互換不用設定。
- **「捷徑」與控制中心是 macOS 才有的**。其他程式可以改用 App 的[網址](#從哪裡都能開始)。
- **沒有 MOV、ProRes 和透明的 MP4**，因為 Windows 做不出這些格式。背景透明的影片請存成 WebP 或 APNG。
- **Windows 11 在實機上測試過**，Windows 10 只在虛擬機上測試過。

## 截圖

按下 <kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>，畫面隨即凍結，打開的選單和影片也會停住。點一下視窗、卡片或按鈕就能單獨擷取，或是拖曳框出範圍。按 <kbd>↩</kbd> 複製，馬上就能貼上。

| 按鍵 | 選取時 | 按鍵 | 選好範圍後 |
| --- | --- | --- | --- |
| <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> | 換成更大或更小的元件 | <kbd>↩</kbd> 或 <kbd>C</kbd> | 複製 |
| <kbd>T</kbd> | 在原地翻譯 | <kbd>R</kbd> | 錄影 |
| <kbd>O</kbd> | 不要圖片，只取文字 | <kbd>S</kbd> | 儲存 |
| <kbd>C</kbd> | 複製滑鼠下的顏色 | <kbd>E</kbd> | 在編輯器開啟 |
| <kbd>M</kbd> | 量出邊緣之間的距離 | <kbd>F</kbd> | 換樣式 |
| <kbd>↩</kbd> | 整個螢幕 | 按住 <kbd>⇧</kbd> 拖曳 | 再加一塊範圍 |
| 拖曳時按住 <kbd>⇧</kbd>、<kbd>⌥</kbd>、<kbd>Space</kbd> | 正方形、從中心展開、移動 | 方向鍵，搭配 <kbd>⇧</kbd> 或 <kbd>⌘</kbd> | 移動 1 像素、10 像素、調整大小 |

按住 <kbd>?</kbd> 可以看到所有按鍵。接著縮圖會在角落停留幾秒，可以直接拖到任何 App，也可以再複製、標註或儲存。

## 直接畫在上面

<img src="docs/images/annotate.webp" width="900" alt="直接在選取範圍裡畫上箭頭、螢光筆、方框、編號與馬賽克">

在選取的地方直接畫，不會另外跳出視窗。<kbd>1</kbd> 到 <kbd>0</kbd> 切換工具：箭頭、矩形、橢圓、畫筆、螢光筆、文字、編號、遮蔽、聚光與放大鏡。

- **遮住不該外流的內容**。可用馬賽克、模糊或純色色塊；按一下就能找出電子郵件、電話、卡號與金鑰並全部遮住。像素是真的換掉，不是蓋上一層而已。
- **之後還能反悔**。畫上去的東西和圖片分開保存。隔天再打開同一張截圖，照樣能移動箭頭、裁切、旋轉或翻轉。

## 把字拿出來

<img src="docs/images/text.webp" width="760" alt="釘在螢幕上的圖片，文字亮起，其餘變暗">

框選之前或之後按 <kbd>O</kbd>，範圍裡的文字就進了剪貼簿。

- **在圖上直接選**。在釘住的圖片、歷史記錄和編輯器裡按 <kbd>O</kbd>，文字就會亮起。拖曳選一段、點兩下選一個詞、按 <kbd>⌘</kbd><kbd>C</kbd> 複製，和在網頁上一樣。
- **拿到就能用**。段落不會夾著版面造成的斷行，程式碼保留縮排，表格貼進試算表還是表格。QR 碼與條碼也會一起讀出來。
- **任何圖片都行**。剪貼簿裡的圖片可以，Finder 裡的也可以：在圖片上按右鍵，選「服務」→「複製圖片裡的文字」。

全程在你的 Mac 上完成，由一個做完就結束的小程式負責。

## 用你的語言看

<img src="docs/images/translate.webp" width="900" alt="同一個頁面的原文與譯文並排：譯文就在原文的位置上，大小和顏色都一樣">

框選之前或之後按 <kbd>T</kbd>，範圍裡的字就在原地換成你的語言：同樣的位置、大小和顏色，像是那個頁面本來就這樣做的。

- **免費、離線、不外傳**。你的 Mac 自己就能翻譯 20 種語言，通常不到一秒，內容不會離開。Windows 沒有這個能力，請從下面兩種裡選一種。
- **搭配模型更準**。填入 OpenAI、Anthropic、Google、DeepSeek、Kimi、Qwen、GLM、MiniMax、Grok、Mistral、OpenRouter 或其他相容服務的金鑰。先看到這台 Mac 的譯文，看得懂整個畫面的模型再逐句改得更好。用哪個模型、想多久、看得到什麼，都由你決定。
- **也能用你已經有的**。Codex、Antigravity、DeepSeek Harness 與 Qwen Code 直接用你原有的方案翻譯，不需要金鑰。用 Ollama 與 LM Studio 裡的模型，內容則完全不離開你的電腦。
- **不該動的不會動**。程式碼、網址、數字、快速鍵、圖示，以及你詞彙表裡的名稱都保持原樣。
- **隨時看原文**。按住 <kbd>⌥</kbd> 看原文，或把兩邊並排對照。點一句話，就能複製或修改。
- **對機密謹慎**。卡號與金鑰要你同意才會送給模型，而且會先遮住。網路銀行這類 App 可以完全排除。

## 隨時找得回來

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/history-dark.webp">
  <img src="docs/images/history.webp" width="760" alt="歷史記錄：依日期排列的截圖與搜尋欄">
</picture>

- **長截圖**。按 <kbd>L</kbd> 然後捲動，網頁、對話或表格就接成一張長圖，頁首和頁尾只會出現一次。允許之後，頁面還能自己捲：按下播放，看著就好。
- **釘在螢幕上**。按 <kbd>P</kbd>，圖片就一直留在最上層。捲動可以縮放，同時按住 <kbd>⌥</kbd> 調整透明度，也可以讓點擊穿透到下面。
- **歷史記錄**。截圖在你的 Mac 上保留 30 天，要多久由你決定。可以依 App 或日期找，打開選項後還能用圖片裡的文字找。

## 錄下畫面

<img src="docs/images/record.webp" width="900" alt="錄下一塊範圍：紅色四角、圓形的相機小窗、按下的按鍵，以及一排小巧的控制">

按 <kbd>⇧</kbd><kbd>⌘</kbd><kbd>2</kbd>，或在選取範圍時按 <kbd>R</kbd>。一塊範圍、一個視窗或整個螢幕都能錄，選單列會顯示時間，控制列不會被錄進去。

- **講解需要的都有**。電腦的聲音和你的聲音各自一軌；相機放在圓形小窗裡，每次點擊都有圓圈，按下的快速鍵會顯示出來，還能邊講邊在畫面上畫。
- **剛剛發生的事也留得住**。開啟回溯錄影，最近 15、30 或 60 秒隨時可以存下來。
- **當場剪好**。修剪、裁切、調速度和音量、加上圓角與背景，或壓到 10 MB 以內傳進聊天室。
- **不怕中斷**。影片每一秒都寫進磁碟。就算 Mac 當機，下次打開 App 時，當機前的內容都會救回來。
- **MP4、MOV、GIF、WebP 與 APNG**，編碼可選 H.264、HEVC 或 ProRes，背景也能是透明的；只要聲音的話有 M4A 和 WAV。

## 截好就能傳

| 透明 | 加背景 |
| --- | --- |
| <img src="docs/images/output-transparent.webp" alt="透明背景上的圓角與柔和陰影"> | <img src="docs/images/output-backdrop.webp" alt="同一張圖放在漸層背景上"> |

- **像系統視窗一樣的外觀**。圓角與陰影都從真實的 macOS 視窗實測而來：相同的連續曲線，相同形狀的陰影。陰影預設縮成一半，四周不會留太多空白；用一個滑桿就能從沒有留白調到和系統視窗一樣大。
- **加背景**，給會把圖片轉成 JPEG 而失去透明度的 App 使用：漸層、你的桌布、自己的圖片，或任意顏色。可以指定比例，例如簡報用的 16:9；在圖片下方放上你的名字；再把整套樣式存成預設集。
- **HDR**。在能顯示 HDR 的螢幕上，HEIC 與 JPEG 檔案會留下影片和照片裡比白色更亮的部分。在其他地方看起來和平常一樣。
- **PNG、JPEG、HEIC、AVIF、WebP、TIFF 與 PDF**，可選與螢幕相同或標準解析度，色彩支援 sRGB 或保留螢幕的完整色彩。
- **檔名與資料夾**依範本產生，有需要也能依 App 分資料夾。

## 從哪裡都能開始

- **「捷徑」、Spotlight 與 Siri**。截圖、擷取文字、翻譯、錄影、儲存剛才的畫面，都能成為任何捷徑的一個步驟。
- **控制中心**。把截圖、錄影、擷取文字與翻譯的按鈕加進去，或直接放在選單列上。
- **腳本和其他 App**。開啟網址即可，例如在 Mac 上用 `open -g "screenshot://capture/area?delay=3"`，在 Windows 上用 `start screenshot://capture/area?delay=3`。

<details>
<summary>所有網址</summary>

| 網址 | 作用 |
| --- | --- |
| `screenshot://capture/area`、`…/window`、`…/screen`、`…/last` | 截圖，和快速鍵相同 |
| `screenshot://capture/text`、`…/translation`、`…/recording` | 選取要擷取文字、翻譯或錄影的範圍 |
| `screenshot://recording/stop`、`screenshot://replay/save` | 停止並保留錄影、儲存最後幾秒 |
| `screenshot://clipboard/edit`、`…/pin`、`…/text`、`…/translation` | 使用剪貼簿裡的圖片 |
| `screenshot://history`、`screenshot://settings` | 打開這些視窗 |

除了錄影，擷取都可以延遲 1 到 60 秒。錄影仍然要按下它自己的按鈕才會開始。
</details>

## 每個人都能用

- **不需要滑鼠**。框出範圍、放上箭頭、擷取文字、翻譯、錄影，每項功能都有按鍵，按 <kbd>?</kbd> 就能看到全部。
- **「旁白」與 Windows 的「朗讀程式」找得到一切**：視窗與範圍、每個標註、每句譯文、縮圖與釘選的圖片，以及能對它們做的所有事。
- **跟著你的電腦走**。增加對比、減少透明度、減少動態效果、不以顏色區分，以及 Windows 的對比佈景主題，在系統裡設定過一次，這裡就一樣有效。

## 刻意做輕

留在選單列待機的 App，只負責必須即時回應的事。設定、編碼與更新各自放在獨立的小程式裡，做完就結束，用過的記憶體直接還給 macOS，不會越積越多。

| MacBook Pro（M5 Pro）實測 | |
| --- | --- |
| 啟動後的記憶體 | 16 MB |
| 連續擷取 200 次 5K 螢幕後的記憶體（與前五次相比） | 沒有比之前多 |
| 從按下快速鍵到可以選取範圍（三個螢幕，最高 5K） | 59 ms |
| 從按下 <kbd>↩</kbd> 到進入剪貼簿、存檔與顯示縮圖（1960 × 1280 像素） | 35 ms |
| 找出 5K 螢幕上所有元件 | 2.5 ms |
| 以每秒 60 格錄下 5K 螢幕 | 85 MB，單一核心的 9% |

這項記憶體檢查已納入自動測試：會讓記憶體增加的改動無法合併。

## 隱私

- **只需要一個權限：螢幕與系統錄音**。只在你按下快速鍵時使用。麥克風、相機，以及顯示按鍵用的「輸入監控」，都等你在錄影時打開才會詢問。控制 Mac 的權限，只在你打開長截圖自動捲動時才會詢問。
- **留下什麼由你決定**。可以關閉歷史記錄、設定上限，或是排除網路銀行這類不想留下紀錄的 App。
- **除非你要求，否則什麼都不會離開你的 Mac**。沒有帳號、沒有分析追蹤、沒有伺服器。App 會向 GitHub 查詢有沒有新版本，可以關閉；只有在你選了翻譯用的模型時，才會連到那個模型。金鑰存在鑰匙圈裡（Windows 是認證管理員），每一把只會送到它自己的服務。
- **更新前會先驗證**，替換任何檔案之前，都會先比對該版本的檔案大小、SHA-256，以及已安裝 App 的 Apple 開發者簽章。在 Windows 上，則改為比對只有發布者簽得出來的簽章。

## 設定

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.webp">
  <img src="docs/images/settings.webp" width="720" alt="附即時預覽的輸出樣式設定">
</picture>

使用系統原生元件打造，支援 English、繁體中文、简体中文與日本語。

## 接下來

| | |
| --- | --- |
| **Mac 版** | 區域、視窗、螢幕、元件、取色、樣式、格式、縮圖、標註、遮蔽、取字、翻譯、釘選圖片、歷史記錄、長截圖、螢幕錄影、HDR、「捷徑」、控制中心 |
| **Windows 版** | 區域、視窗、螢幕、元件、取色、樣式、格式、縮圖、標註、遮蔽、取字、翻譯、釘選圖片、歷史記錄、長截圖、螢幕錄影 |
| **未來** | Linux |

完整的設計文件在 [`spec/`](spec/DESIGN.md)（繁體中文）。

## 自行編譯

需要 Xcode 26 或更新版本與 Rust。

```sh
git clone https://github.com/zoefix/screenshot.git
cd screenshot
macos/scripts/build-app.sh --host-only
open dist/Screenshot.app
```

介面以 Swift 撰寫：選單列 App 使用 AppKit，設定、歷史記錄與編輯器使用 SwiftUI。所有處理像素的邏輯都放在 [`core/`](core) 的 Rust 核心中，並在 macOS、Linux 與 Windows 上測試。執行 `swift run --package-path macos ScreenshotProbe pictures <folder>` 會畫出 App 的每個畫面，不需要任何權限。

Windows 版在 [`windows/`](windows)：常駐程式使用 Rust，設定、歷史記錄與編輯器使用 C# 與 WinUI 3。編譯的每個步驟都在[它的自動測試](.github/workflows/windows.yml)裡。

## 製作

[zoefix](https://github.com/zoefix) 與 [Claude](https://claude.com)

## 授權條款

[MIT](LICENSE)
