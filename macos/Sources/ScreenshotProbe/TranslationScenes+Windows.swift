import AppKit

extension TranslationScene {
    /// A sidebar with icons, and rows with their values on the right.
    static let settings = TranslationScene(name: "settings window", size: CGSize(width: 860, height: 560)) { canvas in
        canvas.fill(canvas.whole, 0xF5F5F7)
        let sidebar = CGRect(x: 0, y: 0, width: 250, height: 560)
        canvas.fill(sidebar, 0xE6E6EA)
        lights(on: canvas)
        let entries: [(symbol: String, color: UInt32, name: Phrase)] = [
            ("gearshape.fill", 0x8E8E93, Phrase("General", "一般", "일반", "一般")),
            ("paintbrush.fill", 0x3478F6, Phrase("Appearance", "外観", "화면 모드", "外觀")),
            ("bell.badge.fill", 0xEB4E3D, Phrase("Notifications", "通知", "알림", "通知")),
            ("speaker.wave.2.fill", 0xEA445A, Phrase("Sound", "サウンド", "사운드", "聲音")),
            ("keyboard.fill", 0x8E8E93, Phrase("Keyboard", "キーボード", "키보드", "鍵盤")),
            ("hand.raised.fill", 0x3478F6, Phrase("Privacy & Security", "プライバシーとセキュリティ", "개인정보 보호 및 보안", "隱私權與安全性")),
            ("battery.100", 0x65C466, Phrase("Battery", "バッテリー", "배터리", "電池")),
        ]
        for (index, entry) in entries.enumerated() {
            let row = CGRect(x: 10, y: 56 + CGFloat(index) * 32, width: 230, height: 30), isChosen = index == 1
            if isChosen { canvas.fill(row, 0x0A64D8, radius: 7) }
            let icon = CGRect(x: 18, y: row.minY + 5, width: 20, height: 20)
            canvas.fill(icon, entry.color, radius: 5)
            canvas.symbol(entry.symbol, in: icon.insetBy(dx: 4, dy: 4), 0xFFFFFF)
            canvas.write(entry.name, at: CGPoint(x: 46, y: row.midY + 4.5), Style(size: 13, color: isChosen ? 0xFFFFFF : 0x1C1C1E), in: row)
        }

        let whole = CGRect(x: 250, y: 0, width: 610, height: 560), label = Style(size: 13), title = Style(size: 13, weight: .semibold)
        canvas.write(Phrase("Appearance", "外観", "화면 모드", "外觀"), at: CGPoint(x: 278, y: 42), Style(size: 17, weight: .bold), in: whole)
        let rows: [(name: Phrase, value: Phrase)] = [
            (Phrase("Accent color", "アクセントカラー", "강조 색상", "強調顏色"), Phrase("Blue", "ブルー", "파란색", "藍色")),
            (Phrase("Sidebar icon size", "サイドバーのアイコンサイズ", "사이드바 아이콘 크기", "側邊欄圖像大小"), Phrase("Medium", "中くらい", "중간", "中等")),
            (Phrase("Show scroll bars", "スクロールバーを表示", "스크롤 막대 보기", "顯示捲軸"),
             Phrase("When scrolling", "スクロール時に表示", "스크롤할 때", "捲動時")),
        ]
        let group = CGRect(x: 270, y: 62, width: 566, height: 126)
        canvas.fill(group, 0xFFFFFF, radius: 10)
        for (index, row) in rows.enumerated() {
            let base = group.minY + 26 + CGFloat(index) * 42
            if index > 0 { canvas.fill(CGRect(x: 286, y: base - 26, width: 534, height: 1), 0xE5E5EA) }
            canvas.write(row.name, at: CGPoint(x: 286, y: base), label, in: group)
            canvas.write(row.value, at: CGPoint(x: 820, y: base), Style(size: 13, color: 0x86868B, edge: .trailing), in: group)
        }

        canvas.write(Phrase("Windows", "ウインドウ", "윈도우", "視窗"), at: CGPoint(x: 278, y: 222), title, in: whole)
        let switches: [(name: Phrase, note: Phrase)] = [
            (Phrase("Tint windows with the wallpaper color", "壁紙の色をウインドウに反映", "배경화면 색상을 윈도우에 적용", "以背景圖片顏色為視窗著色"),
             Phrase(
                "Windows take on some of the color behind them.", "ウインドウに背後の色が少し映り込みます。", "윈도우에 뒤에 있는 색상이 약간 비칩니다.",
                "視窗會帶一點後方的顏色。")),
            (Phrase("Close windows when quitting an app", "アプリの終了時にウインドウを閉じる", "앱을 종료할 때 윈도우 닫기", "結束 App 時關閉視窗"),
             Phrase(
                "Open documents are not restored the next time.", "開いていた書類は次回復元されません。", "열려 있던 문서는 다음에 복원되지 않습니다.",
                "下次不會重新打開之前的文件。")),
        ]
        let box = CGRect(x: 270, y: 236, width: 566, height: 124)
        canvas.fill(box, 0xFFFFFF, radius: 10)
        for (index, row) in switches.enumerated() {
            let top = box.minY + CGFloat(index) * 62, knob = CGRect(x: 782, y: top + 20, width: 38, height: 22)
            if index > 0 { canvas.fill(CGRect(x: 286, y: top, width: 534, height: 1), 0xE5E5EA) }
            canvas.write(row.name, at: CGPoint(x: 286, y: top + 26), label, in: box)
            canvas.write(row.note, at: CGPoint(x: 286, y: top + 44), Style(size: 11, color: 0x86868B), in: box)
            canvas.fill(knob, index == 0 ? 0x34C759 : 0xD9D9DE, radius: 11)
            canvas.fill(CGRect(x: index == 0 ? knob.maxX - 20 : knob.minX + 2, y: knob.minY + 2, width: 18, height: 18), 0xFFFFFF, radius: 9)
        }

        let cancel = CGRect(x: 632, y: 510, width: 96, height: 28), apply = CGRect(x: 740, y: 510, width: 96, height: 28)
        canvas.fill(cancel, 0xFFFFFF, radius: 6)
        canvas.stroke(cancel, 0xD2D2D7, radius: 6)
        canvas.write(Phrase("Cancel", "キャンセル", "취소", "取消"), at: CGPoint(x: cancel.midX, y: 528.5), Style(size: 13, edge: .center), in: cancel)
        canvas.fill(apply, 0x007AFF, radius: 6)
        canvas.write(
            Phrase("Apply", "適用", "적용", "套用"), at: CGPoint(x: apply.midX, y: 528.5), Style(size: 13, weight: .medium, color: 0xFFFFFF, edge: .center),
            in: apply)
    }

