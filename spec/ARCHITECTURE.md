# 架構、效能與安全

## 1. 總覽

Screenshot 採「Swift 原生介面＋Rust 共用核心」的多行程隔離架構，讓常駐程式維持低記憶體佔用且用完即歸還。擷取、視窗、快速鍵、文字辨識與硬體編碼直接呼叫系統原生框架，三平台共用的標註模型、影像演算法、編碼與翻譯邏輯集中於 `core/` Rust workspace。凡會造成記憶體膨脹或需安全隔離的重度任務，皆移至 `Screenshot Studio` 與三個 XPC 服務執行，行程結束即由系統收回記憶體，像素跨行程以 `IOSurface` 共用而不複製。

```mermaid
flowchart LR
    Main["Screenshot 常駐程式 (AppKit)"]
    Studio["Screenshot Studio (SwiftUI)"]
    Rec["XPC: Recorder"]
    Read["XPC: Reader"]
    Enc["XPC: Encoder"]
    Rust["Rust 核心 core/ (UniFFI + C ABI)"]
    SysKey["RegisterEventHotKey"]
    SysCap["ScreenCaptureKit"]
    SysMedia["VideoToolbox / AVAssetWriter / ImageIO"]
    SysAI["Vision / Translation"]

    Main <-->|"啟動與控制"| Studio
    Main <-->|"NSXPCConnection + IOSurface"| Rec
    Main <-->|"NSXPCConnection + IOSurface"| Read
    Main <-->|"NSXPCConnection + IOSurface"| Enc
    Main --> Rust
    Studio --> Rust
    Read --> Rust
    Enc --> Rust
    Main --> SysKey
    Main --> SysCap
    Main --> SysMedia
    Rec --> SysCap
    Rec --> SysMedia
    Read --> SysAI
    Enc --> SysMedia
```

## 2. 行程分工

| 行程 | 職責 | 技術 | 何時啟動 | 何時結束 | 為什麼獨立 |
|---|---|---|---|---|---|
| `Screenshot`（常駐） | 選單列、全域快速鍵、靜態截圖、選取畫面、就地標註、輸出樣式、PNG 編碼、剪貼簿、縮圖、貼圖、更新檢查的排程（連線由 `screenshot-updater` 進行） | Swift、`AppKit`（不連結 `SwiftUI`）、`ScreenCaptureKit`、`RegisterEventHotKey`、Rust 核心 | 使用者開啟後常駐 | 使用者結束或更新替換重開 | 純 `AppKit` 實測閒置 14.2–14.8 MB；改用 `SwiftUI` `MenuBarExtra` 升至 19.5 MB，連拍 60 張 5K 僅增 0.8 MB（15.6 MB），維持純原生活動才可穩住低水位 |
| `Screenshot Studio`（`Contents/Helpers/`） | 設定、編輯器、歷史、影片修剪與匯出介面、首次引導、更新視窗 | Swift、`SwiftUI`、Rust 核心 | 開啟設定、編輯器、歷史、修剪、引導或更新視窗時 | 最後一個視窗關閉 3 秒後 | 實測常駐行程開一次 `SwiftUI` 設定視窗由 14.3 MB 漲至 39.4 MB，關閉 8 秒後仍 35.8 MB；獨立為輔助 App，關閉後隨行程全數歸還 |
| `screenshot-updater`（`Contents/Helpers/`） | 查詢新版本、下載、校驗、替換並重開 App | Swift、`URLSession`、`Security`、Rust 核心 | 每 6 小時一次的檢查，或使用者按下檢查、安裝時 | 查詢或安裝完成即結束 | 網路堆疊載入後不會歸還記憶體；放在命令列小程式裡，常駐程式與設定視窗都不必連網 |
| `Recorder`（`Contents/XPCServices/`） | 螢幕與系統聲音錄影、麥克風與相機擷取、回溯錄影（1 秒分段留 15／30／60 秒）、分段寫檔、可用空間檢查 | Swift、`ScreenCaptureKit`、`VideoToolbox`、`AVAssetWriter` | 開始錄影或啟用回溯錄影時 | 停止、捨棄或寫檔完成後（僅錄影期間存在） | 5120×2880 單張 420v 佔 21.1 MB，4 張緩衝 84 MB（系統預設 8 張為 169 MB，若用 BGRA 則為 450 MB）；獨立行程於錄完後完整釋放，異常不影響常駐 |
| `Reader`（`Contents/XPCServices/`） | 文字辨識、QR 辨識、裝置端與雲端翻譯、文字區塊合併、重新排版、簡轉繁 | Swift、`Vision`、`Translation`、Rust 核心 | 執行取字、QR 或翻譯時 | 閒置 10 秒後 | 實測 `Vision` 辨識 2560×1440 峰值約 189 MB，同行程 10 秒後仍佔 174 MB 不歸還；獨立行程自啟動到交出結果僅 0.45 秒（同行程 0.43 秒），結束即全部歸還 |
| `screenshot-assistants`（`Contents/Helpers/`） | 向使用者已登入的 agent（Codex、Antigravity、DeepSeek Harness、Qwen Code）索取譯文 | Rust，只連結系統的程式庫 | 使用者選擇以 agent 翻譯，或在設定中查看 agent 時 | 譯文到齊或工作取消即結束，連同它啟動的 agent | agent 必須在沙盒外執行，`Reader` 不能啟動它；由主程式開啟，兩端直接接到 `Reader`，主程式不經手內容 |
| `Encoder`（`Contents/XPCServices/`） | PNG 以外的圖片格式、長截圖拼接、GIF／WebP 動圖／APNG 轉檔、進階匯出、外來圖片解碼 | Swift、`ImageIO`、`VideoToolbox`、Rust 核心 | 長截圖、轉檔、匯出或解碼外來圖片時 | 工作完成即結束 | 5120×2880 單張 BGRA 達 56.3 MB，拼接、量化與軟體編碼（VP9、AV1）需暫時大量緩衝；完工即結束可立刻釋放並隔離外來圖片解碼 |
| `Controls`（`Contents/PlugIns/`） | 「捷徑」、Spotlight 與控制中心裡的動作和按鈕 | Swift、`AppIntents`、`WidgetKit` | 系統在使用者執行動作或顯示控制中心時啟動 | 由系統決定，通常數秒 | 這兩個框架載入後不會歸還記憶體，也必須是系統認得的擴充元件；它只會開啟 `screenshot:` 網址，由主程式決定要不要做 |

