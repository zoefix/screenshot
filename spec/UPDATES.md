# 發布、安裝與更新

本文件定義 Screenshot（macOS 版，最低系統版本 macOS 26.0，含 Intel 通用二進位）的發布流程、安裝腳本與 App 內更新規格。Windows 與 Linux 版本之後補上。

## 1. 發布來源與檔案

Screenshot 以 MIT 授權開源發布於 GitHub 儲存庫 `zoefix/screenshot`（尚未建立），版本號記錄於根目錄 `VERSION`，版本說明置於 `docs/releases/`。每次正式發布於 GitHub Releases 提供以下內容：

| 項目 | 規格 |
|---|---|
| 套件名稱與識別碼 | `Screenshot.app`，Bundle ID 為 `io.github.zoefix.screenshot` |
| 套件組成 | 主程式 `Screenshot`、`Contents/Helpers/` 內的 `Screenshot Studio`，以及 `Contents/XPCServices/` 內的 `Recorder`、`Reader`、`Encoder` |
| 發布壓縮檔 | `Screenshot-macOS.zip`（通用二進位 `arm64`＋`x86_64`，已簽章並釘上公證票證，安裝大小目標 ≤ 30 MB） |
| 校驗碼檔案 | `SHA256SUMS.txt`，每行格式為 `<sha256>  <檔名>`（亦接受 `sha256sum -b` 的 `*<檔名>` 寫法） |
| 更新查詢來源 | `GET https://api.github.com/repos/zoefix/screenshot/releases/latest`；草稿與預覽版絕不提供給更新流程 |
| 採用的回應欄位 | `tag_name`、`name`、`body`、`html_url`、`published_at`、`assets[].name`、`assets[].browser_download_url`、`assets[].size` |

## 2. 發布流程

簽章與公證僅在發布者本機 Mac 執行，私鑰絕不存放於 GitHub。`scripts/release.sh X.Y.Z` 依序執行完整發布流程；標籤等 Apple 核准後才建立，沒有公證的版本不會留下標籤：

| 步驟 | 執行位置 | 內容 | 失敗時處理 |
|---|---|---|---|
| 1. 發布前檢查 | 本機 | 確認版本號、文字、版本說明齊全，且要發布的提交已推送 | 補齊後重新執行 |
| 2. 自動測試 | GitHub | 於 macOS 26（Apple 晶片）、macOS 26（Intel）、macOS 27 執行完整測試與記憶體回歸測試 | 中止發布，修正問題並重新測試至全數成功 |
| 3. 建置套件 | 本機 | 以最新 SDK 建置部署目標 26.0 的通用二進位，並以 `vtool` 標記最新 SDK 版本 | 停止腳本並排查編譯或連結錯誤 |
| 4. 程式碼簽章 | 本機 | 以 Developer ID 憑證簽章（含主程式、輔助 App 與所有 XPC 服務），啟用強化執行環境與時間戳記 | 停止腳本，確認本機鑰匙圈憑證與環境變數 |
| 5. 送交公證 | 本機 | 上傳簽章後套件至 Apple 公證服務，等待上限 2 小時 | 逾時則停止，核准後以 `--resume` 接續；遭拒則依回報修正後重送 |
| 6. 釘上票證 | 本機 | 將 Apple 核准的公證票證釘上 `Screenshot.app` | 確認公證核准後重試釘票證，未完成不可打包 |
| 7. 本機驗證 | 本機 | 依序執行 `codesign --verify --deep --strict`、`xcrun stapler validate`、`spctl --assess` | 任一項失敗即中止發布並排查簽章或票證異常 |
| 8. 打包與校驗碼 | 本機 | 將已釘票證的 `Screenshot.app` 打包為 `Screenshot-macOS.zip`，並產生 `SHA256SUMS.txt` | 刪除半成品並重新打包，確認檔案大小符合門檻 |
| 9. 標籤與草稿 | 本機 → GitHub | 建立並推送 `vX.Y.Z` 標籤，建立或更新 GitHub Release 草稿，上傳兩個發布檔與版本說明 | 保留草稿，排查網路或權限問題後重試上傳 |
| 10. 公開發布 | 本機 → GitHub | 覆核草稿檔案與說明無誤後，將草稿轉為公開正式版 | 切回草稿並修正異常後再行發布 |

