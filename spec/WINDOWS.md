# Windows 版

> 狀態：技術驗證與階段 1（截圖核心）完成，隨 1.1.0 發布。日期：2026-12-31。
> 功能行為以 [`FEATURES.md`](FEATURES.md) 為準，介面以 [`UI.md`](UI.md) 為準，本文只寫 Windows 不同的地方。
> 標示「實測」的數字，環境見第 4 節。標示「設計」的部分還沒有寫成程式，也就還沒有驗證。

## 1. 一頁看完

| 問題 | 結論 |
|---|---|
| 能不能和 macOS 版一樣快、一樣輕 | 能。4K 螢幕從按下快速鍵到可以選取，95% 在 34 ms 內（Windows 10 的做法約 100 ms，見 4.1），目標是 100 ms；閒置 5 MB，目標是 25 MB |
| 常駐程式怎麼寫 | Rust 直接呼叫 Win32，畫面交給系統的桌面視窗管理員（DWM）組合。不碰顯示卡，因為驅動程式會留下 67–100 MB |
| 設定、歷史與編輯器 | C# 加 WinUI 3，以 Native AOT 編譯並自帶執行環境，關窗即結束 |
| 標註會不會和 macOS 版一樣 | 會。九組對照圖的平均差異不到 0.8（滿分 255），遮蔽完全相同 |
| 能不能錄 5K 60 fps | 能，HEVC 與 AV1 都一張不掉；H.264 最多到 4K |
| 取字 | 系統內建的引擎不能用（繁體中文只有 56.5%，放大後最好也只有 68.4%），改帶開源模型，繁體中文 95.3%，和 macOS 版相當 |
| 最低版本 | Windows 10 22H2 與 Windows 11，x64 與 ARM64，功能相同；真機只驗證 Windows 11 |

## 2. 已確定的決策

| 項目 | 決定 | 理由 |
|---|---|---|
| 常駐程式 | Rust、Win32、`Windows.UI.Composition` | 閒置 5 MB、執行檔不到 1 MB，可以直接使用 `core/` |
| 設定、歷史、編輯器 | C# 加 WinUI 3，Native AOT、自帶執行環境 | 外觀就是系統原生。Rust 的 `windows-reactor` 快 64 ms、省 3 MB，但仍是預覽版，在 Windows 10 世代的系統上開不起視窗（實測） |
| 最低版本 | Windows 10 22H2 與 Windows 11，功能相同 | 台灣仍有 40.68% 的電腦是 Windows 10（StatCounter，2026-11），消費者安全更新到 2027-10-12 |
| 驗證範圍 | 真機只驗證 Windows 11。Windows 10 靠每次提交在同世代的 Windows Server 2022 上測試，下載頁與說明要寫明「沒有在 Windows 10 的真機上測過」 | Windows 10 的擷取做法在 Windows 11 的真機上也測得到，沒測到的是系統本身的差異 |
| 擷取 | Windows 11 用 `Windows.Graphics.Capture`，Windows 10 與被系統拒絕時用 GDI | Windows 10 關不掉擷取時的黃框，也有電腦會拒絕擷取服務 |
| 取字 | PP-OCRv6 small，隨安裝檔附上 | 一個模型讀四種語言，不必另裝語言套件，不需要 NPU，也不連網；安裝檔多約 26 MB |
| 離線翻譯 | 第一版沒有，沿用雲端模型、本機模型（Ollama、LM Studio）與助理 | Windows 沒有開放給其他程式的翻譯功能；簡繁互換由核心的詞庫處理，仍可離線 |
| 安裝 | 自己的安裝檔，每位使用者各自安裝，不需要系統管理員 | 套件身分（MSIX）反而會讓系統詢問黃框，見 4.3 |
| 更新 | 規則和 [`UPDATES.md`](UPDATES.md) 相同 | 同一套核心程式碼與測試 |
| 程式碼簽章 | 安裝檔用自己產生的憑證簽，不買憑證 | 免費，看得出檔案有沒有被改過。代價是 Windows 的警告和沒有簽章時一樣，見第 6 節 |

## 3. 架構

### 3.1 行程分工

分工原則和 macOS 版相同（[`ARCHITECTURE.md`](ARCHITECTURE.md) 第 2 節）：會留下記憶體的工作，一律放在用完就結束的行程。錄影的行程還沒有寫。

| 行程 | 職責 | 技術 | 對應 macOS |
|---|---|---|---|
| `Screenshot.exe`（常駐） | 通知區圖示、全域快速鍵、凍結與選取、就地標註、輸出樣式、PNG、剪貼簿、縮圖、貼圖 | Rust、Win32、`Windows.UI.Composition`、Direct2D、在處理器上執行的 Direct3D 11 | `Screenshot` |
| `Screenshot Studio.exe` | 設定、編輯器、歷史、修剪、首次引導、更新視窗 | C#、WinUI 3 | `Screenshot Studio` |
| `screenshot-recorder.exe` | 錄影、回溯錄影、麥克風、相機 | Rust、顯示卡、Media Foundation、WASAPI | `Recorder` |
| `screenshot-reader.exe` | 取字、QR 碼、翻譯 | Rust、RTen、核心 | `Reader` |
| `screenshot-encoder.exe` | PNG 以外的格式、有圖片或文字的外觀、外來圖片解碼、長截圖拼接；之後加上動圖 | Rust、WIC、核心 | `Encoder` |
| `screenshot-updater.exe` | 查詢、下載、核對、安裝更新 | Rust、核心 | `screenshot-updater` |
| `screenshot-assistants.exe` | 向使用者已登入的 agent 索取譯文 | 核心現有的程式 | `screenshot-assistants` |