    /// Bubbles that are just as large as their text.
    static let chat = TranslationScene(name: "chat", size: CGSize(width: 720, height: 620)) { canvas in
        canvas.fill(canvas.whole, 0xFFFFFF)
        let bar = CGRect(x: 0, y: 0, width: 720, height: 52)
        canvas.fill(bar, 0xF6F6F6)
        canvas.write(
            Phrase("Weekend trip", "週末の旅行", "주말 여행", "週末小旅行"), at: CGPoint(x: 360, y: 32), Style(size: 14, weight: .semibold, edge: .center), in: bar)
        canvas.keep("09:41", at: CGPoint(x: 360, y: 80), Style(size: 11, color: 0x8E8E93, edge: .center))
        let messages: [(isOwn: Bool, text: Phrase)] = [
            (false, Phrase(
                "Has anybody looked at the weather for Saturday? I am worried about the mountain road.",
                "誰か土曜日の天気を見ましたか？山道のことが少し心配です。", "누가 토요일 날씨 확인했어요? 산길이 조금 걱정돼요.",
                "有人看過星期六的天氣嗎？我有點擔心那段山路。")),
            (true, Phrase(
                "Sunny all day, only a little wind in the evening. We can take the longer way along the river.",
                "一日中晴れで、夕方に少し風があるだけです。川沿いの長い道を通れますよ。", "하루 종일 맑고 저녁에 바람만 조금 불어요. 강을 따라 더 긴 길로 갈 수 있어요.",
                "整天都是晴天，只有傍晚有一點風。我們可以走沿著河邊比較長的那條路。")),
            (false, Phrase(
                "Great! Then I will bring the big tent and something to cook for everybody.", "いいですね！では大きいテントとみんなの分の食材を持っていきます。",
                "좋아요! 그럼 제가 큰 텐트와 모두가 먹을 요리 재료를 가져갈게요.", "太好了！那我帶大帳篷，還有大家一起煮的食材。")),
            (true, Phrase(
                "Perfect. Let us meet in front of the station and drive from there together.", "完璧です。駅前に集合して、そこから一緒に車で行きましょう。",
                "완벽해요. 역 앞에서 만나서 거기서부터 같이 운전해서 가요.", "完美。我們在車站前面集合，再從那裡一起開車過去。")),
        ]
        var top: CGFloat = 100
        for message in messages {
            let style = Style(size: 14, color: message.isOwn ? 0xFFFFFF : 0x1C1C1E, width: 300, lineHeight: 20)
            let size = canvas.size(of: message.text, style), width = ceil(size.width) + 28
            let bubble = CGRect(x: message.isOwn ? 696 - width : 24, y: top, width: width, height: size.height + 18)
            canvas.fill(bubble, message.isOwn ? 0x0A7CFF : 0xE9E9EB, radius: 17)
            canvas.write(message.text, at: CGPoint(x: bubble.minX + 14, y: bubble.minY + 24), style, in: bubble)
            top = bubble.maxY + 14
        }
        let field = CGRect(x: 56, y: 572, width: 600, height: 34)
        canvas.symbol("plus.circle.fill", in: CGRect(x: 20, y: 577, width: 24, height: 24), 0x8E8E93)
        canvas.stroke(field, 0xD8D8DC, radius: 17)
        canvas.write(Phrase("Message", "メッセージ", "메시지", "訊息"), at: CGPoint(x: 72, y: 594), Style(size: 14, color: 0xBFBFC4), in: field)
        canvas.symbol("mic", in: CGRect(x: 670, y: 578, width: 22, height: 22), 0x8E8E93)
    }