任一 XPC 服務意外結束時，`Screenshot` 常駐程式不受影響，只顯示一次可重試的錯誤。

除了 `Controls`，所有 Swift 程式共用 `Contents/Frameworks/` 裡的一份 `libScreenshotKit.dylib`（共用元件與它的 Rust 橋接）與一份 `libscreenshot_core.dylib`，不各自帶一份。建置 App 時由 `macos/scripts/link-app.py` 重新連結；開發時的 `swift build` 不受影響。

## 3. 資料流

### 截圖
按下快速鍵後，`Screenshot` 以 `ScreenCaptureKit` 先擷取並凍結滑鼠所在的螢幕，立刻可以選取，其他螢幕隨後補上。螢幕與自身視窗的清單記在記憶體裡，有變動才重新詢問系統。原始像素暫存於 `Screenshot`（測試機三螢幕全部凍結暫時峰值約 142 MB）。確認選取或取消當下立刻釋放全螢幕凍結緩衝，僅留裁切範圍；就地標註與輸出樣式在 `Screenshot` 依繪圖指令合成，PNG 由核心在所有處理器核心上分段壓縮後寫入剪貼簿或磁碟；JPEG、HEIC、AVIF、TIFF、PDF 與 WebP 則以 `IOSurface` 交給 `Encoder` 寫出。輸出完成並建立降採樣縮圖後隨即釋放完整解析度像素；貼圖只保留顯示尺寸像素並於關閉時釋放；進入編輯器時改以檔案與標註文件交給 `Screenshot Studio`，視窗全關 3 秒後隨行程釋放。開啟「保留 HDR 亮度」而且格式存得下時，另向系統取一張半精度浮點的畫面；選取的範圍裡真的有比白色更亮的像素才留下，隨圖片交給 `Encoder` 寫成增益圖（見 [`FEATURES.md`](FEATURES.md) 5.4）。

### 錄影
開始錄影時啟動 `Recorder`，以 `SCStream` 擷取 420v 影格並維持 4 張緩衝（5120×2880 約 84 MB），不用無法暫停且不能設位元率的 `SCRecordingOutput`。每格在 `Recorder` 直接送入 `VideoToolbox` 硬體編碼（H.264、HEVC、HEVC 含透明、ProRes），由 `AVAssetWriter` 分段寫入磁碟，送出後立即歸還緩衝槽供下一格重用，當機仍保留已錄段落；聲音一律先轉成 48 kHz 立體聲，中斷的地方補上等長的靜音，才會和畫面同步，落後 3 秒以上的聲音也補靜音，畫面不必留在記憶體裡等它；點擊效果、按鍵與相機小窗皆為獨立視窗由系統合成，不增加程式內像素處理量。回溯錄影採 1 秒硬體編碼分段檔，僅留最近 15／30／60 秒並即時刪除過期段；錄影停止或捨棄後關閉 `Recorder` 釋放全部緩衝，修剪由 `Screenshot Studio` 讀檔預覽，需重新編碼時交給 `Encoder`。

