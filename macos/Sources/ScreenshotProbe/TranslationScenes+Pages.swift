import AppKit

// The texts are what these screens would really say, in every language as long as they are there.
extension TranslationScene {
    /// The page of the approved picture.
    static let web = TranslationScene(name: "web page", size: CGSize(width: 1280, height: 720)) { canvas in
        canvas.fill(canvas.whole, 0xFFFFFF)
        canvas.fill(CGRect(x: 0, y: 0, width: 1280, height: 56), 0xF6F6F8)
        canvas.symbol("sparkles", in: CGRect(x: 40, y: 18, width: 20, height: 20), 0x3860EC)
        let bar = CGRect(x: 0, y: 0, width: 1280, height: 56), entry = Style(size: 13, weight: .medium, color: 0x3C3F4A)
        canvas.write(Phrase("Product", "製品", "제품", "產品"), at: CGPoint(x: 120, y: 33), entry, in: bar)
        canvas.write(Phrase("Pricing", "料金", "요금", "價格"), at: CGPoint(x: 220, y: 33), entry, in: bar)
        canvas.write(Phrase("Documentation", "ドキュメント", "문서", "說明文件"), at: CGPoint(x: 320, y: 33), entry, in: bar)
        canvas.write(Phrase("Release notes", "リリースノート", "릴리스 노트", "版本資訊"), at: CGPoint(x: 460, y: 33), entry, in: bar)

        let page = CGRect(x: 80, y: 57, width: 700, height: 662), title = Style(size: 30, weight: .bold)
        let note = Style(size: 13, color: 0x6B707F, width: 400, lineHeight: 19), step = Style(size: 15, weight: .semibold)
        canvas.write(
            Phrase("Getting started with Aurora", "Aurora を使い始める", "Aurora 시작하기", "開始使用 Aurora"), at: CGPoint(x: 100, y: 122), title, in: page)
        canvas.write(
            Phrase(
                "Set up your workspace in three steps. No account required.", "3 つのステップでワークスペースを設定できます。登録は不要です。",
                "세 단계로 작업 공간을 설정하세요. 계정은 필요하지 않습니다.", "三個步驟設定好你的工作區，不需要註冊帳號。"),
            at: CGPoint(x: 100, y: 152), Style(size: 15, color: 0x6B707F), in: page)
        let steps: [(title: Phrase, text: Phrase)] = [
            (Phrase("Install the command line tools", "コマンドラインツールをインストール", "명령줄 도구 설치", "安裝命令列工具"),
             Phrase(
                "Works on every Mac. The download is about 12 MB.", "すべての Mac で動作します。ダウンロードは約 12 MB です。",
                "모든 Mac에서 작동합니다. 다운로드 용량은 약 12 MB입니다.", "每一台 Mac 都能用，下載大小約 12 MB。")),
            (Phrase("Connect a project", "プロジェクトを接続", "프로젝트 연결", "連接專案"),
             Phrase(
                "Point Aurora at any folder. It watches for changes and rebuilds only what you touched.",
                "任意のフォルダを Aurora に指定してください。変更を監視し、変更した部分だけを再ビルドします。",
                "Aurora가 볼 폴더를 지정하세요. 변경 사항을 감시하고 바뀐 부분만 다시 빌드합니다.", "把 Aurora 指向任何資料夾，它會監看變更，只重新建置你改過的部分。")),
            (Phrase("Share a preview", "プレビューを共有", "미리보기 공유", "分享預覽"),
             Phrase(
                "Every build gets a private link that expires after 24 hours.", "ビルドごとに 24 時間で無効になる非公開リンクが作成されます。",
                "빌드마다 24시간 후 만료되는 비공개 링크가 생성됩니다.", "每次建置都會產生一個私人連結，24 小時後失效。")),
        ]
        for (index, content) in steps.enumerated() {
            let top = 196 + CGFloat(index) * 118
            canvas.fill(CGRect(x: 100, y: top, width: 26, height: 26), 0xE4E9FC, radius: 13)
            canvas.keep("\(index + 1)", at: CGPoint(x: 113, y: top + 18), Style(size: 13, weight: .semibold, color: 0x3860EC, edge: .center))
            canvas.write(content.title, at: CGPoint(x: 142, y: top + 18), step, in: page)
            canvas.write(content.text, at: CGPoint(x: 142, y: top + 41), note, in: page)
        }
        canvas.fill(CGRect(x: 142, y: 250, width: 160, height: 26), 0xF1F1F3, radius: 5)
        canvas.keep("brew install aurora", at: CGPoint(x: 152, y: 267), Style(size: 12, isCode: true))
        let first = CGRect(x: 100, y: 568, width: 150, height: 38), second = CGRect(x: 264, y: 568, width: 150, height: 38)
        canvas.fill(first, 0x3860EC, radius: 9)
        canvas.write(
            Phrase("Create project", "プロジェクトを作成", "프로젝트 만들기", "建立專案"), at: CGPoint(x: first.midX, y: 592),
            Style(size: 14, weight: .semibold, color: 0xFFFFFF, edge: .center), in: first)
        canvas.fill(second, 0xEBEFFD, radius: 9)
        canvas.write(
            Phrase("Read the docs", "ドキュメントを読む", "문서 읽기", "閱讀文件"), at: CGPoint(x: second.midX, y: 592),
            Style(size: 14, weight: .medium, color: 0x3860EC, edge: .center), in: second)
        canvas.keep("https://aurora.example/docs", at: CGPoint(x: 100, y: 648), Style(size: 12, color: 0x8A8F9C))

        let card = CGRect(x: 830, y: 96, width: 350, height: 420)
        canvas.fill(card, 0xF6F7FB, radius: 18)
        canvas.write(Phrase("Build time", "ビルド時間", "빌드 시간", "建置時間"), at: CGPoint(x: 856, y: 134), step, in: card)
        canvas.write(
            Phrase("Last 7 days", "過去 7 日間", "최근 7일", "最近 7 天"), at: CGPoint(x: 856, y: 155), Style(size: 12, color: 0x6B707F), in: card)
        let heights: [CGFloat] = [212, 180, 194, 138, 120, 102, 84]
        for (index, height) in heights.enumerated() {
            canvas.fill(CGRect(x: 858 + CGFloat(index) * 42, y: 440 - height, width: 26, height: height), index == 6 ? 0x3860EC : 0xC9D5FA, radius: 5)
        }
        canvas.write(
            Phrase("1.8 s average", "平均 1.8 秒", "평균 1.8초", "平均 1.8 秒"), at: CGPoint(x: 856, y: 486),
            Style(size: 13, weight: .medium, color: 0x3860EC), in: card)
    }

