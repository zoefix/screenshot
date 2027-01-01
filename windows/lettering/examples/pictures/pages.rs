//! Scenes that are pages. Their texts are what such pages would really say, in every language as long as they are
//! there.

use screenshot_lettering::Frame;

use crate::canvas::{BOLD, Canvas, Edge, PLAIN, STRONG, Style};
use crate::icons::Icon;
use crate::scene::{Phrase, Scene};

const GRAY: u32 = 0x6B707F;
const BLUE: u32 = 0x3860EC;
const WHITE: u32 = 0xFFFFFF;

pub const WEB: Scene = Scene { name: "web page", size: (1280.0, 720.0), draw: web };
pub const DOCUMENT: Scene = Scene { name: "document", size: (760.0, 700.0), draw: document };
pub const CARDS: Scene = Scene { name: "cards on a gradient", size: (1100.0, 560.0), draw: cards };
pub const PHOTO: Scene = Scene { name: "captions on a photo", size: (960.0, 600.0), draw: photo };

/// A page that explains something, with a list of steps, buttons and a chart.
fn web(canvas: &mut Canvas<'_>) {
    canvas.fill(canvas.whole, WHITE);
    let bar = Frame::new(0.0, 0.0, 1280.0, 56.0);
    canvas.fill(bar, 0xF6F6F8);
    canvas.icon(Icon::Spark, Frame::new(40.0, 18.0, 20.0, 20.0), BLUE);
    let entry = Style { color: 0x3C3F4A, ..PLAIN };
    for (x, phrase) in [
        (120.0, Phrase::new("Product", "製品", "제품", "產品")),
        (220.0, Phrase::new("Pricing", "料金", "요금", "價格")),
        (320.0, Phrase::new("Documentation", "ドキュメント", "문서", "說明文件")),
        (460.0, Phrase::new("Release notes", "リリースノート", "릴리스 노트", "版本資訊")),
    ] {
        canvas.write(phrase, (x, 33.0), entry, bar);
    }

    let page = Frame::new(80.0, 57.0, 700.0, 662.0);
    canvas.write(
        Phrase::new("Getting started with Aurora", "Aurora を使い始める", "Aurora 시작하기", "開始使用 Aurora"),
        (100.0, 122.0),
        Style { size: 30.0, weight: BOLD, ..PLAIN },
        page,
    );
    canvas.write(
        Phrase::new(
            "Set up your workspace in three steps. No account required.",
            "3 つのステップでワークスペースを設定できます。登録は不要です。",
            "세 단계로 작업 공간을 설정하세요. 계정은 필요하지 않습니다.",
            "三個步驟設定好你的工作區，不需要註冊帳號。",
        ),
        (100.0, 152.0),
        Style { size: 15.0, color: GRAY, ..PLAIN },
        page,
    );
    steps(canvas, page);
    canvas.plate(Frame::new(142.0, 250.0, 160.0, 26.0), 0xF1F1F3, 5.0);
    canvas.keep("npm install aurora", (152.0, 267.0), Style { size: 12.0, is_code: true, ..PLAIN });
    let (first, second) = (Frame::new(100.0, 568.0, 150.0, 38.0), Frame::new(264.0, 568.0, 150.0, 38.0));
    let button = Style { size: 14.0, edge: Edge::Center, ..PLAIN };
    canvas.plate(first, BLUE, 9.0);
    canvas.write(
        Phrase::new("Create project", "プロジェクトを作成", "프로젝트 만들기", "建立專案"),
        (first.middle_x(), 592.0),
        Style { weight: STRONG, color: WHITE, ..button },
        first,
    );
    canvas.plate(second, 0xEBEFFD, 9.0);
    canvas.write(
        Phrase::new("Read the docs", "ドキュメントを読む", "문서 읽기", "閱讀文件"),
        (second.middle_x(), 592.0),
        Style { color: BLUE, ..button },
        second,
    );
    canvas.keep("https://aurora.example/docs", (100.0, 648.0), Style { size: 12.0, color: 0x8A8F9C, ..PLAIN });
    chart(canvas);
}