### 翻譯
使用者在 `Screenshot` 選取區域執行取字或翻譯時，原始畫面以 `IOSurface` 零複製共用給 `Reader`。`Reader` 把畫面切成寬不超過 1248 px、高不超過 1600 px 的等大小切塊（5K 為 5×2，相鄰重疊 96 到 256 px，同時最多讀兩塊）交給 `Vision`（`RecognizeTextRequest`）：圖越寬，系統越會漏掉小字，2600×1500 的圖遇到 9 點字時，有一半以上的機率整張讀不到；切小之後，滿版小字的 5K 畫面一行不漏，約 2 秒讀完。每塊在同一次呼叫裡讀兩遍：一遍讓系統替每行挑模型，一遍固定用中日文（或韓文）模型，再逐字合併，英文以前者為準、中日韓文以後者為準（`SecondLook`）。系統模型在常用字體下會漏掉約三分之一到一半的「的」，也常把「窗」認成「齒」，所以由 `Proofreader` 比對字形，補回漏字並更正認錯的字。辨識結束立刻釋放切塊與 `IOSurface` 參照，只留文字與座標。取字的結果由核心一次整理成兩種：依閱讀順序接好的全文（段落接行、程式碼保留縮排、表格以定位字元分欄）與保留版面的原樣文字；需要在圖上選字時另附每個詞（中日韓文為每個字）的位置。`Studio` 是 App 內的另一個 App，系統不允許它使用外層的 XPC 服務，因此由它直接啟動同一支 `Reader` 程式讀一張圖：像素放在沒有名稱的暫存檔、以標準輸入交付，結果由標準輸出傳回後行程立即結束（實測 0.5 秒），一樣在沙盒內執行。

翻譯時，`screenshot-translate` 先找出不能動的內容與每段的語言，接著同時進行三件事：系統 `Translation`（`TranslationSession`）逐段翻譯、抹去原文、把縮小的圖與編號文字送給使用者選的模型。簡繁互換因系統不支援，由內建的 OpenCC 詞庫處理。譯文排好後，每段交回一小張只含改動像素的圖，同一批裝在一塊 `IOSurface` 裡經 `NSXPCConnection` 傳回，`Screenshot` 只負責疊上去；模型的譯文陸續到達時，再換掉有差異的段落。使用 agent 時，`Reader` 透過管線與 `screenshot-assistants` 交談，流程其餘部分相同。`Reader` 閒置 10 秒後結束，系統回收約 174–189 MB 辨識記憶體。完整流程見 [`TRANSLATION.md`](TRANSLATION.md)。

### 長截圖與 GIF
長截圖由使用者手動捲動；使用者開啟自動捲動並允許控制權限後，也可由 `Screenshot` 對框選的範圍送出滾輪事件，速度依 `Encoder` 回報的接合結果調整。每次新畫面自 `Screenshot` 以 `IOSurface` 交給 `Encoder`，`Encoder` 以 `screenshot-image` 計算位移並去除固定頁首頁尾，像素直接寫進對應到磁碟的暫存檔（檔名一建立就刪除，行程結束即消失），記憶體內僅留比對用的行記號與預覽縮圖；結束捲動後才由 `screenshot-codec` 一次編碼，寫檔完成即結束 `Encoder`。GIF、WebP 動圖與 APNG 一律先由 `Recorder` 錄成硬體編碼影片檔，不把所有影格載入記憶體；轉檔與壓縮至指定大小時，由 `Encoder` 逐格解碼、量化或軟體編碼並寫出，單格完成即釋放該格像素，轉檔結束立刻關閉 `Encoder`。

## 4. Rust 核心

### 模組分工

| 模組 | 內容 | 使用行程 |
|---|---|---|
| `screenshot-model` | 標註文件、幾何計算、繪圖指令清單、復原／重做紀錄 | `Screenshot`、`Screenshot Studio` |
| `screenshot-image` | 圓角與陰影合成、元素邊界偵測、長截圖拼接、遮蔽、取色 | `Screenshot`、`Screenshot Studio`、`Encoder` |
| `screenshot-codec` | PNG、WebP、GIF 編碼與串流 PNG | `Screenshot`、`Encoder` |
| `screenshot-text` | 把辨識出的行整理成段落、清單、表格與程式碼，並接成全文；找出卡號、金鑰等敏感內容 | `Reader` |
| `screenshot-translate` | 保護不翻譯的字、各家服務的請求與回應格式、模型列表、檢查譯文、語言判斷、簡繁轉換（不連線，也不碰金鑰） | `Reader`、`screenshot-assistants` |
| `screenshot-assistants` | 尋找並啟動使用者的 agent，確保它只能回答 | 獨立程式 |
| `screenshot-store` | 歷史的檔案規則（每張一個資料夾）、檔名範本、清理規則 | `Screenshot`、`Screenshot Studio` |
| `screenshot-update` | 版本比較、發布資訊解析、下載網址與校驗碼檢查 | `screenshot-updater` |
| `screenshot-ffi` | 跨語言橋接（`uniffi` 控制介面與 C ABI 像素介面） | `Screenshot`、`Screenshot Studio`、`Reader`、`Encoder` |