    /// Code stays, and what people have written about it does not.
    static let editor = TranslationScene(name: "dark code editor", size: CGSize(width: 900, height: 430)) { canvas in
        canvas.fill(canvas.whole, 0x1E1F26)
        canvas.fill(CGRect(x: 0, y: 0, width: 900, height: 40), 0x2A2B33)
        canvas.keep("FloatingPanel.swift", at: CGPoint(x: 90, y: 25), Style(size: 12, color: 0xD6D7DD))
        lights(on: canvas)
        let front = Phrase(
            "Keeps the panel in front of all other windows", "パネルを常にほかのウインドウの手前に表示する", "패널을 항상 다른 윈도우 앞에 둔다",
            "讓面板一直在其他視窗前面")
        let once = Phrase("Called once when the app starts", "アプリの起動時に一度だけ呼ばれる", "앱이 시작될 때 한 번만 호출된다", "只在 App 啟動時呼叫一次")
        let screen = Phrase("Nothing to do without a screen", "画面がなければ何もしない", "화면이 없으면 할 일이 없다", "沒有螢幕就什麼都不做")
        let focus = Phrase("Does not take the focus", "フォーカスは奪わない", "포커스를 빼앗지 않는다", "不搶走鍵盤焦點")
        let moved = Phrase("The user may have moved it before", "ユーザーが動かしたかもしれない", "사용자가 옮겼을 수도 있다", "使用者可能已經移動過它")
        let lines: [(indent: Int, code: String, comment: Phrase?)] = [
            (0, "import AppKit", nil), (0, "", nil), (0, "", front), (0, "final class FloatingPanel: NSPanel {", nil), (1, "let margin = 12.0", nil),
            (0, "", nil), (1, "", once), (1, "func show(at point: CGPoint) {", nil), (2, "guard let area = screen?.visibleFrame else {", nil),
            (3, "return", screen), (2, "}", nil), (2, "", moved), (2, "if !area.contains(frame) { setFrameOrigin(point) }", nil),
            (2, "orderFrontRegardless()", focus), (1, "}", nil), (0, "}", nil),
        ]
        let code = Style(size: 13, color: 0xD6D7DD, isCode: true), comment = Style(size: 13, color: 0x7F8C98, isCode: true)
        for (index, line) in lines.enumerated() {
            let base = 74 + CGFloat(index) * 19
            canvas.keep("\(index + 1)", at: CGPoint(x: 44, y: base), Style(size: 11, color: 0x5C5E6A, edge: .trailing, isCode: true))
            var x = 64 + CGFloat(line.indent) * 32
            if !line.code.isEmpty { x = canvas.keep(line.code + "  ", at: CGPoint(x: x, y: base), code) }
            guard let text = line.comment else { continue }
            x = canvas.keep("// ", at: CGPoint(x: x, y: base), comment)
            canvas.write(text, at: CGPoint(x: x, y: base), comment, in: CGRect(x: 56, y: 40, width: 844, height: 354))
        }
        let status = CGRect(x: 0, y: 400, width: 900, height: 30), small = Style(size: 11, color: 0xA9ABB6)
        canvas.fill(status, 0x2A2B33)
        canvas.write(Phrase("Build succeeded", "ビルドに成功しました", "빌드 성공", "建置成功"), at: CGPoint(x: 20, y: 419), small, in: status)
        canvas.write(
            Phrase("No issues", "問題はありません", "문제 없음", "沒有問題"), at: CGPoint(x: 880, y: 419),
            Style(size: 11, color: 0xA9ABB6, edge: .trailing), in: status)
    }