fn steps(canvas: &mut Canvas<'_>, page: Frame) {
    let steps = [
        (
            Phrase::new(
                "Install the command line tools",
                "コマンドラインツールをインストール",
                "명령줄 도구 설치",
                "安裝命令列工具",
            ),
            Phrase::new(
                "Works on every PC. The download is about 12 MB.",
                "すべての PC で動作します。ダウンロードは約 12 MB です。",
                "모든 PC에서 작동합니다. 다운로드 용량은 약 12 MB입니다.",
                "每一台 PC 都能用，下載大小約 12 MB。",
            ),
        ),
        (
            Phrase::new("Connect a project", "プロジェクトを接続", "프로젝트 연결", "連接專案"),
            Phrase::new(
                "Point Aurora at any folder. It watches for changes and rebuilds only what you touched.",
                "任意のフォルダを Aurora に指定してください。変更を監視し、変更した部分だけを再ビルドします。",
                "Aurora가 볼 폴더를 지정하세요. 변경 사항을 감시하고 바뀐 부분만 다시 빌드합니다.",
                "把 Aurora 指向任何資料夾，它會監看變更，只重新建置你改過的部分。",
            ),
        ),
        (
            Phrase::new("Share a preview", "プレビューを共有", "미리보기 공유", "分享預覽"),
            Phrase::new(
                "Every build gets a private link that expires after 24 hours.",
                "ビルドごとに 24 時間で無効になる非公開リンクが作成されます。",
                "빌드마다 24시간 후 만료되는 비공개 링크가 생성됩니다.",
                "每次建置都會產生一個私人連結，24 小時後失效。",
            ),
        ),
    ];
    for (index, (title, text)) in steps.into_iter().enumerate() {
        let top = 196.0 + index as f64 * 118.0;
        canvas.plate(Frame::new(100.0, top, 26.0, 26.0), 0xE4E9FC, 13.0);
        let number = Style { weight: STRONG, color: BLUE, edge: Edge::Center, ..PLAIN };
        canvas.keep(&(index + 1).to_string(), (113.0, top + 18.0), number);
        canvas.write(title, (142.0, top + 18.0), Style { size: 15.0, weight: STRONG, ..PLAIN }, page);
        let note = Style { color: GRAY, width: Some(400.0), line_height: Some(19.0), ..PLAIN };
        canvas.write(text, (142.0, top + 41.0), note, page);
    }
}

fn chart(canvas: &mut Canvas<'_>) {
    let card = Frame::new(830.0, 96.0, 350.0, 420.0);
    canvas.plate(card, 0xF6F7FB, 18.0);
    canvas.write(
        Phrase::new("Build time", "ビルド時間", "빌드 시간", "建置時間"),
        (856.0, 134.0),
        Style { size: 15.0, weight: STRONG, ..PLAIN },
        card,
    );
    canvas.write(
        Phrase::new("Last 7 days", "過去 7 日間", "최근 7일", "最近 7 天"),
        (856.0, 155.0),
        Style { size: 12.0, color: GRAY, ..PLAIN },
        card,
    );
    for (index, height) in [212.0, 180.0, 194.0, 138.0, 120.0, 102.0, 84.0].into_iter().enumerate() {
        let bar = Frame::new(858.0 + index as f64 * 42.0, 440.0 - height, 26.0, height);
        canvas.plate(bar, if index == 6 { BLUE } else { 0xC9D5FA }, 5.0);
    }
    canvas.write(
        Phrase::new("1.8 s average", "平均 1.8 秒", "평균 1.8초", "平均 1.8 秒"),
        (856.0, 486.0),
        Style { color: BLUE, ..PLAIN },
        card,
    );
}