### 跨語言介面規則

- **控制與像素分流**：控制訊息、標註模型、設定與排版計畫透過 `uniffi` 綁定；大量像素走 C ABI，直接傳遞像素指標、尺寸、格式與列距，不複製影像。
- **記憶體所有權**：輸入與固定大小的輸出像素緩衝由呼叫端（Swift 端鎖定的 `IOSurface` 或原生緩衝）擁有，Rust 僅在當次呼叫期間借用指標，不得留存至返回之後；變動長度輸出（如編碼位元組流）由 Rust 分配並提供成對釋放函式，呼叫端使用完畢後必須歸還。
- **錯誤傳回**：`uniffi` 介面以型別化錯誤列舉回傳；C ABI 介面以明確狀態碼回傳（見 `core/include/screenshot_core.h`），嚴禁靜默忽略或強制終止行程。
- **禁止 panic 跨邊界**：所有 FFI 與 C ABI 進入點須於邊界內攔截 Rust 的 panic，轉換為錯誤碼傳回呼叫端，絕不得讓 panic 穿過語言邊界造成未定義行為或拖垮行程。

### 六種繪圖基本動作

`screenshot-model` 算好所有標註、陰影與樣式幾何並輸出繪圖指令清單；各平台端（macOS 及後續 Windows、Linux）只需實作以下六種基本動作，確保三平台輸出一致：

1. 填滿路徑
2. 描邊路徑
3. 畫圖
4. 畫文字
5. 模糊或像素化區域
6. 裁切

## 5. 專案結構

```text
screenshot/
├── VERSION
├── install.sh
├── spec/                         # 本資料夾的全部規格與示意圖
├── scripts/
│   └── release.sh                # 本機簽章、公證、發布
├── core/                         # Rust workspace（三平台共用核心）
│   ├── screenshot-model/
│   ├── screenshot-image/
│   ├── screenshot-codec/
│   ├── screenshot-text/
│   ├── screenshot-translate/
│   ├── screenshot-assistants/    # 獨立程式，不經過 FFI
│   ├── screenshot-store/
│   ├── screenshot-update/
│   └── screenshot-ffi/
├── macos/                        # SwiftPM（通用二進位 arm64 + x86_64，部署目標 macOS 26.0）
│   ├── Package.swift
│   ├── Sources/
│   │   ├── Screenshot/           # 常駐主程式（純 AppKit）
│   │   ├── ScreenshotStudio/     # 設定、編輯器、歷史（SwiftUI）
│   │   ├── Recorder/             # XPC 服務
│   │   ├── Reader/               # XPC 服務
│   │   ├── Encoder/              # XPC 服務
│   │   ├── Controls/             # 捷徑與控制中心的擴充元件
│   │   └── ScreenshotKit/        # 共用：XPC 協定、設定、在地化、Rust 橋接
│   ├── Tests/
│   ├── Resources/
│   └── scripts/build-app.sh
├── windows/                      # Cargo workspace，加上 C# 的設定視窗
│   ├── screenshot/               # 常駐主程式（Rust、Win32）
│   ├── studio/                   # 設定與首次引導（C#、WinUI 3）
│   ├── settings/                 # 共用：設定項目、行程之間的訊息
│   ├── output/                   # 共用：外觀、格式、檔名、背景圖片
│   ├── encoder/                  # 獨立程式：PNG 以外的格式
│   ├── updater/                  # 獨立程式：查詢、下載、核對、替換
│   ├── painter/                  # 標註的繪圖（Direct2D），並與 macOS 版比較
│   ├── displays/                 # 只給測試機用：排列虛擬螢幕
│   ├── setup/                    # 安裝檔與它的測試
│   └── scripts/
├── linux/                        # 後續平台
└── docs/
    └── releases/                 # 每個版本的說明
```

Windows 版的行程分工、實測結果與計畫見 [`WINDOWS.md`](WINDOWS.md)。

## 6. 記憶體規則

