//! Scenes that are windows of the system, or parts of windows.

use screenshot_lettering::Frame;

use crate::canvas::{BOLD, Canvas, Edge, PLAIN, STRONG, Style};
use crate::icons::Icon;
use crate::scene::{Phrase, Scene};

const INK: u32 = 0x1C1C1E;
const WHITE: u32 = 0xFFFFFF;

pub const SETTINGS: Scene = Scene { name: "settings window", size: (860.0, 560.0), draw: settings };
pub const MENU: Scene = Scene { name: "menu", size: (340.0, 380.0), draw: menu };
pub const TABLE: Scene = Scene { name: "table", size: (860.0, 360.0), draw: table };
pub const TOOLBAR: Scene = Scene { name: "toolbar with buttons", size: (1080.0, 240.0), draw: toolbar };

/// The three buttons in the corner of a window.
pub fn buttons(canvas: &mut Canvas<'_>, color: u32) {
    for (index, icon) in [Icon::Minimize, Icon::Maximize, Icon::Close].into_iter().enumerate() {
        let left = canvas.whole.right - 138.0 + index as f64 * 46.0;
        canvas.icon(icon, Frame::new(left + 18.0, 10.0, 10.0, 10.0), color);
    }
}

/// A sidebar with icons, and rows with their values on the right.
fn settings(canvas: &mut Canvas<'_>) {
    canvas.fill(canvas.whole, 0xF5F5F7);
    canvas.fill(Frame::new(0.0, 0.0, 250.0, 560.0), 0xE6E6EA);
    buttons(canvas, 0x3C3C40);
    let entries = [
        (Icon::Gear, 0x8E8E93, Phrase::new("General", "一般", "일반", "一般")),
        (Icon::Brush, 0x3478F6, Phrase::new("Appearance", "外観", "화면 모드", "外觀")),
        (Icon::Bell, 0xEB4E3D, Phrase::new("Notifications", "通知", "알림", "通知")),
        (Icon::Speaker, 0xEA445A, Phrase::new("Sound", "サウンド", "사운드", "聲音")),
        (Icon::Keyboard, 0x8E8E93, Phrase::new("Keyboard", "キーボード", "키보드", "鍵盤")),
        (
            Icon::Hand,
            0x3478F6,
            Phrase::new("Privacy & Security", "プライバシーとセキュリティ", "개인정보 보호 및 보안", "隱私權與安全性"),
        ),
        (Icon::Battery, 0x65C466, Phrase::new("Battery", "バッテリー", "배터리", "電池")),
    ];
    for (index, (icon, color, name)) in entries.into_iter().enumerate() {
        let (row, is_chosen) = (Frame::new(10.0, 56.0 + index as f64 * 32.0, 230.0, 30.0), index == 1);
        if is_chosen {
            canvas.plate(row, 0x0A64D8, 7.0);
        }
        let place = Frame::new(18.0, row.top + 5.0, 20.0, 20.0);
        canvas.plate(place, color, 5.0);
        canvas.icon(icon, place.grown(-4.0, -4.0), WHITE);
        let style = Style { color: if is_chosen { WHITE } else { INK }, ..PLAIN };
        canvas.write(name, (46.0, row.middle_y() + 4.5), style, row);
    }
    let whole = Frame::new(250.0, 0.0, 610.0, 560.0);
    canvas.write(
        Phrase::new("Appearance", "外観", "화면 모드", "外觀"),
        (278.0, 42.0),
        Style { size: 17.0, weight: BOLD, ..PLAIN },
        whole,
    );
    values(canvas);
    canvas.write(
        Phrase::new("Windows", "ウインドウ", "윈도우", "視窗"),
        (278.0, 222.0),
        Style { weight: STRONG, ..PLAIN },
        whole,
    );
    switches(canvas);

    let (cancel, apply) = (Frame::new(632.0, 510.0, 96.0, 28.0), Frame::new(740.0, 510.0, 96.0, 28.0));
    let centered = Style { edge: Edge::Center, ..PLAIN };
    canvas.plate(cancel, WHITE, 6.0);
    canvas.stroke(cancel, 0xD2D2D7, 6.0);
    canvas.write(Phrase::new("Cancel", "キャンセル", "취소", "取消"), (cancel.middle_x(), 528.5), centered, cancel);
    canvas.plate(apply, 0x0067C0, 6.0);
    let chosen = Style { color: WHITE, ..centered };
    canvas.write(Phrase::new("Apply", "適用", "적용", "套用"), (apply.middle_x(), 528.5), chosen, apply);
}

