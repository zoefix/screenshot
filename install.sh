#!/bin/sh
# Installs Screenshot on macOS 26 and later.
#
#   curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh
#
# Options (pass after `sh -s --`):
#   --version X.Y.Z   install this release instead of the latest
#   --dir PATH        install into PATH instead of /Applications, or ~/Applications when that is not writable
#   --no-launch       do not open the app after installing
#   --uninstall       remove the app, but keep settings and history
#   --purge           with --uninstall, also remove settings, caches and history
#
# Environment:
#   SCREENSHOT_DOWNLOAD_BASE   https address of a mirror that has the files of a release

set -eu

REPO="zoefix/screenshot"
APP="Screenshot.app"
BUNDLE_ID="io.github.zoefix.screenshot"
# The Apple developer team that signs every release.
TEAM_ID="6ZFGXDJSXR"
ASSET="Screenshot-macOS.zip"
CHECKSUMS="SHA256SUMS.txt"
MIN_MACOS=26
MAX_SIZE=314572800

main() {
    unset CDPATH
    choose_texts
    version=""
    dest=""
    launch=1
    action="install"
    purge=0

    while [ $# -gt 0 ]; do
        case "$1" in
            --version) [ -n "${2:-}" ] || fail "$T_BAD_ARGS$T_COLON$1"; version="${2#v}"; shift 2 ;;
            --dir) [ -n "${2:-}" ] || fail "$T_BAD_ARGS$T_COLON$1"; dest="$2"; shift 2 ;;
            --no-launch) launch=0; shift ;;
            --uninstall) action="uninstall"; shift ;;
            --purge) purge=1; shift ;;
            -h|--help) usage; exit 0 ;;
            *) fail "$T_BAD_ARGS$T_COLON$1" ;;
        esac
    done

    case "$(uname -s)" in
        Darwin) ;;
        Linux) fail "$T_NO_LINUX" ;;
        MINGW*|MSYS*|CYGWIN*|Windows*) fail "$T_NO_WINDOWS" ;;
        *) fail "$T_ONLY_MACOS" ;;
    esac
    : "${HOME:?}"

    if [ "$action" = "uninstall" ]; then
        uninstall_app
    else
        [ "$purge" -eq 0 ] || fail "$T_BAD_ARGS$T_COLON--purge"
        install_app
    fi
}

install_app() {
    major="$(sw_vers -productVersion | cut -d. -f1)"
    [ "$major" -ge "$MIN_MACOS" ] 2>/dev/null || fail "$T_OLD_MACOS"
    [ -n "$dest" ] || dest="$(usual_place)"
    title
    find_release

    tmp="$(mktemp -d "${TMPDIR:-/tmp}/screenshot-install.XXXXXX")"
    trap 'rm -rf "$tmp"' EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM HUP

    step "$T_DOWNLOADING${version:+ $version}"
    fetch_archive
    step "$T_VERIFYING"
    unpack_archive
    check_app "$tmp/unpacked/$APP"
    step "$T_INSTALLING"
    place_app "$tmp/unpacked/$APP"

    done_line "$T_DONE $(plist_value CFBundleShortVersionString "$target") → $target"
    if [ "$launch" -eq 1 ]; then
        if open_app; then hint "$T_LAUNCHED"; else hint "$T_OPEN_YOURSELF"; fi
    fi
    hint "$T_NEXT_TIME"
}

# Where the app already is, or else where apps belong.
usual_place() {
    for place in "/Applications" "$HOME/Applications"; do
        if is_ours "$place/$APP"; then
            echo "$place"
            return
        fi
    done
    if [ -w "/Applications" ]; then echo "/Applications"; else echo "$HOME/Applications"; fi
}