- 常駐行程 `Screenshot` 絕不連結 `SwiftUI`，重度或會殘留快取的工作一律交由短生命週期獨立行程執行。
- 跨行程像素一律透過 `IOSurface` 零複製共用，禁止在行程間序列化或複製完整點陣圖。
- 影像像素只在使用當下存在，選取完成、取消或輸出結束後立刻釋放凍結畫面與原圖緩衝。
- 核心裡 128 KB 以上的記憶體直接向系統借用、用完立刻歸還。系統的配置器會把釋放的大塊留著等下次使用，實測每次截圖因此多佔 40 MB 以上。
- 縮圖與凍結畫面直接以 `IOSurface` 顯示，不另外複製像素；縮圖上的按鈕等滑鼠移入才建立。
- 歷史只有磁碟上的檔案，每張截圖一個資料夾（`entry.json`、`image.png`、`marks.json`、預覽圖），不用資料庫：不需要索引、當機不會損壞、也不必常駐。縮圖一律以降採樣讀取，不把原圖常駐於記憶體。
- 復原與重做只保存指令清單，不保存點陣圖快照。
- 長截圖的像素放在對應到磁碟的暫存檔，不把完整拼接長圖留在記憶體。
- GIF 與動圖一律先由 `Recorder` 錄成硬體編碼影片檔，再由 `Encoder` 逐格轉換，不將所有影格載入記憶體。
- 錄影緩衝固定為 4 張 420v（5K 約 84 MB），為系統預設 8 張的一半；不使用 BGRA，同樣張數會多用 2.7 倍記憶體。
- 貼圖只保留顯示尺寸像素，關閉所有貼圖後立即釋放。
- 文字辨識把大畫面切成寬不超過 1248 px 的切塊，避免系統漏掉小字；同一個畫面的切塊大小都相同，同時最多讀兩塊，記憶體不隨畫面變大。
- `Vision` 為拉丁／西里爾、阿拉伯、天城等文字各備一個模型，第一次遇到（或誤認）該種文字時才編譯，每個要 12–27 秒；中文字在圖片邊緣被切掉一半就會被當成天城文。背景準備因此逐一讀過七種文字的樣本，之後任何圖片都在 0.2–1.5 秒內讀完（實測）。樣本一次一張，使用者的請求可以插在中間。

## 7. 效能與記憶體目標

| 項目 | 目標 | 目前依據 |
|---|---|---|
| 常駐閒置記憶體 | ≤ 25 MB | 實測：剛啟動 16.0–16.2 MB（1.0.0） |
| 閒置 CPU | 0%（不輪詢；僅更新檢查每 6 小時一次） | 目標值，待實測 |
| 按下快速鍵到可以選取 | p95 ≤ 100 ms | 實測（正式簽章的 App，三個螢幕共 3,700 萬像素）：滑鼠所在的螢幕中位數 59 ms、最慢 78 ms；全部螢幕中位數 110 ms |
| 完成一次截圖後 | 3 秒內回到原點 +5 MB 以內 | 實測參考：連續 60 張 5120×2880 結束後比原點多 0.8 MB（15.6 MB）；完整截圖流程待實測 |
| 連續 1,000 次截圖 | 記憶體增加 ≤ 5 MB | 實測（假畫面 5120×2880，每 0.4 秒一次）：200 次後比暖機後少 4 MB，沒有殘留物件；不間斷連拍 500 次多 11 MB 後持平 |
| 複製到剪貼簿（含圓角陰影）2560×1440／5120×2880 | ≤ 100 ms／≤ 200 ms | 實測（5120×2880）：合成並編碼 10 ms；由 5120×2880 畫面框選 1960×1280，從決定到剪貼簿、存檔與縮圖全部完成的中位數為 35 ms |
| 5K 60 fps 錄影的 `Recorder` | ≤ 90 MB | 實測（M5 Pro，`--diagnose recording`，40 秒）：全程 84–86 MB，開始時瞬間最高 190 MB，用掉單一核心的 9% |
| 連續錄影 2 小時 | 除了影片的索引，記憶體不增長：≤ 4 MB／小時 | 實測：錄一小時（60 fps 加聲音），由 17.8 MB 增至 19.6 MB，影片完整。系統的寫入器在結束前都把索引留在記憶體；單獨量它，每小時畫面最多 2.6 MB、聲音 0.9 MB |
| 關閉所有貼圖後 | 回到貼圖前 +2 MB 以內 | 目標值，待實測 |
| 安裝大小（通用二進位） | ≤ 30 MB | 實測：1.0.0 為 29.8 MB。程式以體積優先編譯（`-Osize`）且不輸出符號，否則會是 34 MB；圖示檔以 `assets/icon/pack-icns.py` 無損重新壓縮；建置時超過上限即失敗 |

實測皆出自 2026-12-29 之測試小程式（MacBook Pro M5 Pro 64 GB、macOS 27.2.1、Xcode 27.2，非最終產品）。