- **行程之間**：由常駐程式啟動其他程式，訊息走它們的標準輸入與輸出。管線沒有名稱，別的程式連不上。和設定視窗之間是一行一個 JSON，格式在 `windows/settings/src/messages.rs`，兩邊用同一份範例測試（`spec/fixtures/windows/messages.json`）。單張圖片的像素也走管線；錄影的畫面太多，之後改用共用記憶體。
- **設定檔只有常駐程式能寫**：設定視窗送出想改的項目，由常駐程式檢查、寫入、立刻套用，再把結果送回去。檔案在 `%AppData%\Screenshot\settings.json`，名稱與數值和 macOS 版相同，只記下和預設不同的項目。
- **只有錄影程式連結 Media Foundation**：Windows N 版沒有這套元件，常駐程式若連結了它，連開都開不起來。錄影前先檢查，沒有就說明怎麼安裝。
- **錄影程式的名稱**（設計）：系統開始逐一詢問麥克風權限後，會顯示要求者的名稱，所以它的檔案說明也寫 Screenshot。

### 3.2 為什麼常駐程式不碰顯示卡

macOS 的常駐程式可以直接用系統的圖形框架，在 Windows 上照做會付出代價：

| 做法（實測，RTX 5060） | 建立裝置 | 用過之後留下的記憶體 |
|---|---|---|
| 顯示卡裝置 | 98–124 ms，每次都要 | 67–100 MB，直到程式結束 |
| 在處理器上執行的裝置（WARP） | 2 ms | 不受驅動程式影響 |

所以常駐程式只用 WARP，畫面的組合與動畫全部交給 DWM：凍結的畫面、變暗、框線、放大鏡、玻璃各是一個 `Windows.UI.Composition` 圖層，拖曳時只改位置，由 DWM 以螢幕更新率執行。這和 macOS 版使用 Core Animation 圖層的做法相同。

### 3.3 從快速鍵到可以選取

1. 平時就為每個螢幕備妥一個 `Windows.Graphics.Capture` 工作階段，畫面緩衝只有 8×8，不占記憶體。
2. 按下快速鍵，把緩衝換成螢幕大小並開始擷取，滑鼠所在的螢幕最先。
3. 第一張畫面到達就立刻結束工作階段，然後才顯示選取畫面。順序不能顛倒，否則系統會把下一張已經變暗的畫面寫進同一塊記憶體。
4. 350 ms 內沒有畫面，就改用 GDI 擷取，功能不變。
5. 選取結束後，在背景備妥下一個工作階段。

慢的部分全在「開啟工作階段」（約 50–70 ms，要詢問系統的擷取服務），從開始到第一張畫面只要 7–14 ms，所以預先準備是達標的關鍵。

**Windows 10 與拒絕擷取服務的電腦**一律用 GDI，按下快速鍵後先開始讀取桌面，其他準備工作在等待時才做。代價是比白色更亮的部分會變成白色。滑鼠所在的螢幕最先，一拍完就能開始選。

每個螢幕**一次讀完**，不分段。原型曾經分成四段同時讀，但系統是一個一個處理讀取要求的，分段只是互相等待。桌面進到繪圖記憶體為止，中位數／95%（ms，實測）：

| | 一次讀完 | 分兩段 | 分四段 |
|---|---|---|---|
| 實機，4K，同時有影片在轉檔 | 65–67／77–88 | 61–66／72–81 | 66–78／89–103 |
| 三台沒有顯示卡的虛擬機 | 18–30／26–46 | 33–44／58–64 | 69–86／98–126 |

### 3.4 選取中不能被打斷

連續使用 200 次的測試找到兩個平常看不出來的問題。兩個都已在原型修正，自我檢查每次也會故意製造這兩種情況。在實機上使用時又找到兩個，處理方式接在後面：

- **系統設定變更**：Windows 每次有設定改變都會通知所有程式，往往沒有人動過任何東西。原本程式會在 400 ms 後重新布置，正在進行的選取就被關掉。現在延到選取結束才處理，只有螢幕的位置、大小或縮放真的變了，才會取消選取。
- **鍵盤被別的程式拿走**：滑鼠仍然正常，所以看不出異狀，但按下的 Return 與字母會送進後面看不見的視窗。系統會通知，但那時鍵盤名義上還在我們手上，太早而無從處理，所以選取期間每 30 ms 看一次實際狀態，被拿走就拿回來。同一次選取被搶走超過五次就結束選取，不讓按鍵送錯地方。
- **中文與日文輸入法**：開著輸入法時，`S`、`F` 這些單鍵會被拿去選字。選取畫面不需要輸入文字，所以在那裡關掉輸入法。
- **有選單開著**：這時系統不把鍵盤交給任何程式，按下 Return 會選到後面看不見的選單項目。畫面已經凍結，選單也拍進去了，所以請那個選單關閉，再取得鍵盤。只在對方真的處於選單狀態時才這麼做。

