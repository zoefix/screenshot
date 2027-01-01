//! Scenes that are windows of programs.

use screenshot_lettering::Frame;

use crate::canvas::{Canvas, Edge, PLAIN, STRONG, Style};
use crate::desktop::buttons;
use crate::icons::Icon;
use crate::scene::{Phrase, Scene};

const INK: u32 = 0x1C1C1E;
const WHITE: u32 = 0xFFFFFF;

pub const CHAT: Scene = Scene { name: "chat", size: (720.0, 620.0), draw: chat };
pub const EDITOR: Scene = Scene { name: "dark code editor", size: (900.0, 430.0), draw: editor };

/// Bubbles that are just as large as their text.
fn chat(canvas: &mut Canvas<'_>) {
    canvas.fill(canvas.whole, WHITE);
    let bar = Frame::new(0.0, 0.0, 720.0, 52.0);
    canvas.fill(bar, 0xF6F6F6);
    let centered = Style { edge: Edge::Center, ..PLAIN };
    canvas.write(
        Phrase::new("Weekend trip", "週末の旅行", "주말 여행", "週末小旅行"),
        (360.0, 32.0),
        Style { size: 14.0, weight: STRONG, ..centered },
        bar,
    );
    canvas.keep("09:41", (360.0, 80.0), Style { size: 11.0, color: 0x8E8E93, ..centered });
    let messages = [
        Phrase::new(
            "Has anybody looked at the weather for Saturday? I am worried about the mountain road.",
            "誰か土曜日の天気を見ましたか？山道のことが少し心配です。",
            "누가 토요일 날씨 확인했어요? 산길이 조금 걱정돼요.",
            "有人看過星期六的天氣嗎？我有點擔心那段山路。",
        ),
        Phrase::new(
            "Sunny all day, only a little wind in the evening. We can take the longer way along the river.",
            "一日中晴れで、夕方に少し風があるだけです。川沿いの長い道を通れますよ。",
            "하루 종일 맑고 저녁에 바람만 조금 불어요. 강을 따라 더 긴 길로 갈 수 있어요.",
            "整天都是晴天，只有傍晚有一點風。我們可以走沿著河邊比較長的那條路。",
        ),
        Phrase::new(
            "Great! Then I will bring the big tent and something to cook for everybody.",
            "いいですね！では大きいテントとみんなの分の食材を持っていきます。",
            "좋아요! 그럼 제가 큰 텐트와 모두가 먹을 요리 재료를 가져갈게요.",
            "太好了！那我帶大帳篷，還有大家一起煮的食材。",
        ),
        Phrase::new(
            "Perfect. Let us meet in front of the station and drive from there together.",
            "完璧です。駅前に集合して、そこから一緒に車で行きましょう。",
            "완벽해요. 역 앞에서 만나서 거기서부터 같이 운전해서 가요.",
            "完美。我們在車站前面集合，再從那裡一起開車過去。",
        ),
    ];
    let mut top = 100.0;
    for (index, message) in messages.into_iter().enumerate() {
        let is_own = index % 2 == 1;
        let color = if is_own { WHITE } else { INK };
        let style = Style { size: 14.0, color, width: Some(300.0), line_height: Some(20.0), ..PLAIN };
        let (width, height) = canvas.size(&message, style);
        let width = width.ceil() + 28.0;
        let bubble = Frame::new(if is_own { 696.0 - width } else { 24.0 }, top, width, height + 18.0);
        canvas.plate(bubble, if is_own { 0x0A7CFF } else { 0xE9E9EB }, 17.0);
        canvas.write(message, (bubble.left + 14.0, bubble.top + 24.0), style, bubble);
        top = bubble.bottom + 14.0;
    }
    let field = Frame::new(56.0, 572.0, 600.0, 34.0);
    canvas.icon(Icon::Plus, Frame::new(20.0, 577.0, 24.0, 24.0), 0x8E8E93);
    canvas.stroke(field, 0xD8D8DC, 17.0);
    let pale = Style { size: 14.0, color: 0xBFBFC4, ..PLAIN };
    canvas.write(Phrase::new("Message", "メッセージ", "메시지", "訊息"), (72.0, 594.0), pale, field);
    canvas.icon(Icon::Microphone, Frame::new(670.0, 578.0, 22.0, 22.0), 0x8E8E93);
}