## 8. 回歸測試

記憶體量測一律以作業系統回報的 `physical footprint` 為唯一指標；每次提交皆執行回歸測試，超過門檻即不得合併。

| 測試項目 | 量測方式 | 門檻 | 執行環境 |
|---|---|---|---|
| 常駐閒置記憶體 | 啟動 `Screenshot` 靜置後讀取 `physical footprint` | ≤ 25 MB | 每次提交：GitHub macOS 26（Apple 晶片、Intel）、macOS 27 |
| 閒置 CPU | 避開每 6 小時更新檢查，靜置取樣常駐行程 CPU | 0%，無輪詢 | 每次提交：GitHub 三環境 |
| 單次截圖記憶體歸還 | 執行靜態截圖並輸出，3 秒後量測 `physical footprint` 差值 | ≤ 原點 +5 MB | 每次提交：GitHub 三環境（自家視窗）；含權限流程於實機 |
| 連續 1,000 次截圖 | 連續執行 1,000 次靜態截圖，比對起訖 `physical footprint` | 增幅 ≤ 5 MB | 每次提交：GitHub 三環境（自家視窗） |
| 輔助與 XPC 回收 | 觸發 `Screenshot Studio`、`Reader`、`Encoder`，確認於 3 秒／10 秒／完工後退出且常駐未增 | 行程完全退出，常駐無持續增長 | 每次提交：GitHub 三環境 |
| 快速鍵到可選取延遲 | 量測觸發至選取介面就緒的 p95 時間 | p95 ≤ 100 ms | 自家視窗於 GitHub 三環境；含螢幕錄製權限於實機 |
| 合成與剪貼簿耗時 | 量測 2560×1440 與 5120×2880 圓角陰影合成並寫入剪貼簿時間 | ≤ 100 ms／≤ 200 ms | 每次提交：GitHub 三環境 |
| 貼圖記憶體歸還 | 建立並關閉所有貼圖，比較貼圖前後 `physical footprint` | ≤ 貼圖前 +2 MB | 每次提交：GitHub 三環境 |
| 錄影緩衝與長時穩定 | 5K 60 fps 錄影量測緩衝與 `Recorder` 連續 2 小時 `physical footprint` 變化 | 緩衝 ≤ 90 MB；增幅 ≤ 4 MB／小時 | 本機實機（重大變更與發布前） |
| 通用二進位安裝大小 | 量測 arm64＋x86_64 完整 App 總大小 | ≤ 30 MB | 每次提交：GitHub 三環境 |

權限流程與 macOS 26 外觀另於 macOS 26 虛擬機實測（映像檔置於外接硬碟）。

## 9. 安全設計

### 行程權限與 entitlement（最小權限）

| 行程 | 隱私與系統權限 | 網路權限 | entitlement 與隔離邊界 |
|---|---|---|---|
| `Screenshot` | 必要僅「螢幕與系統錄音」；不申請麥克風與相機 | 不連網 | 強化執行環境；不要求系統控制權限（「自動捲動」預設關閉且開啟前明示） |
| `Screenshot Studio` | 無硬體與螢幕錄製權限 | 不連網（測試雲端連線時交由 `Reader`） | 強化執行環境；僅操作本機設定、歷史與使用者選定檔案 |
| `screenshot-updater` | 無硬體與螢幕錄製權限 | 僅連 GitHub 查詢與下載更新（可關閉自動檢查） | 強化執行環境；只替換簽章與自己相同 Team ID 的 App |
| `Recorder` | 螢幕與系統錄音（沿用主程式的授權）；麥克風、相機、輸入監控（僅按鍵顯示）用到才問 | 不連網 | 強化執行環境；唯一持有麥克風與相機權限之行程 |
| `Reader` | 無硬體與螢幕錄製權限 | 僅於雲端翻譯啟用時對外連線 | 強化執行環境＋App Sandbox，只給對外連線權限；只收 `IOSurface` 與文字設定，不能讀取使用者檔案 |
| `screenshot-assistants` | 無。macOS 會讓 App 啟動的程式沿用 App 的權限（例如螢幕錄製），所以它一啟動就先放棄，放棄不了就不啟動任何 agent | 自己不連網；它啟動的 agent 會連到所屬公司 | 強化執行環境；agent 沒有工具、在空資料夾中執行、只拿到必要的環境變數，細節見 [`TRANSLATION.md`](TRANSLATION.md) 第 8 節 |
| `Encoder` | 無硬體與螢幕錄製權限 | 不連網 | 強化執行環境＋App Sandbox，不給任何網路權限，由系統強制斷網；專責轉檔、拼接與外來圖片解碼 |
| `Controls` | 無 | 不連網 | 強化執行環境＋App Sandbox，不給任何權限；只能把固定的幾個網址交給主程式 |