# Settles on one release, so that all files come from the same one even if a new one appears meanwhile.
find_release() {
    base="${SCREENSHOT_DOWNLOAD_BASE:-}"
    case "$base" in
        ""|https://*) ;;
        *) fail "$T_BAD_MIRROR" ;;
    esac
    if [ -z "$base" ] && [ -z "$version" ]; then
        page="$(fetch --silent --head --max-time 60 --output /dev/null --write-out '%{url_effective}' \
            "https://github.com/$REPO/releases/latest")" || fail "$T_DOWNLOAD_FAILED"
        case "$page" in
            */releases/tag/v*) version="${page##*/v}" ;;
            *) fail "$T_DOWNLOAD_FAILED" ;;
        esac
    fi
    case "$version" in
        *[!0-9.]*|.*|*.|*..*) fail "$T_BAD_ARGS$T_COLON--version $version" ;;
    esac
    [ -n "$base" ] || base="https://github.com/$REPO/releases/download/v$version"
    base="${base%/}"
}

fetch_archive() {
    download "$CHECKSUMS"
    expected="$(awk -v file="$ASSET" '$2 == file || $2 == "*" file { print tolower($1); exit }' "$tmp/$CHECKSUMS")"
    [ -n "$expected" ] || fail "$T_NO_CHECKSUM"
    attempt=1
    while :; do
        download "$ASSET" progress
        actual="$(shasum -a 256 "$tmp/$ASSET" | awk '{ print $1 }')"
        if [ "$actual" = "$expected" ]; then return; fi
        [ "$attempt" -lt 3 ] || fail "$T_BAD_CHECKSUM"
        hint "$T_RETRYING"
        attempt=$((attempt + 1))
    done
}

download() {
    meter="--silent"
    if [ "${2:-}" = "progress" ] && [ -t 2 ]; then meter="--progress-bar"; fi
    fetch "$meter" --speed-limit 1024 --speed-time 60 --max-filesize "$MAX_SIZE" --output "$tmp/$1" "$base/$1" \
        || fail "$T_DOWNLOAD_FAILED$T_COLON$base/$1
    $T_MIRROR_HINT"
}

# Never anything but https, not even after a redirect. Connections that break are tried again.
fetch() {
    curl --fail --location --show-error --proto '=https' --proto-redir '=https' --tlsv1.2 \
        --connect-timeout 15 --retry 3 --retry-delay 2 --retry-all-errors "$@"
}

# Looks at the list before anything is written: every file has to be inside the app, and the app has no links.
unpack_archive() {
    zipinfo "$tmp/$ASSET" >"$tmp/list" 2>/dev/null || fail "$T_BAD_ARCHIVE"
    zipinfo -1 "$tmp/$ASSET" >"$tmp/names" 2>/dev/null || fail "$T_BAD_ARCHIVE"
    if grep -q '^l' "$tmp/list" || grep -qv "^$APP/" "$tmp/names" || grep -qE '(^|/)\.\.(/|$)' "$tmp/names"; then
        fail "$T_BAD_ARCHIVE"
    fi
    ditto -x -k "$tmp/$ASSET" "$tmp/unpacked" || fail "$T_BAD_ARCHIVE"
}

# Only the team's own releases, approved by Apple, get any further.
check_app() {
    is_ours "$1" || fail "$T_BAD_ARCHIVE"
    if [ -n "$version" ] && [ "$(plist_value CFBundleShortVersionString "$1")" != "$version" ]; then
        fail "$T_BAD_ARCHIVE"
    fi
    requirement="identifier \"$BUNDLE_ID\" and anchor apple generic"
    requirement="$requirement and certificate 1[field.1.2.840.113635.100.6.2.6]"
    requirement="$requirement and certificate leaf[field.1.2.840.113635.100.6.1.13]"
    requirement="$requirement and certificate leaf[subject.OU] = \"$TEAM_ID\""
    codesign --verify --deep --strict -R "=$requirement" "$1" >/dev/null 2>&1 || fail "$T_BAD_SIGNATURE"
    spctl --assess --type execute "$1" >/dev/null 2>&1 || fail "$T_BAD_SIGNATURE"
}