fn values(canvas: &mut Canvas<'_>) {
    let rows = [
        (
            Phrase::new("Accent color", "アクセントカラー", "강조 색상", "強調顏色"),
            Phrase::new("Blue", "ブルー", "파란색", "藍色"),
        ),
        (
            Phrase::new("Sidebar icon size", "サイドバーのアイコンサイズ", "사이드바 아이콘 크기", "側邊欄圖像大小"),
            Phrase::new("Medium", "中くらい", "중간", "中等"),
        ),
        (
            Phrase::new("Show scroll bars", "スクロールバーを表示", "스크롤 막대 보기", "顯示捲軸"),
            Phrase::new("When scrolling", "スクロール時に表示", "스크롤할 때", "捲動時"),
        ),
    ];
    let group = Frame::new(270.0, 62.0, 566.0, 126.0);
    canvas.plate(group, WHITE, 10.0);
    for (index, (name, value)) in rows.into_iter().enumerate() {
        let base = group.top + 26.0 + index as f64 * 42.0;
        if index > 0 {
            canvas.fill(Frame::new(286.0, base - 26.0, 534.0, 1.0), 0xE5E5EA);
        }
        canvas.write(name, (286.0, base), PLAIN, group);
        canvas.write(value, (820.0, base), Style { color: 0x86868B, edge: Edge::Trailing, ..PLAIN }, group);
    }
}

fn switches(canvas: &mut Canvas<'_>) {
    let switches = [
        (
            Phrase::new(
                "Tint windows with the wallpaper color",
                "壁紙の色をウインドウに反映",
                "배경화면 색상을 윈도우에 적용",
                "以背景圖片顏色為視窗著色",
            ),
            Phrase::new(
                "Windows take on some of the color behind them.",
                "ウインドウに背後の色が少し映り込みます。",
                "윈도우에 뒤에 있는 색상이 약간 비칩니다.",
                "視窗會帶一點後方的顏色。",
            ),
        ),
        (
            Phrase::new(
                "Close windows when quitting an app",
                "アプリの終了時にウインドウを閉じる",
                "앱을 종료할 때 윈도우 닫기",
                "結束 App 時關閉視窗",
            ),
            Phrase::new(
                "Open documents are not restored the next time.",
                "開いていた書類は次回復元されません。",
                "열려 있던 문서는 다음에 복원되지 않습니다.",
                "下次不會重新打開之前的文件。",
            ),
        ),
    ];
    let group = Frame::new(270.0, 236.0, 566.0, 124.0);
    canvas.plate(group, WHITE, 10.0);
    for (index, (name, note)) in switches.into_iter().enumerate() {
        let (top, is_on) = (group.top + index as f64 * 62.0, index == 0);
        if index > 0 {
            canvas.fill(Frame::new(286.0, top, 534.0, 1.0), 0xE5E5EA);
        }
        canvas.write(name, (286.0, top + 26.0), PLAIN, group);
        canvas.write(note, (286.0, top + 44.0), Style { size: 11.0, color: 0x86868B, ..PLAIN }, group);
        let track = Frame::new(782.0, top + 20.0, 38.0, 22.0);
        canvas.plate(track, if is_on { 0x0067C0 } else { 0xD9D9DE }, 11.0);
        let left = if is_on { track.right - 20.0 } else { track.left + 2.0 };
        canvas.plate(Frame::new(left, track.top + 2.0, 18.0, 18.0), WHITE, 9.0);
    }
}