前兩項修正後在 Windows 11 ARM 虛擬機連續使用五輪、共 1,000 次，其間鍵盤自然被搶走 7 次、系統設定自然變更 1 次，全部成功；修正前大約每一百多次就失敗一次。

使用者可以選擇用 Print Screen 開啟 Screenshot。Windows 11 平時把這個鍵交給剪取工具，改掉系統設定後約 50–170 ms 才放手，**在那之前登記的程式永遠收不到按鍵**，登記時也不會有任何錯誤（實測）。所以改完設定一秒後會再登記一次。關閉這個選項或結束程式時，系統設定會恢復原狀。

### 3.5 標註

`windows/painter` 以 Direct2D 實作核心的六種繪圖基本動作，在處理器上執行，x64 與 ARM64 的結果一模一樣。標註的幾何、復原與檔案格式都來自 `screenshot-model`，所以標註檔可以和 macOS 版互通。

- **螢幕上看到的就是輸出的圖片**：選取畫面、編輯器與輸出共用同一份繪圖程式。選取畫面每次只重畫有變動的部分，4K 螢幕上中位數 0.6 ms、95% 在 1.9 ms 內（實機）。自我檢查會畫上每一種標註，再把螢幕和圖片逐像素相比。
- **操作的規則只有一份**：`windows/marks` 把滑鼠與按鍵變成標註，不知道視窗的存在，選取畫面與編輯器都用它。每種工具上次用的樣式以和 macOS 版相同的格式記在設定裡。
- **在選取畫面上打字**：選取時關掉輸入法，單鍵才能當指令；開始輸入文字時再打開。還沒決定的字直接畫在文字裡，候選字列放在游標下方。這些訊息由系統直接送到視窗，不經過佇列，所以先收下，再依順序處理。
- **編輯器**：`windows/editor` 是編輯器的核心，負責開啟、標註、裁切、旋轉、縮放、外圍樣式與自動存檔，畫進設定程式的面板。設定程式關窗就結束，所以它可以使用顯示卡。

### 3.6 錄影

整條路都在顯示卡上：擷取 → 影像處理器轉成 NV12 → 硬體編碼 → 自己的分段 MP4 寫檔器（每秒一段）。

| 情況 | 編碼 |
|---|---|
| 兩邊都不超過 4096，而且不超過 4K 64 fps | H.264，到處都能播 |
| 超過其中一項 | HEVC |
| HEVC 也不行（AMD VCN 2.0、Intel Comet Lake 以前、第一代 Snapdragon X） | 縮成 3840×2160，用 H.264 |
| 使用者選「檔案最小」而且顯示卡支援 | AV1，並標明播放端的限制 |
| 沒有硬體編碼器 | 系統的軟體 H.264，並提示解析度與影格率的上限 |

- 能不能用，以「真的開啟並編出一張」為準。NVIDIA 的編碼器會先說可以，真正設定時才拒絕。
- 寫檔器要自己做：系統的寫檔器無法把 HEVC 寫成分段 MP4（實測，錯誤 `0xC00D36B4`），也只能放一條聲音，而系統聲音與麥克風要分軌。
- 一個行程只開一個編碼器（理由見第 6 節的 AV1）。
- 要自己設定 `MinUpdateInterval`，否則擷取會被限制在 60 fps，144 Hz 的螢幕上只剩約 50 fps。
- 系統聲音用 process loopback 並排除自己；短暫的缺口依時間戳補上靜音。聲音固定早約 40 ms，寫檔時要校正。
- 自己的控制列用 `WDA_EXCLUDEFROMCAPTURE` 排除；別的程式的視窗（例如通知）用 2026 年新增的 `SetWindowExclusionList`，舊版沒有這項功能時就不承諾。

### 3.7 取字

畫面切成最長 1280 px 的塊來找行，再逐行辨識。執行模型的程式庫用 RTen：純 Rust、直接編進程式，沒有額外的 DLL 與遙測。讀一個視窗比 ONNX Runtime 慢 0.5–0.8 秒，但私有記憶體只要 55 MB，後者要 683 MB。兩者讀出來的正確率完全相同，日後要換不影響結果。

### 3.8 C# 與核心

- 像素走 C ABI，以 `LibraryImport` 直接呼叫 `sc_*` 函式，不需要任何工具。設定視窗的預覽就是這樣畫的，和實際輸出用同一份程式。
- 編輯器與歷史走自己的一層 `windows/bridge`：少數幾個 C 函式，要求與回答都是 JSON，指標與長度都先檢查，任何錯誤都不會穿過去。原本打算用 `uniffi` 產生，但 C# 的產生器還不支援核心用的 0.33 版，等它的修改合併、再審一次外來的程式，都不如自己寫這幾個函式單純。