**公證逾時處理**：送交公證超過 2 小時仍未核准時，發布腳本立即中止並保留送出的套件，**絕不**上傳或公開未公證版本。待 Apple 核准後執行 `scripts/release.sh X.Y.Z --resume`，從釘上票證接續完成。

## 3. 發布前準備

- **簽章憑證**：Apple Developer ID 簽章憑證與私鑰僅存放於發布者本機鑰匙圈，不得存入儲存庫、設定檔或雲端 CI。
- **公證認證**：Apple 公證所需的認證資料以設定檔形式存放於本機鑰匙圈，不得寫入程式碼、腳本或設定檔。
- **環境變數指定**：發布腳本所需的憑證名稱與公證設定檔名稱均由本機環境變數指定，腳本亦不得將其印出於終端或日誌；本文件與公開設定一律不寫出任何人名、金鑰編號或設定檔名稱。
- **發布權限與版本**：本機具備發布至 `zoefix/screenshot` 的權限，且 `VERSION`、`CFBundleShortVersionString` 與 `docs/releases/` 對應版本說明皆已就緒。

## 4. 安裝腳本

一鍵安裝指令：`curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh`。因發布檔已完成簽章與公證，使用者亦可直接下載 `Screenshot-macOS.zip` 解壓開啟，不會遭系統封鎖。

| 參數／環境變數 | 說明 |
|---|---|
| `--version <版本>` | 安裝指定版本；未指定時安裝最新正式版 |
| `--dir <路徑>` | 指定安裝資料夾；未指定時安裝至 `/Applications`，沒有寫入權限時改用 `~/Applications` |
| `--no-launch` | 安裝完成後不自動啟動 `Screenshot` |
| `--uninstall` | 結束執行中的 `Screenshot` 並移除已安裝的 `Screenshot.app`，保留使用者資料 |
| `--purge` | 搭配 `--uninstall` 使用，一併清除本機設定與歷史資料 |
| `SCREENSHOT_DOWNLOAD_BASE` | 環境變數；指定鏡像下載基底網址，覆寫預設下載來源，僅接受 `https` 網址 |

**最低版本檢查與四種語言**：腳本啟動後依系統語系自動切換繁體中文、簡體中文、英文、日文（無法辨識時回退英文），並先檢查系統為 macOS 且版本 ≥ 26.0；低於 26.0 時顯示「需要 macOS 26 或更新版本」並結束。

**執行流程**：
1. 取得目標版本資訊，於使用者私人暫存資料夾下載 `Screenshot-macOS.zip` 與 `SHA256SUMS.txt`（檔案大小上限 300 MiB）。
2. 核對 SHA-256 校驗碼，不符立即刪除暫存並中止。
3. 解壓至暫存資料夾（拒絕絕對路徑與 `..` 路徑穿越），驗證 `Screenshot.app` 的 `CFBundleIdentifier` 為 `io.github.zoefix.screenshot`、版本號一致，並執行 `codesign --verify --deep --strict`（附上 Developer ID 憑證鏈與 Team ID 的簽章要求）與 `spctl --assess`。
4. 若目標位置已有執行中的 `Screenshot`，依第 9 節規則以 Bundle ID 與安裝路徑安全結束行程後移入新版並清理暫存。
5. **不得移除 `com.apple.quarantine`**：保留隔離標記與系統公證驗證結果，絕不清除隔離標記或建議關閉系統保護。
6. 未指定 `--no-launch` 時，以 `open -n` 搭配 `Screenshot.app` 完整路徑啟動。

## 5. 版本規則

- **目前版本**：macOS 讀取套件的 `CFBundleShortVersionString`。
- **格式與比較**：由 Rust 核心 `screenshot-update` 解析 `[v]MAJOR.MINOR.PATCH[-PRERELEASE]`。`(major, minor, patch)` 較大者為新版；同數字版本中，含 `-PRERELEASE` 後綴者較正式版舊。
- **異常與降版**：無法解析的版本號一律不觸發更新；安裝時嚴格要求目標版本高於目前版本，拒絕相同或較舊版本。
- **開發建置**：版本號為 `0.0.0` 時不進行自動檢查，僅在使用者手動要求檢查時執行。