/// Entries with their shortcuts. One is chosen, and one is off.
fn menu(canvas: &mut Canvas<'_>) {
    canvas.gradient(canvas.whole, &[0x6E8FC9, 0xA9B8E0]);
    let menu = Frame::new(24.0, 20.0, 292.0, 338.0);
    canvas.plate(menu, 0xF4F4F7, 11.0);
    canvas.stroke(menu, 0xC9CAD2, 11.0);
    let entries = [
        Some((Phrase::new("New Window", "新規ウインドウ", "새로운 윈도우", "新增視窗"), "Ctrl+N")),
        Some((Phrase::new("Open…", "開く…", "열기…", "打開…"), "Ctrl+O")),
        Some((Phrase::new("Open Recent", "最近使った項目を開く", "최근 사용 열기", "打開最近使用過的檔案"), "")),
        None,
        Some((Phrase::new("Undo", "取り消す", "실행 취소", "還原"), "Ctrl+Z")),
        Some((Phrase::new("Redo", "やり直す", "실행 복귀", "重做"), "Ctrl+Shift+Z")),
        Some((Phrase::new("Copy", "コピー", "복사하기", "拷貝"), "Ctrl+C")),
        Some((Phrase::new("Paste", "ペースト", "붙여넣기", "貼上"), "Ctrl+V")),
        None,
        Some((Phrase::new("Show Toolbar", "ツールバーを表示", "도구 막대 보기", "顯示工具列"), "Ctrl+Alt+T")),
        Some((Phrase::new("Enter Full Screen", "フルスクリーンにする", "전체 화면 시작", "進入全螢幕"), "F11")),
    ];
    let mut top = menu.top + 8.0;
    for (index, entry) in entries.into_iter().enumerate() {
        let Some((name, keys)) = entry else {
            canvas.fill(Frame::new(menu.left + 14.0, top + 7.0, menu.width() - 28.0, 1.0), 0xD5D5DB);
            top += 15.0;
            continue;
        };
        let row = Frame::new(menu.left + 6.0, top, menu.width() - 12.0, 30.0);
        let (base, is_chosen, is_off) = (row.middle_y() + 4.5, index == 2, index == 5);
        if is_chosen {
            canvas.plate(row, 0x2F6FE4, 7.0);
            canvas.icon(Icon::Chevron, Frame::new(row.right - 20.0, row.middle_y() - 5.0, 10.0, 10.0), WHITE);
        }
        if index == 9 {
            canvas.icon(Icon::Check, Frame::new(row.left + 9.0, row.middle_y() - 5.0, 10.0, 10.0), INK);
        }
        let ink = if is_off { 0xB4B4BA } else { INK };
        let style = Style { color: if is_chosen { WHITE } else { ink }, ..PLAIN };
        canvas.write(name, (row.left + 28.0, base), style, row);
        if !keys.is_empty() {
            let color = if is_off { 0xB4B4BA } else { 0x808086 };
            canvas.keep(keys, (row.right - 12.0, base), Style { color, edge: Edge::Trailing, ..PLAIN });
        }
        top += 30.0;
    }
}

/// Columns that begin and end at the same places, with labels in color.
fn table(canvas: &mut Canvas<'_>) {
    canvas.fill(canvas.whole, WHITE);
    canvas.fill(Frame::new(0.0, 0.0, 860.0, 40.0), 0xF2F2F5);
    // From where to where each column goes.
    let cell = |column: usize, top: f64, height: f64| {
        let edges = [16.0, 330.0, 500.0, 680.0, 844.0];
        Frame::new(edges[column], top, edges[column + 1] - edges[column], height)
    };
    let head = Style { size: 12.0, weight: STRONG, color: 0x6B6B73, ..PLAIN };
    for (column, x, edge, name) in [
        (0, 28.0, Edge::Leading, Phrase::new("Name", "名前", "이름", "名稱")),
        (1, 342.0, Edge::Leading, Phrase::new("Status", "ステータス", "상태", "狀態")),
        (2, 512.0, Edge::Leading, Phrase::new("Modified", "変更日", "수정한 날짜", "修改日期")),
        (3, 832.0, Edge::Trailing, Phrase::new("Size", "サイズ", "크기", "大小")),
    ] {
        canvas.write(name, (x, 25.0), Style { edge, ..head }, cell(column, 0.0, 40.0));
    }
    let done = Phrase::new("Finished", "完了しました", "완료됨", "已完成");
    let waiting = Phrase::new("Waiting", "待っています", "대기 중", "等待中");
    let rows = [
        (Phrase::new("Quarterly report", "四半期レポート", "분기 보고서", "季度報告"), true, "2026-12-28", "12.4 MB"),
        (
            Phrase::new("Notes from the last meeting", "前回の会議のメモ", "지난 회의 메모", "上次會議的記錄"),
            true,
            "2026-12-27",
            "84 KB",
        ),
        (Phrase::new("Holiday photos", "休暇の写真", "휴가 사진", "假期照片"), false, "2026-12-21", "1.8 GB"),
        (Phrase::new("Travel budget", "旅行の予算", "여행 예산", "旅遊預算"), false, "2026-12-19", "212 KB"),
        (Phrase::new("Plan for the garden", "庭の計画", "정원 계획", "花園的規劃"), true, "2026-11-30", "3.1 MB"),
        (Phrase::new("Old contracts", "古い契約書", "지난 계약서", "舊的合約"), false, "2026-10-02", "640 KB"),
    ];
    for (index, (name, is_done, date, size)) in rows.into_iter().enumerate() {
        let top = 40.0 + index as f64 * 50.0;
        let base = top + 30.0;
        canvas.fill(Frame::new(16.0, top + 49.0, 828.0, 1.0), 0xE7E7EC);
        canvas.write(name, (28.0, base), PLAIN, cell(0, top, 50.0));
        let badge = Frame::new(342.0, top + 14.0, 104.0, 23.0);
        canvas.plate(badge, if is_done { 0xDDF5E3 } else { 0xFFEFD2 }, 11.5);
        let color = if is_done { 0x1F7A3A } else { 0x8A5A00 };
        let label = Style { size: 11.0, color, edge: Edge::Center, ..PLAIN };
        canvas.write(if is_done { done } else { waiting }, (badge.middle_x(), top + 29.5), label, badge);
        let gray = Style { color: 0x6B6B73, ..PLAIN };
        canvas.keep(date, (512.0, base), gray);
        canvas.keep(size, (832.0, base), Style { edge: Edge::Trailing, ..gray });
    }
}