/// Code stays, and what people have written about it does not.
fn editor(canvas: &mut Canvas<'_>) {
    canvas.fill(canvas.whole, 0x1E1F26);
    canvas.fill(Frame::new(0.0, 0.0, 900.0, 40.0), 0x2A2B33);
    canvas.keep("FloatingPanel.swift", (90.0, 25.0), Style { size: 12.0, color: 0xD6D7DD, ..PLAIN });
    buttons(canvas, 0xA9ABB6);
    let front = Phrase::new(
        "Keeps the panel in front of all other windows",
        "パネルを常にほかのウインドウの手前に表示する",
        "패널을 항상 다른 윈도우 앞에 둔다",
        "讓面板一直在其他視窗前面",
    );
    let once = Phrase::new(
        "Called once when the app starts",
        "アプリの起動時に一度だけ呼ばれる",
        "앱이 시작될 때 한 번만 호출된다",
        "只在 App 啟動時呼叫一次",
    );
    let screen = Phrase::new(
        "Nothing to do without a screen",
        "画面がなければ何もしない",
        "화면이 없으면 할 일이 없다",
        "沒有螢幕就什麼都不做",
    );
    let focus =
        Phrase::new("Does not take the focus", "フォーカスは奪わない", "포커스를 빼앗지 않는다", "不搶走鍵盤焦點");
    let moved = Phrase::new(
        "The user may have moved it before",
        "ユーザーが動かしたかもしれない",
        "사용자가 옮겼을 수도 있다",
        "使用者可能已經移動過它",
    );
    // How far each line goes in, the code in it, and what is said about it.
    let lines = [
        (0.0, "import AppKit", None),
        (0.0, "", None),
        (0.0, "", Some(front)),
        (0.0, "final class FloatingPanel: NSPanel {", None),
        (1.0, "let margin = 12.0", None),
        (0.0, "", None),
        (1.0, "", Some(once)),
        (1.0, "func show(at point: CGPoint) {", None),
        (2.0, "guard let area = screen?.visibleFrame else {", None),
        (3.0, "return", Some(screen)),
        (2.0, "}", None),
        (2.0, "", Some(moved)),
        (2.0, "if !area.contains(frame) { setFrameOrigin(point) }", None),
        (2.0, "orderFrontRegardless()", Some(focus)),
        (1.0, "}", None),
        (0.0, "}", None),
    ];
    let code = Style { color: 0xD6D7DD, is_code: true, ..PLAIN };
    let comment = Style { color: 0x7F8C98, ..code };
    let number = Style { size: 11.0, color: 0x5C5E6A, edge: Edge::Trailing, ..code };
    for (index, (indent, text, note)) in lines.into_iter().enumerate() {
        let base = 74.0 + index as f64 * 19.0;
        canvas.keep(&(index + 1).to_string(), (44.0, base), number);
        let mut x = 64.0 + indent * 32.0;
        if !text.is_empty() {
            x = canvas.keep(&format!("{text}  "), (x, base), code);
        }
        if let Some(note) = note {
            x = canvas.keep("// ", (x, base), comment);
            canvas.write(note, (x, base), comment, Frame::new(56.0, 40.0, 844.0, 354.0));
        }
    }
    let (status, small) = (Frame::new(0.0, 400.0, 900.0, 30.0), Style { size: 11.0, color: 0xA9ABB6, ..PLAIN });
    canvas.fill(status, 0x2A2B33);
    canvas.write(
        Phrase::new("Build succeeded", "ビルドに成功しました", "빌드 성공", "建置成功"),
        (20.0, 419.0),
        small,
        status,
    );
    canvas.write(
        Phrase::new("No issues", "問題はありません", "문제 없음", "沒有問題"),
        (880.0, 419.0),
        Style { edge: Edge::Trailing, ..small },
        status,
    );
}