### 3.9 安裝、更新與簽章

完整規格在 [`UPDATES.md`](UPDATES.md) 第 13 節，這裡只列重點：

- 以 Inno Setup 製作安裝檔，x64 與 ARM64 各一份，裝在 `%LocalAppData%\Programs\Screenshot`，不需要系統管理員。
- macOS 版的保證是「GitHub 帳號被盜，也簽不出能安裝的更新」。Windows 版沒有 Apple 的憑證鏈可以依靠，所以發布時另外用離線保管的金鑰（Ed25519）簽 `SHA256SUMS.txt`，公鑰編進程式，核對後才安裝。
- 新版本完整解壓縮之後才關閉程式，用改名交換新舊檔案；任何一步失敗都會換回舊版並重新打開。
- 安裝檔另外用自己產生的憑證簽章，讓人看得出簽章之後有沒有被改過。Windows 不信任這張憑證，更新器也不依賴它，所以之後換成買來的憑證，不影響已安裝的版本。

### 3.10 安全

- 不要求系統管理員，也不請使用者以系統管理員執行。
- 啟動後第一件事是限制程式庫只能從系統資料夾載入，避免同一個資料夾裡的惡意 DLL 被帶進來（原型已有）。
- 雲端翻譯的金鑰放在 Windows 認證管理員，不寫進設定檔或日誌（設計）。
- 解碼外來圖片的 `screenshot-encoder.exe` 與連網的 `screenshot-reader.exe` 放進 AppContainer，前者不給網路（設計，階段 2 驗證）。
- 自我檢查會用自己的測試畫面蓋住桌面，圖片裡不會有使用者的內容。

## 4. 實測結果

| 環境 | 內容 |
|---|---|
| 實機 | Windows 11 26H1、Core Ultra 9 285H、64 GB、RTX 5060、3840×2160 200% 144 Hz（SDR）。量測時有其他程式在用，處理器占用約 21–36% |
| 虛擬機（GitHub） | Windows Server 2022（和 Windows 10 同世代）、Windows Server 2025、Windows 11 25H2 ARM；4 個虛擬處理器，沒有顯示卡，比任何人會用的電腦都慢 |

### 4.1 從快速鍵到可以選取

單位是毫秒，依序為中位數／95%／最慢。終點是凍結的畫面已經顯示、而且拿到鍵盤。

| 環境 | 擷取服務 | Windows 10 的做法 | 次數 |
|---|---|---|---|
| 實機，4K | 26／34／87 | 79／85／96（分四段） | 各 60 |
| 實機，4K，同時有影片在轉檔 | 35／55／69 | 91／103／108 | 各 60 |
| Windows 11 ARM 虛擬機 | 53／72／131 | 84／133／164 | 600 與 400 |
| Server 2025 虛擬機 | 56／72／87 | 88／134／165 | 各 200 |
| Server 2022 虛擬機 | 56／72／118 | 117／133／149 | 各 200 |

擷取服務最慢的一次是程式啟動後的第一次。虛擬機的數字是技術驗證時量的，當時 Windows 10 的做法還是分四段讀。在同一台忙碌的實機上交替比較，分四段的 95% 是 137–142 ms，一次讀完是 100–110 ms。

### 4.2 記憶體與閒置

| 項目 | 結果 |
|---|---|
| 閒置（實機） | 私有 4.7 MB，已提交 8.1 MB |
| 連續 60 次 4K 選取之後（實機） | 私有 10.8 MB，已提交 14.9 MB |
| 連續 1,000 次，含縮圖與剪貼簿（五台虛擬機，兩種做法） | 結束時私有最多多 0.4 MB、已提交最多多 2.9 MB，第 300 次之後幾乎不變；5,000 次全部成功 |
| 閒置時的處理器 | 4 秒內 0.0 ms |
| 執行檔 | 0.88 MB |

### 4.3 黃框與套件身分

| | 未打包 | 有套件身分（MSIX 或具外部位置的套件） |
|---|---|---|
| Windows 11（實機與 25H2） | 直接允許，不詢問，沒有框 | 跳出詢問，沒有人按就一直等（25H2） |
| Server 2022、2025 | 拒絕，框仍在 | 相同 |

框只出現在螢幕上，不會拍進圖片。所以 Windows 版不打包成 MSIX。

### 4.4 多螢幕與 HDR

- 四個螢幕（1080p 100%、4K 200%、1440p 150%、1080p 125%）同時凍結，兩種做法的每張圖都正確，用後 5–8 MB。系統的桌面管理員有時要好幾秒才放開畫面，所以截圖後的幾秒內會歸還三次；只做一次時，偶爾會留下 47 MB。
- 其中三個改成 HDR，兩種做法各 4 次、共 32 張圖，顏色都正確。
- 以半精度浮點擷取 1、4、10 倍的 80 nit 色塊，讀回來完全相同，所以「保留 HDR 亮度」做得到。GDI 最亮只到白色。
- 這台虛擬 HDR 環境的系統，偶爾會漏掉視窗的一次更新，兩種擷取方式都照實拍到。真的螢幕會不會這樣還不知道。