## 6. 檢查時程與網路規則

| 項目 | 規則 |
|---|---|
| 關閉方式 | 設定項目 `autoCheckUpdates`（預設開啟）；關閉後停止所有自動背景檢查，僅保留使用者主動觸發的手動檢查 |
| 檢查時程 | 開啟時於啟動 30 秒後檢查一次，之後每 6 小時一次；閒置期間不輪詢 |
| 上次檢查紀錄 | 持久化保存上次成功檢查時間；重開時若距上次未滿 6 小時，等待滿 6 小時再檢查 |
| 手動與失敗行為 | 手動「檢查更新」一律可用並回報結果；自動檢查遇錯誤或 HTTP 403／429 頻率限制僅靜默記日誌，等下個 6 小時重試 |
| 請求標頭 | `Accept: application/vnd.github+json`、`X-GitHub-Api-Version: 2022-11-28`、`User-Agent: Screenshot/<目前版本> (macOS)`；不帶 Cookie、權杖或其他標頭 |
| 允許網域 | 僅限 `https`；初始網址與每次重新導向皆須屬於 `github.com`、`api.github.com`、`objects.githubusercontent.com`、`release-assets.githubusercontent.com`，否則中止 |
| 大小與逾時上限 | API 檢查逾時 15 秒、回應上限 2 MiB；下載資產上限 300 MiB 且須與 `assets[].size` 完全一致 |

第一版無自家伺服器、無帳號且無遙測；更新請求除上述標準 HTTP 標頭外不傳送任何使用者資料。

## 7. 狀態與介面

檢查狀態：`idle` → `checking` → `upToDate` | `available(release)` | `failed(reason)`。安裝狀態：`downloading(progress)` → `verifying` → `installing` → `relaunching` | `failed(reason)`。更新視窗與設定頁面置於輔助 App `Screenshot Studio`（最後一個視窗關閉 3 秒後結束），主程式 `Screenshot` 不連結 SwiftUI。

| 介面位置 | 呈現與行為 |
|---|---|
| 選單列選單 | 有未略過的新版本時，頂部顯示更新項目並附小型醒目圓點，點選開啟更新視窗 |
| 系統通知 | 透過 `UNUserNotificationCenter` 每版通知一次；首次發現更新時請求權限，遭拒則僅依賴 App 內提示；點擊開啟更新視窗 |
| 更新視窗 | 精簡原生視窗（寬約 460 pt），顯示圖示、新版標題、目前版本、可捲動更新說明（Markdown 轉富文字，不支援時顯示純文字，高度上限約 240 pt），按鈕為「略過此版」（左）、「稍後」與預設「安裝更新」；安裝時改為明確進度條，依序顯示下載百分比、驗證中、安裝中、重新啟動中 |
| 設定「關於」頁 | 顯示目前版本、狀態列、上次檢查時間、「檢查更新」按鈕，以及自動檢查開關與說明 |
| 完成提示 | 更新並重開後，新執行個體顯示一次更新完成提示 |

- **略過此版**：持久化記錄被略過的 `tag_name`；自動檢查不再主動提示該版本，但手動「檢查更新」仍會顯示供使用者選擇。
- **錯誤訊息**：所有失敗狀態皆須說明**具體原因**與**建議下一步**，並提供「重試」與「前往發布頁面」（開啟 `html_url`）。日誌僅記錄版本、結果與錯誤類別，不含個人資料。

## 8. 安裝更新的步驟