    /// Entries with their shortcuts. One is chosen, and one is off.
    static let menu = TranslationScene(name: "menu", size: CGSize(width: 340, height: 380)) { canvas in
        canvas.gradient(canvas.whole, [0x6E8FC9, 0xA9B8E0])
        let menu = CGRect(x: 24, y: 20, width: 292, height: 338)
        canvas.fill(menu, 0xF4F4F7, radius: 11)
        canvas.stroke(menu, 0xC9CAD2, radius: 11)
        let entries: [(name: Phrase, keys: String)?] = [
            (Phrase("New Window", "新規ウインドウ", "새로운 윈도우", "新增視窗"), "⌘N"),
            (Phrase("Open…", "開く…", "열기…", "打開…"), "⌘O"),
            (Phrase("Open Recent", "最近使った項目を開く", "최근 사용 열기", "打開最近使用過的檔案"), ""), nil,
            (Phrase("Undo", "取り消す", "실행 취소", "還原"), "⌘Z"),
            (Phrase("Redo", "やり直す", "실행 복귀", "重做"), "⇧⌘Z"),
            (Phrase("Copy", "コピー", "복사하기", "拷貝"), "⌘C"),
            (Phrase("Paste", "ペースト", "붙여넣기", "貼上"), "⌘V"), nil,
            (Phrase("Show Toolbar", "ツールバーを表示", "도구 막대 보기", "顯示工具列"), "⌥⌘T"),
            (Phrase("Enter Full Screen", "フルスクリーンにする", "전체 화면 시작", "進入全螢幕"), "⌃⌘F"),
        ]
        var top = menu.minY + 8
        for (index, entry) in entries.enumerated() {
            guard let entry else {
                canvas.fill(CGRect(x: menu.minX + 14, y: top + 7, width: menu.width - 28, height: 1), 0xD5D5DB)
                top += 15
                continue
            }
            let row = CGRect(x: menu.minX + 6, y: top, width: menu.width - 12, height: 30), isChosen = index == 2, base = row.midY + 4.5
            let color: UInt32 = isChosen ? 0xFFFFFF : index == 5 ? 0xB4B4BA : 0x1C1C1E
            if isChosen {
                canvas.fill(row, 0x2F6FE4, radius: 7)
                canvas.symbol("chevron.right", in: CGRect(x: row.maxX - 20, y: row.midY - 5, width: 10, height: 10), 0xFFFFFF)
            }
            if index == 9 { canvas.symbol("checkmark", in: CGRect(x: row.minX + 9, y: row.midY - 5, width: 10, height: 10), 0x1C1C1E) }
            canvas.write(entry.name, at: CGPoint(x: row.minX + 28, y: base), Style(size: 13, color: color), in: row)
            if !entry.keys.isEmpty {
                let pale: UInt32 = index == 5 ? 0xB4B4BA : 0x808086
                canvas.keep(entry.keys, at: CGPoint(x: row.maxX - 12, y: base), Style(size: 13, color: pale, edge: .trailing))
            }
            top += 30
        }
    }