### 4.5 標註

九組標註和 macOS 版逐像素比較（480×320）：平均差異 0.000–0.787（滿分 255），明顯不同的像素 0–0.365%，都在圖形邊緣；遮蔽完全相同。文字各用自己系統的字型，不列入比較。

### 4.6 錄影（實機）

顯示卡編碼的速度上限，單位 fps。量測時另一個程式占用編碼器約 22%：

| | 4K | 5K | 8K |
|---|---|---|---|
| H.264 | 133 | 不行 | 不行 |
| HEVC | 104 | 66 | 30 |
| AV1 | 164 | 98 | 42 |

| 項目 | 結果 |
|---|---|
| 5K 60 fps HEVC，180 秒 | 10,800 張、0 張遺失，處理器 5.2%，私有記憶體最高 70.6 MB |
| 5K 60 fps AV1，12 秒 | 0 張遺失，處理器 5.6%，最高 69.8 MB |
| 真實的 4K 144 Hz 螢幕錄成 60 fps | 60.02 fps、0 張遺失，處理器 10%，最高 52.7 MB |
| 別的程式占用 43% 的編碼器，而且顯示卡滿載 | 5K HEVC 只剩 44–54 fps |
| 錄到一半被強制結束 | 一般 MP4 全部遺失；分段 MP4 只少 0.37 秒 |
| 聲音中斷 5 秒 | 補上 5.007 秒的靜音，前後的同步只差 2 ms |

### 4.7 設定視窗（實機，各 6 次）

| | 出現第一個畫面 | 私有記憶體 | 下載大小 |
|---|---|---|---|
| **C#，Native AOT（採用）** | 469 ms | 51.2 MB | 27.3 MB |
| C#，ReadyToRun | 547 ms | 53.8 MB | 83.0 MB |
| C#，一般編譯 | 800 ms | 57.1 MB | 69.7 MB |
| Rust，`windows-reactor` | 405 ms | 48.0 MB | 23.5 MB |

拖曳滑桿時每一步都是 7 ms，四種沒有差別。

上面是技術驗證時的比較。階段 1 真正的設定視窗：從選單點選到視窗出現 0.23–0.34 秒，內容畫好 0.44–0.55 秒，私有記憶體 45–46 MB；關閉後行程結束，沒有任何殘留（實機，12 次）。

### 4.8 取字

每種語言 1,094–1,510 行介面文字，完全正確的行數（%）：

| | 英文 | 繁體中文 | 簡體中文 | 日文 | 中英混合 |
|---|---|---|---|---|---|
| **PP-OCRv6 small（採用）** | 99.9 | 95.3 | 99.5 | 91.0 | 92.9 |
| PP-OCRv6 medium（模型多約 107 MB，慢約五倍） | 99.9 | 96.7 | 99.9 | 95.2 | 94.7 |
| PP-OCRv5 mobile | 98.5 | 87.3 | 96.7 | 80.5 | 78.0 |
| 系統內建（`Windows.Media.Ocr`） | 96.3 | 56.5 | 55.4 | 65.2 | 46.9 |
| 系統內建，圖片先放大到最有利的倍數 | 96.3 | 68.4 | 66.4 | 81.3 | 56.1 |

- 在實機讀一個視窗約 2.1–2.4 秒，整個 4K 螢幕（230 行）8.3 秒。量測時處理器時脈只有約 55%，閒置時應該更快，尚未重量。
- 新的 Windows AI 文字辨識需要 NPU，三台虛擬機都不能用，實機的 NPU 也低於微軟的要求，所以不採用。

### 4.9 成品（實機，同時有影片在轉檔，各 7 次的中位數）

單位 ms。從原始畫面開始，到圖片、縮圖或檔案完成：

| | 剪貼簿與縮圖 | 加上桌布背景 | PNG | JPEG | HEIC | PDF | TIFF | WebP |
|---|---|---|---|---|---|---|---|---|
| 3840×2160 | 73 | 314 | 36 | 203 | 748 | 389 | 460 | 1,120 |
| 5120×2880 | 95 | 356 | 47 | 311 | 1,065 | 642 | 934 | 1,918 |

存檔在背景進行，不會擋住下一次截圖。這台電腦沒有 AVIF 的編碼器，設定裡會標示無法使用。

## 5. 和 macOS 版不同的地方

| 項目 | macOS | Windows |
|---|---|---|
| 預設快速鍵 | `⌘⇧1`、`⌘⇧2` | `Ctrl+Shift+1`、`Ctrl+Shift+2` |
| 常駐位置 | 選單列 | 通知區 |
| 玻璃 | 系統玻璃 | 選取畫面自己由凍結的畫面算出模糊；設定視窗在 Windows 11 用 Mica，Windows 10 用純色 |
| 系統視窗的圓角 | 有 | Windows 11 有；Windows 10、佔滿螢幕的視窗、沒有顯示卡的電腦是直角，這時由程式加上圓角 |
| 裝置端翻譯 | 有 | 沒有，見第 2 節 |
| 透明影片、ProRes | HEVC 含透明、ProRes | 系統沒有編碼器；透明背景用動態 WebP 或 APNG |
| 保留 HDR 亮度 | 有 | Windows 11 有；Windows 10 的做法拍不到比白色更亮的部分 |
| 捷徑與控制中心 | 有 | 沒有對應的功能，提供 `screenshot:` 網址 |
| 自動捲動 | 要特別的權限 | 不需要權限，但控制不了以系統管理員執行的視窗 |