| 順序 | 階段 | 執行內容與失敗處理 |
|---|---|---|
| 1 | 前期檢查 | 驗證主程式套件父資料夾可寫入，且暫存資料夾與目標磁碟區有足夠空間；不符即中止並提示原因與「前往發布頁面」 |
| 2 | 下載 | 於使用者私人暫存資料夾下載 `Screenshot-macOS.zip` 與 `SHA256SUMS.txt`，嚴格套用第 6 節網域、HTTPS、300 MiB 與 `assets[].size` 規則 |
| 3 | 校驗 | 由 `screenshot-update` 以不區分大小寫的十六進位比對 SHA-256（支援 `*<檔名>` 格式）；不符立即刪除暫存並中止 |
| 4 | 解壓檢查 | 解壓至同一個私人暫存資料夾，拒絕絕對路徑、`..` 路徑穿越與越界符號連結；核對 `Screenshot.app` 的 `CFBundleIdentifier`（`io.github.zoefix.screenshot`）與 `CFBundleShortVersionString` 符合目標發布版本 |
| 5 | 簽章者檢查 | 對候選套件執行 `codesign --verify --deep --strict`，並以執行中主程式自己的 designated requirement 為準，驗證 Apple Developer ID 憑證鏈與 Team ID 完全一致；失敗即刪除暫存並中止 |
| 6 | 拒絕降版 | 依第 5 節規則確認候選版本嚴格高於目前執行中版本；小於或等於時刪除暫存並中止 |
| 7 | 進行中作業延後 | 若正在錄影（`Recorder`）或進行編輯與匯出，暫緩替換與重開，待錄影結束與編輯作業完成後再套用，絕不中斷進行中作業 |
| 8 | 替換 | 以主程式的 `Bundle.main.bundleURL` 為目標，於同磁碟區父資料夾建立暫存目錄暫放新套件，呼叫 `FileManager.replaceItemAt(_:withItemAt:)` 原子替換；**不移除 `com.apple.quarantine`**，完成後清理所有暫存檔 |
| 9 | 重開與退出 | 以參數陣列啟動獨立重開輔助程式（絕不以字串拼接方式傳遞不可信參數至指令），等待目前主程式 PID 結束後執行 `open -n` 啟動目標套件完整路徑；自主執行迴圈（非 `MainActor` task 或 main-dispatch work item 內）請求正常結束主程式與輔助行程，不強制終止，期間介面顯示 `relaunching` |

無論更新成功或失敗，私人暫存資料夾都必須徹底清理。

## 9. 名稱與系統 App 相同的處理

macOS 內建截圖工具同樣名為 `Screenshot.app`，程式名稱與本產品完全相同。若依程式名稱辨認行程或啟動程式，將誤關系統內建截圖工具，或啟動系統內建版而非本產品。

| 場景 | 禁止做法 | 正確做法 |
|---|---|---|
| 尋找與結束執行中行程 | 依程式名稱查詢或結束行程 | 一律比對 Bundle ID（`io.github.zoefix.screenshot`）與套件完整路徑 |
| 決定更新覆寫目標 | 假設固定資料夾或依名稱搜尋 | 一律使用執行中主程式的 `Bundle.main.bundleURL` |
| 安裝後或更新後啟動 | `open -a Screenshot` | 一律使用 `open -n` 搭配已驗證的 `Screenshot.app` 完整路徑 |
| 行程間連線驗證 | 依行程名稱信任連線對象 | `NSXPCConnection` 雙方以程式碼簽章要求互相驗證 |

## 10. 權限保留

- **固定簽章身分的好處**：macOS 依 Bundle ID 與程式碼簽章身分（Developer ID 憑證鏈＋Team ID）辨識已授權 App。以固定簽章身分進行原地替換更新時，既有的「螢幕與系統錄音」與選用權限理應自動保留，不會像臨時簽章般每次更新皆被視為新程式而失效。系統約每月仍會主動重問螢幕錄製權限（`com.apple.developer.persistent-content-capture` 僅提供遠端桌面類 App），更新流程須配合既有引導從容接續，不宣稱免重問。
- **更新後螢幕錄製權限保留（待驗證）**：須於 macOS 26 與 macOS 27 真機實測正式簽章版本原地更新後，螢幕錄製權限是否確實延續。
- **XPC 服務權限歸屬（待驗證）**：確認 XPC 服務擷取螢幕時權限是否算在主程式名下；若不成立，改由常駐主程式擷取並將畫面交給服務編碼。
- **更新後文字辨識準備時間（待驗證）**：確認更新版本後是否再次觸發初次 26–30 秒的模型準備時間；不論結果為何，安裝與更新完成後皆在背景先執行一次辨識。
- **macOS 27.3 權限要求流程（待驗證）**：確認正式版是否修正不跳授權視窗且清單未出現的狀況（FB25646769）；引導流程須支援手動加入與拖曳 App 圖示進入清單。