/// Labels below icons, a field, tabs and buttons.
fn toolbar(canvas: &mut Canvas<'_>) {
    canvas.fill(canvas.whole, WHITE);
    canvas.fill(Frame::new(0.0, 0.0, 1080.0, 76.0), 0xF0F0F3);
    let tools = [
        (Icon::Reply, Phrase::new("Reply", "返信", "답장", "回覆")),
        (Icon::Forward, Phrase::new("Forward", "転送", "전달", "轉寄")),
        (Icon::Archive, Phrase::new("Archive", "アーカイブ", "보관", "封存")),
        (Icon::Trash, Phrase::new("Delete", "削除する", "삭제", "刪除")),
        (Icon::Flag, Phrase::new("Flag", "フラグ", "깃발", "旗標")),
        (Icon::Folder, Phrase::new("Move", "移動する", "이동", "搬移")),
    ];
    let centered = Style { edge: Edge::Center, ..PLAIN };
    for (index, (icon, name)) in tools.into_iter().enumerate() {
        let area = Frame::new(24.0 + index as f64 * 92.0, 6.0, 84.0, 64.0);
        canvas.icon(icon, Frame::new(area.middle_x() - 11.0, 14.0, 22.0, 22.0), 0x4A4A50);
        canvas.write(name, (area.middle_x(), 57.0), Style { size: 11.0, color: 0x4A4A50, ..centered }, area);
    }
    let field = Frame::new(800.0, 22.0, 256.0, 32.0);
    canvas.plate(field, WHITE, 8.0);
    canvas.stroke(field, 0xD4D4DA, 8.0);
    canvas.icon(Icon::Search, Frame::new(810.0, 31.0, 14.0, 14.0), 0x808086);
    let pale = Style { color: 0xA0A0A6, ..PLAIN };
    canvas.write(Phrase::new("Search", "検索", "검색", "搜尋"), (832.0, 42.5), pale, field);

    let tabs = Frame::new(24.0, 100.0, 330.0, 32.0);
    canvas.plate(tabs, 0xE8E8EC, 8.0);
    let names = [
        Phrase::new("All", "すべて", "전체", "全部"),
        Phrase::new("Unread", "未読", "읽지 않음", "未讀"),
        Phrase::new("With files", "ファイル付き", "파일 있음", "附有檔案"),
    ];
    for (index, name) in names.into_iter().enumerate() {
        let tab = Frame::new(tabs.left + 2.0 + index as f64 * 109.0, 102.0, 108.0, 28.0);
        if index == 0 {
            canvas.plate(tab, WHITE, 6.0);
        }
        let weight = if index == 0 { STRONG } else { PLAIN.weight };
        canvas.write(name, (tab.middle_x(), 120.5), Style { weight, ..centered }, tab);
    }
    let (sync, new) = (Frame::new(770.0, 100.0, 110.0, 32.0), Frame::new(892.0, 100.0, 164.0, 32.0));
    canvas.plate(sync, 0xE8E8EC, 8.0);
    canvas.write(Phrase::new("Synchronize", "同期する", "동기화", "同步"), (sync.middle_x(), 120.5), centered, sync);
    canvas.plate(new, 0x34A853, 8.0);
    canvas.icon(Icon::Pencil, Frame::new(new.left + 14.0, 108.0, 15.0, 15.0), WHITE);
    canvas.write(
        Phrase::new("New message", "新規メッセージ", "새로운 메시지", "寫新郵件"),
        (new.left + 38.0, 120.5),
        Style { weight: STRONG, color: WHITE, ..PLAIN },
        new,
    );
    let gray = Style { color: 0x6B6B73, ..PLAIN };
    canvas.write(
        Phrase::new("3 messages selected", "3 件のメッセージを選択中", "메시지 3개 선택됨", "已選取 3 封郵件"),
        (24.0, 176.0),
        gray,
        canvas.whole,
    );
    canvas.write(
        Phrase::new("Last checked a moment ago", "たった今確認しました", "방금 확인함", "剛剛才檢查過"),
        (1056.0, 176.0),
        Style { edge: Edge::Trailing, ..gray },
        canvas.whole,
    );
}