### 核心安全規則

- **XPC 雙向簽章互驗**：`NSXPCConnection` 兩端皆以程式碼簽章要求（相同 Team ID 與預期 Bundle ID）互驗，拒絕未授權行程連線。服務端必須對每條連線個別設定，`NSXPCListener.service()` 不支援統一設定，呼叫會使服務閃退。
- **金鑰僅存鑰匙圈**：使用者自帶的雲端翻譯金鑰只存放於系統鑰匙圈，禁止寫入程式碼、設定檔、歷史記錄或日誌。由常駐程式讀出後隨單次請求交給 `Reader`，用完即丟棄。每把金鑰綁定它的網址，改了網址就拿不到；`Screenshot Studio` 只能請主程式代為測試、保存或移除，讀不到內容。
- **歷史資料夾權限 `0700`**：歷史儲存目錄一律設為 `0700`（僅擁有者可存取），並支援排除指定 App；歷史文字索引預設關閉。
- **外來圖片獨立解碼**：從檔案或剪貼簿載入的外來圖片一律送入無網路的 `Encoder` 解碼，將解析風險與常駐程式隔離。
- **不可還原遮蔽**：像素化、模糊與純色遮蔽對目標區域像素做不可逆處理，並於輸出時壓平圖層，不得殘留可還原原圖；另提供自動偵測電子郵件、電話、卡號、金鑰並一鍵遮蔽。
- **匯出移除中繼資料**：匯出圖片與影片預設移除中繼資料，避免外洩裝置或來源等敏感資訊。
- **自訂端點強制 HTTPS**：雲端翻譯自訂端點一律強制使用 HTTPS，僅本機位址例外；不跟隨轉址。
- **外來文字不可信**：截圖裡的字與模型的回應都可能是惡意內容。模型與 agent 沒有任何工具可用，回應只能是編號與文字，經長度、數字與占位符檢查後一律以純文字顯示。
- **簽章、公證與更新防護**：本機以 Apple Developer ID 憑證鏈與 Team ID 簽章、加時間戳記並完成公證；絕不關閉系統保護、不移除隔離標記、不停用函式庫驗證。下載更新後核對檔案大小、SHA-256、憑證鏈、Team ID、版本與 `io.github.zoefix.screenshot` 並拒絕降版，替換後自動重開；安裝與更新一律以 Bundle ID 與安裝路徑辨認，絕不用程式名稱結束行程或執行 `open -a Screenshot`。

## 10. 套件與授權

| 套件 | 授權 | 用途 |
|---|---|---|
| `uniffi` | MPL-2.0 | `screenshot-ffi` 控制介面綁定 |
| `zlib-rs` | Zlib | `screenshot-codec` PNG 壓縮 |
| `crc32fast` | MIT／Apache | `screenshot-codec` PNG 校驗碼 |
| `serde`、`serde_json` | MIT／Apache | `screenshot-update` 解析發布資訊；標註與歷史的檔案；翻譯的請求與回應 |
| `libc` | MIT／Apache | `screenshot-ffi` 直接向系統借用記憶體；`screenshot-image` 查詢磁碟剩餘空間 |
| `memmap2` | MIT／Apache | `screenshot-image` 長截圖的像素檔 |
| `png`、`gif` | MIT／Apache | 只在測試時解碼 PNG 與 GIF 作比對；GIF、WebP、APNG 動圖的配色與檔案由 `screenshot-codec` 自行產生 |
| `kurbo` | MIT／Apache | `screenshot-model` 幾何運算 |
| `libwebp`（經 `libwebp-sys`） | BSD（連結套件為 MIT） | `screenshot-codec` WebP 靜態與動圖編碼 |
| OpenCC 詞庫（資料，非程式庫） | Apache-2.0 | `screenshot-translate` 簡繁轉換與台灣用語 |

本專案採 MIT 授權，上表套件皆與 MIT 相容。明確排除 `gifski`（AGPL）與 `imagequant`（GPL），避免整體專案改變授權。

## 11. 驗證結果