## 6. 未解決的風險

| 風險 | 目前知道的 | 做法 | 期限 |
|---|---|---|---|
| Windows 10 沒有在真機上測過 | 同世代的 Server 2022 每次提交都測，但那是沒有顯示卡的伺服器版，和一般電腦仍有差異 | 在下載頁與說明寫明，有人回報再處理 | 已決定接受 |
| Windows 10 的做法餘裕小 | 4K 螢幕加上影片轉檔時，95% 是 103–107 ms（4.1）。其中系統讀取桌面占 77–92 ms，程式自己的部分不到 5 ms；解析度越低越快 | 已改成一次讀完並提早開始。Desktop Duplication 要用到顯示卡，會讓常駐程式多占 67–100 MB（3.2），所以不採用 | 已處理，留意回報 |
| 有些電腦拒絕擷取服務 | 有人回報 26H2 直接回「拒絕存取」，加上套件身分也沒用，微軟沒有說明 | 截圖已有備援；錄影還沒有，要加上 Desktop Duplication | 階段 3 開始前 |
| 沒有真的 HDR 螢幕 | 只用虛擬螢幕測過，而且那裡的系統會漏掉視窗更新 | 找一台實機跑自我檢查 | 階段 5 前 |
| 錄影的記憶體緩慢增加 | 180 秒的測試每分鐘多 0.8 MB。照這個速度兩小時多 96 MB，超過目標；還分不出是暖機還是沒有歸還 | 連續錄影兩小時並找出來源 | 階段 3 |
| AV1 編碼器會當掉 | NVIDIA 的驅動程式，同一個行程連續開關多個 AV1 編碼器時，6 次有 4 次當掉；只開一個時沒有發生過 | 一個行程只開一個編碼器，AV1 不當預設 | 已避開 |
| 其他廠牌的編碼器 | Intel、AMD、Qualcomm 都沒有測過 | 照 3.6 的規則實際試編，不行就往下一種退 | 階段 3 |
| 自己簽章的安裝檔 | 對 Windows 來說和沒有簽章一樣：SmartScreen 每一版都會警告，開啟「智慧型應用程式控制」的電腦會直接擋下，防毒軟體也可能誤判 | README 與發布說明寫明怎麼繼續；有人回報誤判時送交微軟檢查。需要時再改用下表的其他方式 | 已決定接受 |
| 日文與夾雜英文的句子 | 91.0% 與 92.9%，英文詞之間的空格有時會不見（上游 #18553） | 由核心依字距補空格；不夠再把 medium 做成可選下載 | 階段 2 |
| 整個 4K 螢幕取字要 8 秒 | 在忙碌的電腦上量得 | 在閒置的電腦重量，先顯示讀好的部分 | 階段 2 |

**簽章的方式**（個人開發者）：

| 方式 | 費用 | 限制 |
|---|---|---|
| 自己產生的憑證（採用） | 免費 | 警告不會消失，也累積不了信譽 |
| Microsoft Store | 免費，由微軟簽章，沒有警告 | 要包成 MSIX，截圖時會先跳出詢問（4.3） |
| Azure Artifact Signing | 每月 9.99 美元 | 個人只開放美國與加拿大 |
| SignPath Foundation | 免費 | 不能包含非開源的元件；自帶的 Windows App Runtime 是微軟授權，要先寫信確認 |
| Certum 開源憑證 | 49 歐元起 | 接受哪些國家未確認 |
| 一般 OV 憑證 | 每年約 150–300 美元 | 金鑰要放在硬體裡；新憑證剛開始仍會警告 |

## 7. 分階段計畫與驗收標準

每個階段都是可以使用的完整版本，功能範圍和 [`FEATURES.md`](FEATURES.md) 同一階段相同，差異見第 5 節。每個階段都要通過：GitHub 三種環境的全部測試、Windows 11 真機的自我檢查（兩種擷取做法都要跑），以及下面的共同門檻。

| 共同門檻 | 目標 | 目前（實測） |
|---|---|---|
| 常駐程式閒置 | 私有 ≤ 25 MB，處理器 0% | 4.7 MB，0% |
| 快速鍵到可以選取（實機，兩種做法） | 95% ≤ 100 ms | 34 ms 與 85 ms；同時有影片在轉檔時是 55 ms 與 103–107 ms |
| 連續 1,000 次截圖 | 增加 ≤ 5 MB，沒有任何一次失敗 | 私有最多增加 0.4 MB，已提交最多 2.9 MB；五台虛擬機共 5,000 次沒有失敗 |
| 安裝檔 | ≤ 70 MB | x64 20.3 MB、ARM64 20.2 MB；階段 2 加上取字的模型後約 46 MB |