    /// Columns that begin and end at the same places, with labels in color.
    static let table = TranslationScene(name: "table", size: CGSize(width: 860, height: 360)) { canvas in
        canvas.fill(canvas.whole, 0xFFFFFF)
        canvas.fill(CGRect(x: 0, y: 0, width: 860, height: 40), 0xF2F2F5)
        /// From where to where each column goes.
        func cell(_ column: Int, _ top: CGFloat, _ height: CGFloat) -> CGRect {
            let edges: [CGFloat] = [16, 330, 500, 680, 844]
            return CGRect(x: edges[column], y: top, width: edges[column + 1] - edges[column], height: height)
        }
        let head = Style(size: 12, weight: .semibold, color: 0x6B6B73)
        canvas.write(Phrase("Name", "名前", "이름", "名稱"), at: CGPoint(x: 28, y: 25), head, in: cell(0, 0, 40))
        canvas.write(Phrase("Status", "ステータス", "상태", "狀態"), at: CGPoint(x: 342, y: 25), head, in: cell(1, 0, 40))
        canvas.write(Phrase("Modified", "変更日", "수정한 날짜", "修改日期"), at: CGPoint(x: 512, y: 25), head, in: cell(2, 0, 40))
        canvas.write(
            Phrase("Size", "サイズ", "크기", "大小"), at: CGPoint(x: 832, y: 25), Style(size: 12, weight: .semibold, color: 0x6B6B73, edge: .trailing),
            in: cell(3, 0, 40))
        let done = Phrase("Finished", "完了しました", "완료됨", "已完成"), waiting = Phrase("Waiting", "待っています", "대기 중", "等待中")
        let rows: [(name: Phrase, isDone: Bool, date: String, size: String)] = [
            (Phrase("Quarterly report", "四半期レポート", "분기 보고서", "季度報告"), true, "2026-12-28", "12.4 MB"),
            (Phrase("Notes from the last meeting", "前回の会議のメモ", "지난 회의 메모", "上次會議的記錄"), true, "2026-12-27", "84 KB"),
            (Phrase("Holiday photos", "休暇の写真", "휴가 사진", "假期照片"), false, "2026-12-21", "1.8 GB"),
            (Phrase("Travel budget", "旅行の予算", "여행 예산", "旅遊預算"), false, "2026-12-19", "212 KB"),
            (Phrase("Plan for the garden", "庭の計画", "정원 계획", "花園的規劃"), true, "2026-11-30", "3.1 MB"),
            (Phrase("Old contracts", "古い契約書", "지난 계약서", "舊的合約"), false, "2026-10-02", "640 KB"),
        ]
        for (index, row) in rows.enumerated() {
            let top = 40 + CGFloat(index) * 50, base = top + 30
            canvas.fill(CGRect(x: 16, y: top + 49, width: 828, height: 1), 0xE7E7EC)
            canvas.write(row.name, at: CGPoint(x: 28, y: base), Style(size: 13), in: cell(0, top, 50))
            let badge = CGRect(x: 342, y: top + 14, width: 104, height: 23)
            canvas.fill(badge, row.isDone ? 0xDDF5E3 : 0xFFEFD2, radius: 11.5)
            canvas.write(
                row.isDone ? done : waiting, at: CGPoint(x: badge.midX, y: top + 29.5),
                Style(size: 11, weight: .medium, color: row.isDone ? 0x1F7A3A : 0x8A5A00, edge: .center), in: badge)
            canvas.keep(row.date, at: CGPoint(x: 512, y: base), Style(size: 13, color: 0x6B6B73))
            canvas.keep(row.size, at: CGPoint(x: 832, y: base), Style(size: 13, color: 0x6B6B73, edge: .trailing))
        }
    }