    /// Paragraphs, a list and a second title, as in a word processor.
    static let document = TranslationScene(name: "document", size: CGSize(width: 760, height: 700)) { canvas in
        canvas.fill(canvas.whole, 0xE9E9EC)
        let paper = CGRect(x: 60, y: 30, width: 640, height: 670)
        canvas.fill(paper, 0xFFFFFF)
        let text = Style(size: 14, color: 0x2A2A2E, width: 500, lineHeight: 23)
        canvas.write(
            Phrase("A week on the coast", "海辺での一週間", "바닷가에서 보낸 일주일", "海邊的一週"), at: CGPoint(x: 130, y: 104),
            Style(size: 28, weight: .bold), in: paper)
        canvas.write(
            Phrase(
                "We left the city before sunrise and followed the old road along the cliffs. By noon the fog had lifted, and the whole bay lay in "
                    + "front of us like a sheet of glass.",
                "私たちは日の出前に街を出て、崖沿いの古い道をたどりました。昼には霧が晴れ、湾全体が一枚のガラスのように目の前に広がっていました。",
                "우리는 해가 뜨기 전에 도시를 떠나 절벽을 따라 난 옛길을 달렸습니다. 정오가 되자 안개가 걷히고 만 전체가 유리판처럼 눈앞에 펼쳐졌습니다.",
                "我們在日出前離開城市，沿著懸崖旁的老路前進。到了中午霧氣散去，整個海灣像一片玻璃般展現在眼前，連遠方的小島都看得一清二楚。"),
            at: CGPoint(x: 130, y: 146), text, in: paper)
        canvas.write(Phrase("What to bring", "持ち物", "준비물", "要帶的東西"), at: CGPoint(x: 130, y: 288), Style(size: 19, weight: .semibold), in: paper)
        let list = [
            Phrase("A light jacket for the evenings", "夜のための薄手の上着", "저녁에 입을 가벼운 겉옷", "晚上穿的薄外套"),
            Phrase("Comfortable shoes and plenty of water", "歩きやすい靴とたっぷりの水", "편한 신발과 충분한 물", "好走的鞋子和足夠的水"),
            Phrase(
                "A map, because there is no signal behind the lighthouse", "灯台の先は電波が届かないので地図", "등대 뒤쪽은 신호가 없으므로 지도",
                "地圖，因為燈塔後面沒有訊號"),
        ]
        for (index, item) in list.enumerated() {
            let base = 322 + CGFloat(index) * 30
            canvas.keep("•", at: CGPoint(x: 134, y: base), Style(size: 14, color: 0x2A2A2E))
            canvas.write(item, at: CGPoint(x: 150, y: base), Style(size: 14, color: 0x2A2A2E), in: paper)
        }
        canvas.write(Phrase("Getting there", "行き方", "가는 방법", "交通方式"), at: CGPoint(x: 130, y: 440), Style(size: 19, weight: .semibold), in: paper)
        canvas.write(
            Phrase(
                "The boat leaves at 9:30 every morning. Tickets are sold at the small kiosk next to the harbor, and children travel free of charge.",
                "船は毎朝 9:30 に出発します。切符は港の隣にある小さな売店で販売しており、子どもは無料で乗船できます。",
                "배는 매일 아침 9:30에 출발합니다. 표는 항구 옆에 있는 작은 매점에서 판매하며, 어린이는 무료로 탈 수 있습니다.",
                "船每天早上 9:30 出發。船票在港口旁邊的小售票亭販售，兒童可以免費搭乘，團體請在前一天先打電話預約座位。"),
            at: CGPoint(x: 130, y: 474), text, in: paper)
        canvas.keep("coast-2026.pdf", at: CGPoint(x: 130, y: 640), Style(size: 11, color: 0x8E8E93))
    }