| 階段 | 內容 | 驗收標準 |
|---|---|---|
| 0 技術驗證 | 本文與 `windows/` 的原型 | 完成 |
| 1 截圖核心 | 區域、視窗、全螢幕、元素偵測、延時、取色、輸出樣式、剪貼簿與儲存、縮圖、設定視窗、首次引導、安裝與更新、四種語言 | 在 Windows 11 真機上，兩種擷取做法都通過自我檢查；下載頁寫明 Windows 10 沒有在真機上測過；5120×2880 複製到剪貼簿 ≤ 200 ms；多螢幕同時凍結；選單開著時也能截圖，按鍵不會送到後面；設定視窗 1 秒內出現，關閉後行程結束；安裝、更新、拒絕被竄改的更新、解除安裝都有自動測試 |
| 2 標註與整理 | 全部標註工具、遮蔽、貼圖、歷史、長截圖、取字、QR 碼、量尺、多區域 | 標註和 macOS 版平均差異 ≤ 1、明顯不同的像素 ≤ 0.6%，遮蔽完全相同；取字不低於 4.8 的數字；標註檔與歷史可以在兩個平台互相打開；關閉所有貼圖後回到原點 +2 MB |
| 3 錄影 | 錄製、聲音、相機、效果、修剪、所有格式、回溯錄影 | 5K 60 fps 錄 10 分鐘 0 張遺失；連續 2 小時每小時增加 ≤ 4 MB；強制結束時最多少 1 秒；聲音與畫面相差 ≤ 20 ms；拒絕擷取服務的電腦也能錄；至少在兩家廠牌的顯示卡上通過 |
| 4 翻譯 | 雲端、本機模型、助理、原位排版、詞彙表 | 通過 [`TRANSLATION.md`](TRANSLATION.md) 第 14 節的 60 張測試圖，裝置端翻譯的項目除外 |
| 5 打磨 | 朗讀程式、高對比、鍵盤操作、HDR、`screenshot:` 網址、語言校對 | 所有驗收項目通過；朗讀程式能完成一次截圖；在真的 HDR 螢幕上顏色正確 |

**階段 1 的驗收結果**（2026-12-31）

| 標準 | 結果 |
|---|---|
| Windows 11 真機通過自我檢查，兩種擷取做法 | 通過，各 40 次框選、十二個步驟與設定視窗 |
| 下載頁寫明 Windows 10 沒有在真機上測過 | README 已寫，四種語言 |
| 5120×2880 到剪貼簿 ≤ 200 ms | 95 ms，含縮圖（4.9） |
| 多螢幕同時凍結；選單開著也能截圖 | 通過，四個虛擬螢幕，含 HDR（4.4） |
| 設定視窗 1 秒內出現，關閉後行程結束 | 0.23–0.34 秒出現、0.44–0.55 秒畫好，沒有殘留（實機） |
| 安裝、更新、拒絕竄改、解除安裝都有自動測試 | 通過，x64 與 ARM64 各 102 項 |
| 上面的共同門檻 | 達到，只有一個例外：實機同時在轉檔影片時，Windows 10 的做法 95% 是 103–107 ms，超過 100 ms |
| 發布 | 隨 1.1.0 和 macOS 版一起發布；更新用的金鑰已經產生，安裝檔自己簽章（第 6 節） |

## 8. 程式的位置與自我檢查

| 位置 | 內容 |
|---|---|
| `windows/screenshot/` | 常駐程式：`app/` 一次截圖從頭到尾、`freeze/` 擷取、`overlay/` 選取畫面、`canvas/` 圖層、`thumbnail/` 縮圖、`resident/` 通知區與快速鍵、`diagnose/` 自我檢查 |
| `windows/studio/` | 設定視窗與首次引導（C#） |
| `windows/settings/` | 所有設定項目，以及行程之間的訊息 |
| `windows/output/`、`windows/encoder/` | 把截圖做成成品：外觀、格式、檔名；PNG 以外的格式由編碼程式處理 |
| `windows/updater/`、`windows/setup/` | 更新與安裝檔，規格在 [`UPDATES.md`](UPDATES.md) 第 13 節 |
| `windows/marks/`、`windows/painter/`、`spec/fixtures/marks/` | 標註的操作與繪圖，以及和 macOS 版的比較 |
| `windows/editor/`、`windows/bridge/` | 編輯器的核心，以及設定程式（C#）呼叫 Rust 的入口 |
| `windows/reading/`、`windows/reader/` | 圖片裡的文字：整理、選取與敏感資訊；辨識用的程式 |
| `windows/displays/`、`windows/scripts/` | 只給測試機使用：虛擬螢幕、收拾桌面、收集授權條款 |
| `spec/strings/windows/` | Windows 專用的文字；同名的鍵會取代共用的那一份 |