## 11. 測試

更新整合與重開回歸測試須將正式版更新器編譯至隔離的測試用套件並搭配本機模擬來源執行，絕不啟動或覆蓋本機已安裝的 `Screenshot.app`。`screenshot-update` 的版本解析與校驗邏輯另以 Rust 單元測試覆蓋，並於每次提交在 macOS 26（Apple 晶片）、macOS 26（Intel）、macOS 27 環境執行。

| 測試情境 | 驗證重點 |
|---|---|
| 成功更新 | 下載、校驗、解壓、簽章者驗證、非同步退出核准、原子替換、自動重開新版與一次性完成提示皆正常 |
| 校驗碼不符 | SHA-256 不一致時立即中止、刪除暫存、保留原版並回報明確原因與下一步 |
| 簽章者不同 | 以不同 Team ID 或無效 Developer ID 簽章的候選套件遭 designated requirement 檢查拒絕、清理暫存並保留原版 |
| 降版 | 候選版本小於或等於目前版本時遭拒絕、清理暫存並保留原版 |
| 磁碟空間不足 | 可用空間不足以寫入下載或解壓檔時中止、清理暫存、保留原版並顯示具體錯誤與下一步 |
| 資料夾不可寫入 | 套件父資料夾無寫入權限時中止、保留原版並顯示權限原因與「前往發布頁面」 |
| 下載中斷 | 傳輸中斷、逾時或實際位元組數不符 `assets[].size` 時中止、清理不完整檔案、維持原版並允許重試 |
| 路徑穿越與進行中作業 | 壓縮檔含絕對路徑或 `..` 時遭拒；錄影或編輯進行中時延後替換，不中斷作業 |

## 12. 安全摘要

| 類別 | 說明 |
|---|---|
| 能防：傳輸竄改與惡意鏡像 | 強制 `https`、網域白名單（含重新導向）、大小上限、`assets[].size` 與 SHA-256 校驗 |
| 能防：GitHub 帳號遭入侵後推送假更新 | 簽章私鑰僅存本機不放 GitHub；更新器以執行中主程式的 designated requirement 強制比對 Developer ID 憑證鏈與 Team ID，攻擊者無法簽出可安裝的版本 |
| 能防：降版重放攻擊 | 嚴格拒絕小於或等於目前版本的舊版已簽章套件 |
| 能防：路徑穿越與命令注入 | 解壓拒絕絕對路徑、`..` 與越界符號連結；外部程式一律以參數陣列呼叫，私人暫存資料夾用完即清 |
| 能防：削弱系統防護 | 保留公證與 `com.apple.quarantine`，不建議關閉系統保護、移除隔離標記或停用函式庫驗證；金鑰與認證不寫入程式碼、設定檔或日誌 |
| 不能防：簽章私鑰外洩或發布者本機失陷 | 攻擊者若取得發布者私鑰並使用高版本號，可簽出符合驗證的新版，須依憑證撤銷與公告處置 |
| 不能防：帳號遭入侵期間的首次安裝 | 安裝腳本與發布檔來自同一個儲存庫，兩者可能同時被換掉；已安裝的人不受影響，但新使用者可能裝到假版本。帳號須啟用硬體金鑰雙重驗證，並保護 `main` 分支 |
| 不能防：從非官方管道下載 | 更新器尚未介入，須靠 Apple 公證與 `SHA256SUMS.txt` 把關 |
| 不能防：本機高權限竄改與服務中斷 | 無法阻止本機管理員手動替換檔案，亦無法避免 GitHub 停機、頻率限制或不可信鏡像導致的下載失敗 |