/// Paragraphs, a list and a second title, as in a word processor.
fn document(canvas: &mut Canvas<'_>) {
    canvas.fill(canvas.whole, 0xE9E9EC);
    let paper = Frame::new(60.0, 30.0, 640.0, 670.0);
    canvas.fill(paper, WHITE);
    let plain = Style { size: 14.0, color: 0x2A2A2E, ..PLAIN };
    let text = Style { width: Some(500.0), line_height: Some(23.0), ..plain };
    let heading = Style { size: 19.0, weight: STRONG, ..PLAIN };
    canvas.write(
        Phrase::new("A week on the coast", "海辺での一週間", "바닷가에서 보낸 일주일", "海邊的一週"),
        (130.0, 104.0),
        Style { size: 28.0, weight: BOLD, ..PLAIN },
        paper,
    );
    canvas.write(
        Phrase::new(
            "We left the city before sunrise and followed the old road along the cliffs. By noon the fog had lifted, \
            and the whole bay lay in front of us like a sheet of glass.",
            "私たちは日の出前に街を出て、崖沿いの古い道をたどりました。昼には霧が晴れ、湾全体が一枚のガラスのように目の前に\
            広がっていました。",
            "우리는 해가 뜨기 전에 도시를 떠나 절벽을 따라 난 옛길을 달렸습니다. 정오가 되자 안개가 걷히고 만 전체가 유리판처럼 \
            눈앞에 펼쳐졌습니다.",
            "我們在日出前離開城市，沿著懸崖旁的老路前進。到了中午霧氣散去，整個海灣像一片玻璃般展現在眼前，連遠方的小島都看得\
            一清二楚。",
        ),
        (130.0, 146.0),
        text,
        paper,
    );
    canvas.write(Phrase::new("What to bring", "持ち物", "준비물", "要帶的東西"), (130.0, 288.0), heading, paper);
    let list = [
        Phrase::new(
            "A light jacket for the evenings",
            "夜のための薄手の上着",
            "저녁에 입을 가벼운 겉옷",
            "晚上穿的薄外套",
        ),
        Phrase::new(
            "Comfortable shoes and plenty of water",
            "歩きやすい靴とたっぷりの水",
            "편한 신발과 충분한 물",
            "好走的鞋子和足夠的水",
        ),
        Phrase::new(
            "A map, because there is no signal behind the lighthouse",
            "灯台の先は電波が届かないので地図",
            "등대 뒤쪽은 신호가 없으므로 지도",
            "地圖，因為燈塔後面沒有訊號",
        ),
    ];
    for (index, item) in list.into_iter().enumerate() {
        let base = 322.0 + index as f64 * 30.0;
        canvas.keep("•", (134.0, base), plain);
        canvas.write(item, (150.0, base), plain, paper);
    }
    canvas.write(Phrase::new("Getting there", "行き方", "가는 방법", "交通方式"), (130.0, 440.0), heading, paper);
    canvas.write(
        Phrase::new(
            "The boat leaves at 9:30 every morning. Tickets are sold at the small kiosk next to the harbor, and \
            children travel free of charge.",
            "船は毎朝 9:30 に出発します。切符は港の隣にある小さな売店で販売しており、子どもは無料で乗船できます。",
            "배는 매일 아침 9:30에 출발합니다. 표는 항구 옆에 있는 작은 매점에서 판매하며, 어린이는 무료로 탈 수 있습니다.",
            "船每天早上 9:30 出發。船票在港口旁邊的小售票亭販售，兒童可以免費搭乘，團體請在前一天先打電話預約座位。",
        ),
        (130.0, 474.0),
        text,
        paper,
    );
    canvas.keep("coast-2026.pdf", (130.0, 640.0), Style { size: 11.0, color: 0x8E8E93, ..PLAIN });
}