    /// Titles and texts in the middle, on colors that change.
    static let cards = TranslationScene(name: "cards on a gradient", size: CGSize(width: 1100, height: 560)) { canvas in
        canvas.gradient(canvas.whole, [0x3A2A8C, 0x8A4BB8, 0xE58A6B])
        canvas.write(
            Phrase("Why people like it", "選ばれる理由", "사람들이 좋아하는 이유", "大家喜歡它的原因"), at: CGPoint(x: 550, y: 86),
            Style(size: 32, weight: .bold, color: 0xFFFFFF, edge: .center), in: canvas.whole)
        let cards: [(symbol: String, title: Phrase, text: Phrase)] = [
            ("bolt.fill", Phrase("Fast", "速い", "빠른 속도", "速度快"), Phrase(
                "Everything happens on this Mac, without waiting for a server.", "すべてこの Mac の中で処理され、サーバを待つ必要はありません。",
                "모든 작업이 이 Mac에서 이루어지므로 서버를 기다릴 필요가 없습니다.", "一切都在這台 Mac 上完成，不必等待任何一台伺服器。")),
            ("lock.fill", Phrase("Private", "プライベート", "개인정보 보호", "保護隱私"), Phrase(
                "Your pictures never leave your computer unless you share them.", "共有しない限り、写真がコンピュータの外に出ることはありません。",
                "직접 공유하지 않는 한 사진은 절대로 컴퓨터를 떠나지 않습니다.", "除非你自己分享出去，否則圖片永遠不會離開你的電腦。")),
            ("heart.fill", Phrase("Simple", "シンプル", "간편함", "簡單"), Phrase(
                "One shortcut is all you have to remember, wherever you are.", "どこにいても、覚えるショートカットは 1 つだけです。",
                "어디에 있든 단축키 하나만 기억하면 모든 것을 할 수 있습니다.", "不管你在哪裡，只需要記住一個快速鍵就夠了。")),
        ]
        for (index, card) in cards.enumerated() {
            let area = CGRect(x: 80 + CGFloat(index) * 320, y: 140, width: 300, height: 320)
            canvas.fill(area, 0xFFFFFF, radius: 20)
            canvas.symbol(card.symbol, in: CGRect(x: area.midX - 18, y: 176, width: 36, height: 36), 0x8A4BB8)
            canvas.write(card.title, at: CGPoint(x: area.midX, y: 254), Style(size: 20, weight: .semibold, edge: .center), in: area)
            canvas.write(
                card.text, at: CGPoint(x: area.midX, y: 286), Style(size: 13, color: 0x5C5C66, edge: .center, width: 236, lineHeight: 20), in: area)
            let button = CGRect(x: area.midX - 65, y: 396, width: 130, height: 34)
            canvas.fill(button, 0xF0E8F8, radius: 17)
            canvas.write(
                Phrase("Learn more", "詳しく見る", "더 알아보기", "瞭解更多"), at: CGPoint(x: button.midX, y: 418),
                Style(size: 13, weight: .medium, color: 0x7A3BA8, edge: .center), in: button)
        }
    }