# Puts the new app next to the old one first, so that there is an app at any time. A mark that the system uses for
# downloaded files stays on it.
place_app() {
    mkdir -p "$dest" 2>/dev/null || fail "$T_NOT_WRITABLE$T_COLON$dest"
    folder="$(cd "$dest" 2>/dev/null && pwd -P)" || fail "$T_NOT_WRITABLE$T_COLON$dest"
    [ -w "$folder" ] || fail "$T_NOT_WRITABLE$T_COLON$folder"
    target="$folder/$APP"
    if [ -e "$target" ]; then
        is_ours "$target" || fail "$T_OTHER_APP$T_COLON$target"
        quit_running "$target"
    fi

    fresh="$folder/.$APP.new"
    previous="$folder/.$APP.previous"
    rm -rf "$fresh" "$previous"
    if ! ditto "$1" "$fresh"; then
        rm -rf "$fresh"
        fail "$T_NOT_WRITABLE$T_COLON$folder"
    fi
    # Nothing may interrupt the exchange.
    trap '' INT TERM HUP
    if [ -e "$target" ] && ! mv "$target" "$previous"; then
        rm -rf "$fresh"
        refuse_change "$target"
    fi
    if ! mv "$fresh" "$target"; then
        if [ -e "$previous" ]; then mv "$previous" "$target"; fi
        rm -rf "$fresh"
        fail "$T_NOT_WRITABLE$T_COLON$folder"
    fi
    rm -rf "$previous" 2>/dev/null || true
}

# macOS lets a program change other apps only once the user has allowed it.
refuse_change() {
    fail "$T_NOT_WRITABLE$T_COLON$1
    $T_ALLOW"
}

# By its full path: opening "Screenshot" by name starts the one that comes with macOS. The system may refuse for a
# moment after the old copy has quit.
open_app() {
    attempt=1
    until open -n "$target" 2>/dev/null; do
        [ "$attempt" -lt 10 ] || return 1
        attempt=$((attempt + 1))
        sleep 0.5
    done
}

uninstall_app() {
    title
    step "$T_UNINSTALLING"
    removed=0
    for place in "$dest" "/Applications" "$HOME/Applications"; do
        if [ -z "$place" ] || ! is_ours "$place/$APP"; then continue; fi
        target="$(cd "$place" && pwd -P)/$APP"
        quit_running "$target"
        rm -rf "$target" 2>/dev/null || refuse_change "$target"
        removed=1
    done
    if [ "$purge" -eq 1 ]; then purge_data; fi

    if [ "$removed" -eq 1 ]; then done_line "$T_UNINSTALLED"; else done_line "$T_NOT_INSTALLED"; fi
    if [ "$purge" -eq 1 ]; then hint "$T_PURGED"; else hint "$T_KEPT"; fi
}

purge_data() {
    library="$HOME/Library"
    for id in "$BUNDLE_ID" "$BUNDLE_ID.studio" "$BUNDLE_ID.encoder"; do
        defaults delete "$id" >/dev/null 2>&1 || true
        rm -rf "$library/Preferences/$id.plist" "$library/Caches/$id" "$library/HTTPStorages/$id" \
            "$library/Saved Application State/$id.savedState" "$library/Containers/$id" 2>/dev/null || true
    done
    rm -rf "$library/Application Support/Screenshot"
}

# Other apps may be called Screenshot as well.
is_ours() { [ "$(plist_value CFBundleIdentifier "$1")" = "$BUNDLE_ID" ]; }

plist_value() { plutil -extract "$1" raw "$2/Contents/Info.plist" 2>/dev/null || true; }

# Asks the app at $1 to quit, together with its settings window, and waits. Never forces it.
quit_running() {
    running="$(ask_to_quit "$1")"
    waited=0
    for process in $running; do
        while kill -0 "$process" 2>/dev/null; do
            [ "$waited" -lt 60 ] || fail "$T_STILL_RUNNING"
            waited=$((waited + 1))
            sleep 0.25
        done
    done
}

# Prints the processes it asked. They are found by identifier and path, never by name.
ask_to_quit() {
    osascript -l JavaScript - "$BUNDLE_ID" "$1" <<'SCRIPT' 2>/dev/null || true
ObjC.import('AppKit')

function run([identifier, path]) {
    const copies = [
        [identifier, path],
        [identifier + '.studio', path + '/Contents/Helpers/Screenshot Studio.app'],
    ]
    const asked = []
    for (const [id, place] of copies) {
        const apps = $.NSRunningApplication.runningApplicationsWithBundleIdentifier(id)
        for (let index = 0; index < apps.count; index++) {
            const app = apps.objectAtIndex(index)
            if (app.bundleURL.isNil() || app.bundleURL.path.js !== place) continue
            asked.push(app.processIdentifier)
            app.terminate
        }
    }
    return asked.join(' ')
}
SCRIPT
}