/// Titles and texts in the middle, on colors that change.
fn cards(canvas: &mut Canvas<'_>) {
    canvas.gradient(canvas.whole, &[0x3A2A8C, 0x8A4BB8, 0xE58A6B]);
    canvas.write(
        Phrase::new("Why people like it", "選ばれる理由", "사람들이 좋아하는 이유", "大家喜歡它的原因"),
        (550.0, 86.0),
        Style { size: 32.0, weight: BOLD, color: WHITE, edge: Edge::Center, ..PLAIN },
        canvas.whole,
    );
    let cards = [
        (
            Icon::Bolt,
            Phrase::new("Fast", "速い", "빠른 속도", "速度快"),
            Phrase::new(
                "Everything happens on this PC, without waiting for a server.",
                "すべてこの PC の中で処理され、サーバを待つ必要はありません。",
                "모든 작업이 이 PC에서 이루어지므로 서버를 기다릴 필요가 없습니다.",
                "一切都在這台 PC 上完成，不必等待任何一台伺服器。",
            ),
        ),
        (
            Icon::Lock,
            Phrase::new("Private", "プライベート", "개인정보 보호", "保護隱私"),
            Phrase::new(
                "Your pictures never leave your computer unless you share them.",
                "共有しない限り、写真がコンピュータの外に出ることはありません。",
                "직접 공유하지 않는 한 사진은 절대로 컴퓨터를 떠나지 않습니다.",
                "除非你自己分享出去，否則圖片永遠不會離開你的電腦。",
            ),
        ),
        (
            Icon::Heart,
            Phrase::new("Simple", "シンプル", "간편함", "簡單"),
            Phrase::new(
                "One shortcut is all you have to remember, wherever you are.",
                "どこにいても、覚えるショートカットは 1 つだけです。",
                "어디에 있든 단축키 하나만 기억하면 모든 것을 할 수 있습니다.",
                "不管你在哪裡，只需要記住一個快速鍵就夠了。",
            ),
        ),
    ];
    for (index, (icon, title, text)) in cards.into_iter().enumerate() {
        let area = Frame::new(80.0 + index as f64 * 320.0, 140.0, 300.0, 320.0);
        let middle = area.middle_x();
        canvas.plate(area, WHITE, 20.0);
        canvas.icon(icon, Frame::new(middle - 18.0, 176.0, 36.0, 36.0), 0x8A4BB8);
        let centered = Style { edge: Edge::Center, ..PLAIN };
        canvas.write(title, (middle, 254.0), Style { size: 20.0, weight: STRONG, ..centered }, area);
        let note = Style { color: 0x5C5C66, width: Some(236.0), line_height: Some(20.0), ..centered };
        canvas.write(text, (middle, 286.0), note, area);
        let button = Frame::new(middle - 65.0, 396.0, 130.0, 34.0);
        canvas.plate(button, 0xF0E8F8, 17.0);
        canvas.write(
            Phrase::new("Learn more", "詳しく見る", "더 알아보기", "瞭解更多"),
            (middle, 418.0),
            Style { color: 0x7A3BA8, ..centered },
            button,
        );
    }
}

/// White captions on hills under an evening sky, with some grain as in a photo.
fn photo(canvas: &mut Canvas<'_>) {
    canvas.gradient(canvas.whole, &[0x1E3A5F, 0x5B7EA6, 0xD8A47F]);
    for (index, color) in [0x3E5C6E, 0x2F4A4F, 0x1F3436].into_iter().enumerate() {
        for step in 0..160 {
            let (step, order) = (f64::from(step), index as f64);
            let angle = step / 15.0 + order * 1.7;
            let height = 150.0 - 40.0 * order + 34.0 * angle.sin() + 12.0 * (3.1 * angle).sin();
            canvas.fill(Frame::new(step * 6.0, 600.0 - height, 6.0, height), color);
        }
    }
    canvas.grain(60_000);
    let white = Style { size: 15.0, color: WHITE, has_shadow: true, ..PLAIN };
    canvas.write(
        Phrase::new(
            "The light changes every minute",
            "光は刻一刻と変わる",
            "빛은 매 순간 달라진다",
            "光線每分鐘都在變化",
        ),
        (60.0, 470.0),
        Style { size: 34.0, weight: BOLD, ..white },
        canvas.whole,
    );
    canvas.write(
        Phrase::new(
            "Photographed from the northern shore in early spring",
            "早春の北岸から撮影しました",
            "이른 봄 북쪽 해안에서 촬영했습니다",
            "初春時在北邊的岸上拍攝",
        ),
        (60.0, 504.0),
        white,
        canvas.whole,
    );
    canvas.write(
        Phrase::new("Northern bay", "北の湾", "북쪽 만", "北方海灣"),
        (900.0, 60.0),
        Style { weight: STRONG, edge: Edge::Trailing, ..white },
        canvas.whole,
    );
    canvas.keep("06:42", (60.0, 60.0), white);
}