| 項目 | 結果 |
|---|---|
| XPC 服務擷取螢幕時，權限是否算在 `Screenshot` 主程式名下 | **成立**（macOS 27.2.1，正式簽章）：放在 App 內的服務可直接以 `SCStream` 取得畫面與系統聲音，加上沙盒也可以 |
| 「按下快速鍵到可以選取」的總延遲 | **達標**：滑鼠所在的螢幕中位數 59 ms、最慢 78 ms |
| 相同簽章更新後，螢幕錄製權限是否保留 | **保留**：以同一憑證重新建置並替換多次，系統沒有再問 |
| `Encoder` 在沙盒中能否編碼並共用 `IOSurface` | **成立**：七種格式都已由正式簽章的 App 實測 |
| 更新版本後，`Vision` 文字辨識是否需重新準備 | **不需要**：快取依 Bundle ID 與 macOS 組建編號保存，重新簽章的新版本直接 0.2 秒讀完；仍在安裝、更新與系統更新後於背景確認一次 |
| 文字辨識的正確率 | 以 macOS 內建 App 的介面文字各約 2,800 行逐字比對，完全正確的行數：繁體中文由 84% 提高到 95%，簡體中文由 90% 提高到 96%；「的」由 67% 提高到 99% 有讀到。中英夾雜的句子由 43% 提高到 96%。沒有任何一行變差。`ScreenshotProbe reading` 可以重做整個螢幕的比對 |
| `Studio` 能否直接啟動沙盒內的 `Reader` 程式 | **成立**（正式簽章）：可讀取繼承的檔案，並與 XPC 服務共用已備妥的模型 |
| 翻譯的位置、速度與不該動的內容 | 60 張固定測試圖全部達標：譯文最慢 0.94 秒出現，文字行找到 99.4%，不翻譯的內容 0 處被改動，詳見 [`TRANSLATION.md`](TRANSLATION.md) 第 14 節 |
| `AVAssetWriter` 如何處理中斷的聲音 | **不看時間，直接接在前一段後面**（macOS 27.3）：中斷 12 秒，之後的聲音就全部早 12 秒，畫面也留在記憶體裡越積越多；中途換成別的取樣率則會變調。因此由 `SoundTrack` 補上靜音並統一格式，修正後同樣中斷 12 秒，記憶體一分鐘內回到原點 |
| 控制中心與「捷徑」的延伸功能能否沒有任何權限 | **成立**（正式簽章）：在沙盒中可以用網址叫起主程式，無論主程式是否已開啟；系統可索引全部 8 個動作 |
| 不啟用 App 的面板能否把鍵盤還給原本的視窗 | **成立**：`resignKey()` 之後 0.05 秒內，原本的視窗重新取得鍵盤 |
| 沙盒中的 `Reader` 能否以各種協定連接模型 | **成立**（正式簽章）：OpenAI Chat Completions、Responses 與 Anthropic Messages 三種協定都以真的模型完成翻譯，1.1–1.5 秒 |
| 透明的選取畫面能否接住滑鼠 | **要明說才行**：沒有凍結畫面時，選取範圍是全透明的，系統會把點按交給後面的視窗；把 `ignoresMouseEvents` 明確設為 `false` 之後就不會。自我檢查每次都會確認 |
| 同一頁內容捲動後，像素是否完全相同 | **不一定**（macOS 26.7，Intel）：顏色無法精確顯示時，系統會加上每次都不同的雜訊，每個色版最多差 1。因此接不上時會改用不受雜訊影響的加總再比一次，平常的速度不變 |
| `nonisolated(nonsending)` 能否一定回到原本的執行緒 | **不能**（Xcode 26.6 的最佳化）：之後的程式碼可能留在背景執行緒，Xcode 27 則正常。因此等待服務回覆時一律以 `isolation` 參數傳遞，自我檢查也會確認 |
| 系統的影音服務沒有回應時 | **沙盒程序會整個停擺**（macOS 27.3，負載很高時，連最小的測試程式也會），計時器與連線都不再有反應，持續約半分鐘，已經停擺的不會恢復。因此等待 `Encoder` 時每 5 秒確認它還在，15 秒沒有回應就結束它、換一個新的，最多換三次；`Recorder` 也一樣，準備與開始另有 30 秒的上限；若程序還在、只有工作停住，30 秒完全沒有用到處理器也會放棄。最後仍不成功就交付原始影片 |
| `Studio` 從選取畫面打開後能否立刻使用鍵盤 | **要由常駐程式帶到前面**（macOS 26.7）：`Studio` 啟動時沒有 Dock 圖示，系統會把它留在後面，也不理會它自己的要求；由使用者剛操作過的常駐程式呼叫 `activate()` 就可以 |
| 向系統索取 App 圖示要等多久 | **沒有上限**：`NSWorkspace.icon(forFile:)` 會等圖示服務回覆，而該服務在沒有顯示晶片的虛擬機上會當掉，視窗就永遠不出現。因此在背景索取，視窗不等它 |
| 錄影時能否自 `SCStream` 排除系統通知中心 | 待驗證；不支援時在介面說明限制，不承諾自動隱藏 |

`Screenshot --diagnose` 會在使用者的 Mac 上重做其中可以自動化的部分，CI 每次提交也會執行。