usage() {
    cat <<USAGE
Installs Screenshot on macOS $MIN_MACOS and later.

  --version X.Y.Z   install this release instead of the latest
  --dir PATH        install into PATH instead of /Applications, or ~/Applications when that is not writable
  --no-launch       do not open the app after installing
  --uninstall       remove the app, but keep settings and history
  --purge           with --uninstall, also remove settings, caches and history

SCREENSHOT_DOWNLOAD_BASE can name the https address of a mirror that has the files of a release.
USAGE
}

language() {
    for value in "${LC_ALL:-}" "${LC_MESSAGES:-}" "${LANG:-}"; do
        case "$value" in
            ""|C|C.*|POSIX) ;;
            *) echo "$value"; return ;;
        esac
    done
    defaults read -g AppleLanguages 2>/dev/null | sed -n 's/^ *"\{0,1\}\([A-Za-z][A-Za-z-]*\).*/\1/p' | sed -n '1p'
}

choose_texts() {
    if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
        BOLD="$(printf '\033[1m')"; DIM="$(printf '\033[2m')"; GREEN="$(printf '\033[32m')"
        RED="$(printf '\033[31m')"; CYAN="$(printf '\033[36m')"; RESET="$(printf '\033[0m')"
    else
        BOLD=""; DIM=""; GREEN=""; RED=""; CYAN=""; RESET=""
    fi

    case "$(language)" in
        zh_TW*|zh_HK*|zh_MO*|zh-Hant*|zh_Hant*)
            T_DOWNLOADING="下載 Screenshot"; T_VERIFYING="檢查檔案與簽章"; T_INSTALLING="安裝"
            T_DONE="已安裝 Screenshot"; T_LAUNCHED="Screenshot 已經啟動，圖示在選單列右側。"
            T_OPEN_YOURSELF="Screenshot 沒有自動啟動，請從上面的位置開啟。"
            T_NEXT_TIME="之後有新版本時，可以直接在 Screenshot 裡更新。"
            T_UNINSTALLING="移除 Screenshot"; T_UNINSTALLED="已移除 Screenshot"
            T_NOT_INSTALLED="沒有找到安裝好的 Screenshot"
            T_KEPT="設定與歷史記錄都還在。要一起清除，請再執行一次並加上 --purge。"
            T_PURGED="設定、暫存檔與歷史記錄也已清除。"
            T_NO_LINUX="Linux 版還沒有推出，目前只有 macOS 版。"
            T_NO_WINDOWS="Windows 版還沒有推出，目前只有 macOS 版。"
            T_ONLY_MACOS="目前只有 macOS 版。"; T_OLD_MACOS="需要 macOS 26 或更新版本"
            T_COLON="："; T_BAD_ARGS="參數有誤或不完整"
            T_BAD_MIRROR="SCREENSHOT_DOWNLOAD_BASE 必須是 https 開頭的網址"
            T_DOWNLOAD_FAILED="下載失敗，請確認網路後再試一次"
            T_MIRROR_HINT="如果 GitHub 在你的網路很慢，可以把 SCREENSHOT_DOWNLOAD_BASE 設為鏡像網址。"
            T_RETRYING="下載不完整，重新下載…"; T_NO_CHECKSUM="發布的檔案缺少校驗碼，已停止安裝"
            T_BAD_CHECKSUM="下載的檔案和發布的不同，已停止安裝"
            T_BAD_ARCHIVE="下載的檔案內容不正確，已停止安裝"
            T_BAD_SIGNATURE="無法確認這個 App 來自 Screenshot 的開發者，已停止安裝"
            T_OTHER_APP="這裡有另一個同名的 App，請用 --dir 選擇別的資料夾"
            T_STILL_RUNNING="Screenshot 還在執行。請先從選單列結束它，再執行一次"
            T_NOT_WRITABLE="沒有權限更動這個位置"
            T_ALLOW="請到「系統設定」的「隱私權與安全性」>「App管理」允許目前使用的終端機，再執行一次。" ;;
        zh*)
            T_DOWNLOADING="下载 Screenshot"; T_VERIFYING="检查文件与签名"; T_INSTALLING="安装"
            T_DONE="已安装 Screenshot"; T_LAUNCHED="Screenshot 已经启动，图标在菜单栏右侧。"
            T_OPEN_YOURSELF="Screenshot 没有自动启动，请从上面的位置打开。"
            T_NEXT_TIME="之后有新版本时，可以直接在 Screenshot 里更新。"
            T_UNINSTALLING="移除 Screenshot"; T_UNINSTALLED="已移除 Screenshot"
            T_NOT_INSTALLED="没有找到已安装的 Screenshot"
            T_KEPT="设置与历史记录都还在。要一并清除，请再运行一次并加上 --purge。"
            T_PURGED="设置、缓存与历史记录也已清除。"
            T_NO_LINUX="Linux 版尚未推出，目前只有 macOS 版。"
            T_NO_WINDOWS="Windows 版尚未推出，目前只有 macOS 版。"
            T_ONLY_MACOS="目前只有 macOS 版。"; T_OLD_MACOS="需要 macOS 26 或更高版本"
            T_COLON="："; T_BAD_ARGS="参数有误或不完整"
            T_BAD_MIRROR="SCREENSHOT_DOWNLOAD_BASE 必须是 https 开头的网址"
            T_DOWNLOAD_FAILED="下载失败，请检查网络后重试"
            T_MIRROR_HINT="如果 GitHub 在你的网络很慢，可以把 SCREENSHOT_DOWNLOAD_BASE 设为镜像地址。"
            T_RETRYING="下载不完整，重新下载…"; T_NO_CHECKSUM="发布的文件缺少校验码，已停止安装"
            T_BAD_CHECKSUM="下载的文件与发布的不同，已停止安装"
            T_BAD_ARCHIVE="下载的文件内容不正确，已停止安装"
            T_BAD_SIGNATURE="无法确认这个 App 来自 Screenshot 的开发者，已停止安装"
            T_OTHER_APP="这里有另一个同名的 App，请用 --dir 选择其他文件夹"
            T_STILL_RUNNING="Screenshot 还在运行。请先从菜单栏退出它，再运行一次"
            T_NOT_WRITABLE="没有权限更改这个位置"
            T_ALLOW='请到“系统设置”的“隐私与安全”>“App管理”允许当前使用的终端，再运行一次。' ;;
        ja*)
            T_DOWNLOADING="Screenshot をダウンロード"; T_VERIFYING="ファイルと署名を確認"; T_INSTALLING="インストール"
            T_DONE="Screenshot をインストールしました"
            T_LAUNCHED="Screenshot を起動しました。アイコンはメニューバーの右側にあります。"
            T_OPEN_YOURSELF="Screenshot は自動で起動しませんでした。上記の場所から開いてください。"
            T_NEXT_TIME="新しいバージョンが出たら、Screenshot の中からアップデートできます。"
            T_UNINSTALLING="Screenshot を削除"; T_UNINSTALLED="Screenshot を削除しました"
            T_NOT_INSTALLED="インストールされた Screenshot が見つかりません"
            T_KEPT="設定と履歴は残っています。まとめて消去するには、--purge を付けてもう一度実行してください。"
            T_PURGED="設定、キャッシュ、履歴も消去しました。"
            T_NO_LINUX="Linux 版はまだありません。現在は macOS 版のみです。"
            T_NO_WINDOWS="Windows 版はまだありません。現在は macOS 版のみです。"
            T_ONLY_MACOS="現在は macOS 版のみです。"; T_OLD_MACOS="macOS 26 以降が必要です"
            T_COLON="："; T_BAD_ARGS="引数が正しくないか、足りません"
            T_BAD_MIRROR="SCREENSHOT_DOWNLOAD_BASE には https で始まるアドレスを指定してください"
            T_DOWNLOAD_FAILED="ダウンロードできませんでした。ネットワークを確認して、もう一度お試しください"
            T_MIRROR_HINT="GitHub が遅い場合は、SCREENSHOT_DOWNLOAD_BASE にミラーのアドレスを設定できます。"
            T_RETRYING="ダウンロードが不完全なため、もう一度ダウンロードします…"
            T_NO_CHECKSUM="公開ファイルにチェックサムがないため、中止しました"
            T_BAD_CHECKSUM="ダウンロードしたファイルが公開されたものと異なるため、中止しました"
            T_BAD_ARCHIVE="ダウンロードしたファイルの内容が正しくないため、中止しました"
            T_BAD_SIGNATURE="この App が Screenshot の開発者のものと確認できないため、中止しました"
            T_OTHER_APP="同じ名前の別の App があります。--dir で別のフォルダを指定してください"
            T_STILL_RUNNING="Screenshot が起動中です。メニューバーから終了して、もう一度実行してください"
            T_NOT_WRITABLE="この場所を変更する権限がありません"
            T_ALLOW="「システム設定」の「プライバシーとセキュリティ」>「アプリ管理」で、使用中のターミナルを許可してから、もう一度実行してください。" ;;
        *)
            T_DOWNLOADING="Downloading Screenshot"; T_VERIFYING="Checking files and signature"
            T_INSTALLING="Installing"
            T_DONE="Installed Screenshot"; T_LAUNCHED="Screenshot is running. Its icon is on the right of the menu bar."
            T_OPEN_YOURSELF="Screenshot didn’t open by itself. Open it at the place above."
            T_NEXT_TIME="From now on, new versions can be installed from within Screenshot."
            T_UNINSTALLING="Removing Screenshot"; T_UNINSTALLED="Removed Screenshot"
            T_NOT_INSTALLED="Screenshot isn’t installed"
            T_KEPT="Settings and history are still there. To remove them too, run this again with --purge."
            T_PURGED="Settings, caches and history are gone too."
            T_NO_LINUX="There is no version for Linux yet, only for macOS."
            T_NO_WINDOWS="There is no version for Windows yet, only for macOS."
            T_ONLY_MACOS="There is only a version for macOS so far."; T_OLD_MACOS="macOS 26 or later is required"
            T_COLON=": "; T_BAD_ARGS="Unknown or incomplete option"
            T_BAD_MIRROR="SCREENSHOT_DOWNLOAD_BASE has to be an https address"
            T_DOWNLOAD_FAILED="The download failed. Check your connection and try again"
            T_MIRROR_HINT="If GitHub is slow on your network, set SCREENSHOT_DOWNLOAD_BASE to a mirror."
            T_RETRYING="The download was incomplete, trying again…"
            T_NO_CHECKSUM="The release has no checksum, so nothing was installed"
            T_BAD_CHECKSUM="The download differs from the release, so nothing was installed"
            T_BAD_ARCHIVE="The download isn’t what it should be, so nothing was installed"
            T_BAD_SIGNATURE="The app can’t be confirmed to come from Screenshot’s developer, so nothing was installed"
            T_OTHER_APP="Another app of the same name is here. Choose a different folder with --dir"
            T_STILL_RUNNING="Screenshot is still running. Quit it from the menu bar and run this again"
            T_NOT_WRITABLE="No permission to change this place"
            T_ALLOW="Allow your terminal in System Settings > Privacy & Security > App Management, then try again." ;;
    esac
}

title() { printf '\n%s%sScreenshot%s\n\n' "$BOLD" "$CYAN" "$RESET"; }
step() { printf '  %s›%s %s\n' "$CYAN" "$RESET" "$1"; }
done_line() { printf '\n  %s✓%s %s%s%s\n' "$GREEN" "$RESET" "$BOLD" "$1" "$RESET"; }
hint() { printf '    %s%s%s\n' "$DIM" "$1" "$RESET"; }
fail() { printf '\n  %s✗ %s%s\n\n' "$RED" "$1" "$RESET" >&2; exit 1; }

main "$@"