    /// White captions on hills under an evening sky, with some grain as in a photo.
    static let photo = TranslationScene(name: "captions on a photo", size: CGSize(width: 960, height: 600)) { canvas in
        canvas.gradient(canvas.whole, [0x1E3A5F, 0x5B7EA6, 0xD8A47F])
        let hills: [UInt32] = [0x3E5C6E, 0x2F4A4F, 0x1F3436]
        for (index, color) in hills.enumerated() {
            for step in 0..<160 {
                let angle: CGFloat = CGFloat(step) / 15 + CGFloat(index) * 1.7, wave: CGFloat = 34 * sin(angle) + 12 * sin(3.1 * angle)
                let height: CGFloat = 150 - 40 * CGFloat(index) + wave
                canvas.fill(CGRect(x: CGFloat(step) * 6, y: 600 - height, width: 6, height: height), color)
            }
        }
        canvas.grain(60_000)
        let white = Style(size: 15, color: 0xFFFFFF, hasShadow: true)
        canvas.write(
            Phrase("The light changes every minute", "光は刻一刻と変わる", "빛은 매 순간 달라진다", "光線每分鐘都在變化"), at: CGPoint(x: 60, y: 470),
            Style(size: 34, weight: .bold, color: 0xFFFFFF, hasShadow: true), in: canvas.whole)
        canvas.write(
            Phrase(
                "Photographed from the northern shore in early spring", "早春の北岸から撮影しました", "이른 봄 북쪽 해안에서 촬영했습니다", "初春時在北邊的岸上拍攝"),
            at: CGPoint(x: 60, y: 504), white, in: canvas.whole)
        canvas.write(
            Phrase("Northern bay", "北の湾", "북쪽 만", "北方海灣"), at: CGPoint(x: 900, y: 60),
            Style(size: 15, weight: .semibold, color: 0xFFFFFF, edge: .trailing, hasShadow: true), in: canvas.whole)
        canvas.keep("06:42", at: CGPoint(x: 60, y: 60), white)
    }
}