    /// Labels below icons, a field, tabs and buttons.
    static let toolbar = TranslationScene(name: "toolbar with buttons", size: CGSize(width: 1080, height: 240)) { canvas in
        canvas.fill(canvas.whole, 0xFFFFFF)
        canvas.fill(CGRect(x: 0, y: 0, width: 1080, height: 76), 0xF0F0F3)
        let tools: [(symbol: String, name: Phrase)] = [
            ("arrowshape.turn.up.left", Phrase("Reply", "返信", "답장", "回覆")), ("arrowshape.turn.up.right", Phrase("Forward", "転送", "전달", "轉寄")),
            ("archivebox", Phrase("Archive", "アーカイブ", "보관", "封存")), ("trash", Phrase("Delete", "削除する", "삭제", "刪除")),
            ("flag", Phrase("Flag", "フラグ", "깃발", "旗標")), ("folder", Phrase("Move", "移動する", "이동", "搬移")),
        ]
        for (index, tool) in tools.enumerated() {
            let area = CGRect(x: 24 + CGFloat(index) * 92, y: 6, width: 84, height: 64)
            canvas.symbol(tool.symbol, in: CGRect(x: area.midX - 11, y: 14, width: 22, height: 22), 0x4A4A50)
            canvas.write(tool.name, at: CGPoint(x: area.midX, y: 57), Style(size: 11, color: 0x4A4A50, edge: .center), in: area)
        }
        let field = CGRect(x: 800, y: 22, width: 256, height: 32)
        canvas.fill(field, 0xFFFFFF, radius: 8)
        canvas.stroke(field, 0xD4D4DA, radius: 8)
        canvas.symbol("magnifyingglass", in: CGRect(x: 810, y: 31, width: 14, height: 14), 0x808086)
        canvas.write(Phrase("Search", "検索", "검색", "搜尋"), at: CGPoint(x: 832, y: 42.5), Style(size: 13, color: 0xA0A0A6), in: field)

        let tabs = CGRect(x: 24, y: 100, width: 330, height: 32)
        canvas.fill(tabs, 0xE8E8EC, radius: 8)
        let names = [
            Phrase("All", "すべて", "전체", "全部"), Phrase("Unread", "未読", "읽지 않음", "未讀"), Phrase("With files", "ファイル付き", "파일 있음", "附有檔案"),
        ]
        for (index, name) in names.enumerated() {
            let tab = CGRect(x: tabs.minX + 2 + CGFloat(index) * 109, y: 102, width: 108, height: 28)
            if index == 0 { canvas.fill(tab, 0xFFFFFF, radius: 6) }
            canvas.write(name, at: CGPoint(x: tab.midX, y: 120.5), Style(size: 13, weight: index == 0 ? .semibold : .regular, edge: .center), in: tab)
        }
        let sync = CGRect(x: 770, y: 100, width: 110, height: 32), new = CGRect(x: 892, y: 100, width: 164, height: 32)
        canvas.fill(sync, 0xE8E8EC, radius: 8)
        canvas.write(
            Phrase("Synchronize", "同期する", "동기화", "同步"), at: CGPoint(x: sync.midX, y: 120.5), Style(size: 13, weight: .medium, edge: .center),
            in: sync)
        canvas.fill(new, 0x34A853, radius: 8)
        canvas.symbol("square.and.pencil", in: CGRect(x: new.minX + 14, y: 108, width: 15, height: 15), 0xFFFFFF)
        canvas.write(
            Phrase("New message", "新規メッセージ", "새로운 메시지", "寫新郵件"), at: CGPoint(x: new.minX + 38, y: 120.5),
            Style(size: 13, weight: .semibold, color: 0xFFFFFF), in: new)
        canvas.write(
            Phrase("3 messages selected", "3 件のメッセージを選択中", "메시지 3개 선택됨", "已選取 3 封郵件"), at: CGPoint(x: 24, y: 176),
            Style(size: 13, color: 0x6B6B73), in: canvas.whole)
        canvas.write(
            Phrase("Last checked a moment ago", "たった今確認しました", "방금 확인함", "剛剛才檢查過"), at: CGPoint(x: 1056, y: 176),
            Style(size: 13, color: 0x6B6B73, edge: .trailing), in: canvas.whole)
    }

    private static func lights(on canvas: SceneCanvas) {
        let colors: [UInt32] = [0xFF5F57, 0xFEBC2E, 0x28C840]
        for (index, color) in colors.enumerated() {
            canvas.fill(CGRect(x: 16 + CGFloat(index) * 20, y: 14, width: 12, height: 12), color, radius: 6)
        }
    }
}