在 Windows 上建置（Rust、.NET SDK 10、Visual Studio 的 C++ 工具）。設定視窗是一個資料夾，放在 `Screenshot.exe` 旁邊，名稱是 `Studio`：

```powershell
cargo build --release --manifest-path windows/Cargo.toml
cargo build --release --manifest-path core/Cargo.toml --package screenshot-ffi
cd windows/studio
dotnet publish App -c Release -r win-x64 -p:Platform=x64 -o ..\target\release\Studio
```

自我檢查會啟動另一份程式，像人一樣操作，再核對螢幕、剪貼簿、檔案與記憶體。進行時會移動滑鼠、按下按鍵，請先不要使用電腦。它用自己的設定檔，不碰使用者的。

```powershell
windows\target\release\Screenshot.exe --diagnose --rounds 10
```

每一輪都框選同一塊範圍並複製；接著在每個螢幕各走一遍十二個步驟：元件、視窗、整個螢幕、重複上次的範圍、存成檔案、縮圖的按鈕、把縮圖拖到別的程式、按鍵說明、取色、輸入尺寸、選單開著時截圖、延時截圖。最後打開設定視窗兩次，量它多久出現，並確認關閉後行程真的結束。

| 選項 | 作用 |
|---|---|
| `--rounds 10` | 框選幾次 |
| `--without-tour` | 不做後面的步驟 |
| `--only <文字>` | 只做名稱裡有這段文字的步驟 |
| `--plain` | 改用 Windows 10 的做法 |
| `--without-copying` | 不動剪貼簿 |
| `--pictures <資料夾>` | 留下每一步的圖片 |
| `--folder <資料夾>` | 暫存檔放在這裡，而不是系統的暫存資料夾 |
| `--with-system` | 另外測試接管 Print Screen 與隱藏桌面圖示。會短暫更改 Windows 的設定，只給測試機用 |
| `--with-share-panel` | 另外打開系統的分享面板。那是 Windows 的視窗，會顯示使用者的聯絡人，只給測試機用 |

設定視窗也能檢查自己：`Screenshot Studio.exe --pictures <資料夾>` 會拍下每一頁、每種狀態、四種語言與深淺色，並列出放不下的文字與沒有名稱的控制項。`--only <名稱的一部分>` 只拍其中幾張。

CI 的 Windows 檢查寫在 `.github/workflows/windows.yml`：三種環境各自編譯、測試，用兩種做法各跑一次自我檢查；另有四個虛擬螢幕（含 HDR）的檢查，以及三台機器上的安裝檔（x64、ARM64，和 Windows 10 同世代的 Server 2022）：拍設定視窗、第一次打開、安裝、更新、復原與移除。推送到 `try-windows/` 開頭的分支時，只跑這一份。

## 9. 主要查證來源（2026-12-30）

- 擷取與黃框：[`IsBorderRequired`](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscapturesession.isborderrequired)、[`RequestAccessAsync`](https://learn.microsoft.com/en-us/uwp/api/windows.graphics.capture.graphicscaptureaccess.requestaccessasync)；拒絕擷取的回報：[Serein #1205](https://github.com/ViceVerse-cz/Serein/issues/1205)、[Penumbra #2](https://github.com/Coldtea233/Penumbra/pull/2)
- 版本與支援：[Windows 11](https://learn.microsoft.com/en-us/windows/release-health/windows11-release-information)、[Windows 10](https://learn.microsoft.com/en-us/windows/release-health/release-information)、[延長安全更新](https://www.microsoft.com/en-us/windows/extended-security-updates)、[StatCounter](https://gs.statcounter.com/windows-version-market-share/desktop/worldwide)
- 設定視窗：[Windows App SDK 的版本](https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/release-channels)、[自帶執行環境](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/self-contained-deploy/deploy-self-contained-apps)
- 錄影：[H.265 與 AV1 的支援](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/supported-codecs)、[MP4 寫檔器](https://learn.microsoft.com/en-us/windows/win32/medfound/mpeg-4-file-sink)、[`MinUpdateInterval` 的限制](https://github.com/obsproject/obs-studio/pull/12759)、[AMD](https://github.com/GPUOpen-LibrariesAndSDKs/AMF/wiki/GPU-and-APU-HW-Features-and-Support) 與 [Intel](https://github.com/intel/media-driver/blob/master/docs/media_features.md) 的編碼上限、[桌面程式的麥克風權限](https://learn.microsoft.com/en-us/windows/client-management/manage-desktop-app-privacy-access)
- 取字：[PP-OCRv6](https://github.com/PaddlePaddle/PaddleOCR/blob/main/docs/version3.x/algorithm/PP-OCRv6/PP-OCRv6.en.md)（Apache-2.0）、[空格遺失的問題](https://github.com/PaddlePaddle/PaddleOCR/issues/18553)、[Windows AI API](https://learn.microsoft.com/en-us/windows/ai/apis/)
- 簽章與警告：[SmartScreen](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/smartscreen-reputation)、[簽章的選項](https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/code-signing-options)、[Azure Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/quickstart)、[SignPath](https://signpath.org/terms)、[Certum](https://shop.certum.eu/)
