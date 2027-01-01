<div align="center">

<img src="assets/icon/icon-1024.png" width="128" alt="Screenshotアイコン">

# Screenshot

**Appleが作ったようなスクリーンショットを、存在を意識させないアプリで。**<br>
ネイティブ、オープンソース、待機時は16 MB。

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

[![リリース](https://img.shields.io/github/v/release/zoefix/screenshot?style=flat-square)](https://github.com/zoefix/screenshot/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/zoefix/screenshot/ci.yml?branch=main&style=flat-square&label=tests)](https://github.com/zoefix/screenshot/actions/workflows/ci.yml)
![macOS 26以降](https://img.shields.io/badge/macOS-26%2B-black?style=flat-square&logo=apple)
![Windows 10 22H2以降](https://img.shields.io/badge/Windows-10%2022H2%2B-black?style=flat-square)
[![ライセンス：MIT](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

<img src="docs/images/select.webp" width="900" alt="画面の一部を選択している様子：周囲は暗くなり、選択範囲の下にツールが浮かぶ">

</div>

## インストール

### Mac

**macOS 26以降**、AppleシリコンおよびIntel対応。ターミナルに貼り付けて実行します。

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh
```

このスクリプトはGitHubから最新リリースをダウンロードし、SHA-256、Appleの公証、開発者署名を検証したうえでアプリをインストールし、起動します。または[Screenshot-macOS.zip](https://github.com/zoefix/screenshot/releases/latest)をダウンロードして展開し、Screenshotを「アプリケーション」に移動してください。

<details>
<summary>アンインストール</summary>

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh -s -- --uninstall
```

`--purge`を付けると、設定とキャッシュも削除されます。
</details>

### Windows

**Windows 11、またはWindows 10 22H2。** インストーラをダウンロードして開きます。管理者権限は必要ありません。

- ほとんどのパソコン：[Screenshot-Windows-x64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-x64.exe)
- SnapdragonなどのARMプロセッサを搭載したパソコン：[Screenshot-Windows-arm64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-arm64.exe)

ブラウザとWindowsが警告を表示します。インストーラには、ほかの会社に費用を払って保証してもらうのではなく、私たち自身が署名しているためです。ファイルを残し、「詳細情報」、「実行」の順にクリックしてください。スマート アプリ コントロールが有効なパソコンでは開けません。

ショートカットは撮影が<kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>1</kbd>、画面収録が<kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>2</kbd>です。以下で紹介する機能は、ほぼすべてWindowsでも使えます。違いは次のとおりです。

- **翻訳にはモデルかエージェントが必要です**。Windowsには翻訳機能が内蔵されていないため、先に設定で選択してください。簡体字と繁体字の変換だけは設定なしで使えます。
- **「ショートカット」とコントロールセンターはmacOSだけの機能です**。ほかのプログラムからは、代わりにアプリの[URL](#どこからでも始められる)を使えます。
- **MOV、ProRes、透明なMP4はありません**。Windowsではこれらの形式を作れないためです。背景が透明な動画はWebPかAPNGで保存します。
- **Windows 11は実機で動作を確認しています**。Windows 10は仮想マシンでのみ確認しています。

## スクリーンショットを撮る

<kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>を押すと画面がフリーズし、開いているメニューや動画も止まります。ウインドウ、カード、ボタンをクリックすればそれだけを撮影でき、ドラッグすれば任意の範囲を選べます。<kbd>↩</kbd>でコピーされ、そのままペーストできます。

| キー | 選択中 | キー | 範囲を決めたあと |
| --- | --- | --- | --- |
| <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> | ひと回り大きい、または小さい要素 | <kbd>↩</kbd>または<kbd>C</kbd> | コピー |
| <kbd>T</kbd> | その場で翻訳 | <kbd>R</kbd> | 画面収録 |
| <kbd>O</kbd> | 画像ではなくテキストを取得 | <kbd>S</kbd> | 保存 |
| <kbd>C</kbd> | ポインタの下の色をコピー | <kbd>E</kbd> | エディタで開く |
| <kbd>M</kbd> | 端と端の距離を測る | <kbd>F</kbd> | スタイルを変更 |
| <kbd>↩</kbd> | 画面全体 | <kbd>⇧</kbd>を押しながらドラッグ | 別の範囲を追加 |
| ドラッグ中に<kbd>⇧</kbd>、<kbd>⌥</kbd>、<kbd>Space</kbd> | 正方形、中心から広げる、移動 | 矢印キー（<kbd>⇧</kbd>または<kbd>⌘</kbd>と併用） | 1ピクセル移動、10ピクセル移動、サイズ変更 |

<kbd>?</kbd>を押し続けるとすべてのキーが表示されます。撮影後、画面の隅にサムネイルが数秒間表示されます。どのアプリにも直接ドラッグでき、もう一度コピーしたり、注釈を付けたり、保存したりできます。

## そのまま書き込む

<img src="docs/images/annotate.webp" width="900" alt="選択範囲にそのまま描かれた矢印、蛍光ペン、枠線、番号、モザイク">

選択したその場で、別のウインドウを開かずに書き込めます。<kbd>1</kbd>から<kbd>0</kbd>でツールを切り替えられます：矢印、長方形、楕円、ペン、蛍光ペン、テキスト、番号、隠す、スポットライト、拡大鏡。

- **見せたくないものを隠す**。モザイク、ぼかし、単色の塗りつぶしが使えます。ワンクリックでメールアドレス、電話番号、カード番号、APIキーを見つけてまとめて隠せます。上に重ねるだけでなく、ピクセルそのものを置き換えます。
- **あとから直せる**。書き込んだ内容は画像とは別に保存されます。次の日に同じスクリーンショットを開き直して、矢印を動かしたり、切り取りや回転、反転をしたりできます。

## テキストを取り出す

<img src="docs/images/text.webp" width="760" alt="画面に固定した画像：テキストだけが明るく浮かび上がり、それ以外は暗くなる">

範囲を選ぶ前でも選んだあとでも、<kbd>O</kbd>を押せばその中のテキストがクリップボードにコピーされます。

- **画像の上でそのまま選択**。画面に固定した画像や履歴、エディタで<kbd>O</kbd>を押すと、テキストが浮かび上がります。ドラッグして一部を選んだり、単語をダブルクリックしたり、<kbd>⌘</kbd><kbd>C</kbd>でコピーしたり、Webページと同じ感覚で使えます。
- **整った形で届く**。段落からはレイアウト上の改行が除かれ、コードはインデントを保ち、表はスプレッドシートにそのまま表としてペーストできます。QRコードやバーコードも一緒に読み取ります。
- **どんな画像からでも**。クリップボードの画像にも対応します。Finderでは画像を右クリックし、「サービス」→「画像からテキストをコピー」を選ぶだけです。

処理はすべてMacの中で完結し、終われば終了する小さなプログラムが担います。

## 自分の言語で読む

<img src="docs/images/translate.webp" width="900" alt="原文と訳文を並べたページ：訳文は原文とまったく同じ位置に、同じ大きさと色で入る">

範囲を選ぶ前でも選んだあとでも、<kbd>T</kbd>を押せば、テキストがその場で自分の言語に置き換わります。位置も大きさも色もそのまま。最初から自分の言語で作られたページのようです。

- **無料、オフライン、プライベート**。Macだけで20言語を翻訳でき、たいてい1秒もかかりません。外には何も出ません。Windowsにはこの機能がないため、次の2つのどちらかを選びます。
- **モデルでもっと正確に**。OpenAI、Anthropic、Google、DeepSeek、Kimi、Qwen、GLM、MiniMax、Grok、Mistral、OpenRouter、または互換サービスのキーを追加できます。まずMacの訳文がすぐに表示され、画面全体を見られるモデルが続けて一文ずつ精度を高めます。使うモデル、どれだけ考えさせるか、何を見せるかは自分で決められます。
- **すでにあるものでも**。Codex、Antigravity、DeepSeek Harness、Qwen Codeは、今のプランのままキーなしで翻訳できます。OllamaやLM Studioのモデルを使えば、コンピューターの外には一切出ません。
- **残すべきものはそのまま**。コード、URL、数字、ショートカット、アイコン、用語集に入れた名前は変えずに保ちます。
- **いつでも原文を確認**。<kbd>⌥</kbd>を押している間は原文を表示でき、並べて対訳表示にもできます。文をクリックすると、コピーしたり修正したりできます。
- **機密情報には慎重に**。カード番号やキーは、許可した場合にのみモデルへ送られ、その際もあらかじめ隠されます。ネットバンキングなどのアプリは、対象から完全に除外できます。

## いつでも手元に

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/history-dark.webp">
  <img src="docs/images/history.webp" width="760" alt="履歴：日付ごとに並んだスクリーンショットと検索欄">
</picture>

- **スクロールキャプチャ**。<kbd>L</kbd>を押してスクロールすると、Webページやチャット、表が1枚の長い画像になります。ヘッダとフッタは一度だけ入ります。許可すれば、再生ボタンを押すだけでページが自動でスクロールします。
- **画面に固定**。<kbd>P</kbd>を押すと、画像がほかのウインドウより手前に留まります。スクロールでサイズ変更、<kbd>⌥</kbd>を押しながらスクロールすれば透明度を調整でき、クリックを下に透過させることもできます。
- **履歴**。撮影したスクリーンショットは30日間、または設定した期間だけMacに残ります。アプリや日付で探せるほか、設定をオンにすれば画像内のテキストでも検索できます。

## 画面を収録する

<img src="docs/images/record.webp" width="900" alt="範囲を収録している様子：赤い四隅、円形のカメラウインドウ、押したキー、小さなコントロールバー">

<kbd>⇧</kbd><kbd>⌘</kbd><kbd>2</kbd>を押すか、範囲選択中に<kbd>R</kbd>を押します。範囲、ウインドウ、画面全体のいずれも収録でき、メニューバーに収録時間が表示されます。コントロールは動画に写り込みません。

- **説明に必要なものがすべて揃う**。Macの音声と自分の声を別々のトラックで収録できます。円形のカメラウインドウ、クリックごとの円、押したショートカットの表示に加え、話しながらペンで画面に書き込むこともできます。
- **直前の出来事も逃さない**。インスタントリプレイをオンにしておけば、直前の15秒、30秒、または60秒をいつでも保存できます。
- **その場で仕上げる**。トリミング、切り取り、速度や音量の調整、角丸と背景の追加までそのまま行えます。チャットに送れるよう10 MB以内に収めることもできます。
- **途中で失われない**。動画は1秒ごとにディスクへ書き込まれます。Macがクラッシュしても、次にアプリを開いたときに直前までの内容が復元され、保存されます。
- **MP4、MOV、GIF、WebP、APNG**に対応。H.264、HEVC、ProResを選べるほか、透明な背景にも対応します。音声だけをM4AやWAVで書き出すこともできます。

## そのまま送れる仕上がり

| 透明 | 背景付き |
| --- | --- |
| <img src="docs/images/output-transparent.webp" alt="透明な背景に角丸と柔らかな影"> | <img src="docs/images/output-backdrop.webp" alt="同じ画像をグラデーション背景に配置"> |

- **システムウインドウのような見た目**。角丸と影は実際のmacOSウインドウで実測しました。同じ連続曲線と、同じ形の影です。影は標準で半分の大きさなので、画像のまわりに余分な余白ができません。スライダ1つで、余白なしからシステムウインドウと同じ大きさまで変えられます。
- **背景付き**。画像をJPEGに変換して透明が失われるアプリ向けです。グラデーション、現在の壁紙、自分の画像、好きな色から選べます。スライド用の16:9など縦横比を指定したり、画像の下に名前を入れたりでき、スタイル一式をプリセットとして保存できます。
- **HDR**。HDR対応ディスプレイでは、HEICとJPEGのファイルに、ビデオや写真の白より明るい部分が残ります。それ以外の環境での見た目は変わりません。
- **PNG、JPEG、HEIC、AVIF、WebP、TIFF、PDF**に対応。画面と同じ解像度または標準解像度、sRGBまたはディスプレイの色域そのままのカラーで出力できます。
- **ファイル名とフォルダ**はテンプレートで決まります。必要ならアプリごとにフォルダを分けることもできます。

## どこからでも始められる

- **「ショートカット」、Spotlight、Siri**。スクリーンショット、テキストのコピー、翻訳、画面収録、直前の数秒の保存を、どのショートカットにもアクションとして組み込めます。
- **コントロールセンター**。スクリーンショット、画面収録、テキスト、翻訳のボタンを追加できます。メニューバーに直接置くこともできます。
- **スクリプトやほかのアプリ**。Macでは`open -g "screenshot://capture/area?delay=3"`、Windowsでは`start screenshot://capture/area?delay=3`のようにURLを開くだけです。

<details>
<summary>すべてのURL</summary>

| URL | 動作 |
| --- | --- |
| `screenshot://capture/area`、`…/window`、`…/screen`、`…/last` | ショートカットと同じようにスクリーンショットを撮る |
| `screenshot://capture/text`、`…/translation`、`…/recording` | テキスト取得、翻訳、収録の範囲を選ぶ |
| `screenshot://recording/stop`、`screenshot://replay/save` | 収録を終えて保存する、直前の数秒を保存する |
| `screenshot://clipboard/edit`、`…/pin`、`…/text`、`…/translation` | クリップボードの画像を使う |
| `screenshot://history`、`screenshot://settings` | それぞれのウインドウを開く |

収録以外は、1～60秒遅らせて撮影できます。収録は、専用のボタンを押すまで始まりません。
</details>

## 誰でも使える

- **マウスは不要**。範囲を描く、矢印を置く、テキストを取り出す、翻訳する、収録する。どの機能にもキーがあり、<kbd>?</kbd>ですべて確認できます。
- **VoiceOverとWindowsの「ナレーター」ですべてに届く**。ウインドウと範囲、一つひとつの注釈、訳文の各文、サムネール、固定した画像と、それぞれに対してできる操作がわかります。
- **システムの設定に従う**。コントラストを上げる、透明度を下げる、視差効果を減らす、カラー以外で区別、そしてWindowsのコントラスト テーマ。システムで一度設定すれば、ここでも有効です。

## あえて軽く

メニューバーで待機するアプリは、即座に動く必要がある処理だけを担います。設定、エンコード、アップデートはそれぞれ別の小さなプログラムとして動き、終われば終了します。そのため、使ったメモリは溜まらずmacOSに返されます。

| MacBook Pro（M5 Pro）での実測 | |
| --- | --- |
| 起動後のメモリ | 16 MB |
| 5K画面を200回撮影したあとのメモリ（最初の5回との比較） | 以前より増えない |
| ショートカットを押してから範囲を選べるまで（最大5Kの画面3台） | 59 ms |
| <kbd>↩</kbd>を押してからクリップボード・ファイル・サムネイルに反映されるまで（1960 × 1280ピクセル） | 35 ms |
| 5K画面上のすべての要素を検出 | 2.5 ms |
| 5K画面を毎秒60コマで収録中 | 85 MB、1コアの9% |

メモリチェックは自動テストに組み込まれています。アプリのメモリを増やす変更は取り込まれません。

## プライバシー

- **権限は1つだけ：画面収録とシステムオーディオ録音**。ショートカットを押したときにのみ使用されます。マイク、カメラ、キー表示のための「入力監視」は、収録でオンにしたときだけ許可を求めます。Macを制御する許可を求めるのは、スクロールキャプチャの自動スクロールをオンにしたときだけです。
- **何を残すかは自分で決められます**。履歴をオフにしたり、上限を設定したり、ネットバンキングなど残したくないアプリを除外したりできます。
- **指示しない限り、Macの外には何も出ません**。アカウントも、解析も、サーバーもありません。アプリはGitHubで新しいバージョンを確認しますが、オフにすることもできます。モデルと通信するのは、翻訳用のモデルを選んだときだけです。キーはキーチェーン（Windowsでは資格情報マネージャー）に保存され、それぞれ対応するサービス以外には送られません。
- **アップデートは検証されます**。ファイルを置き換える前に、リリースのサイズ、SHA-256、インストール済みアプリのApple開発者署名を照合します。Windowsでは、代わりに公開者だけが作れる署名を照合します。

## 設定

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.webp">
  <img src="docs/images/settings.webp" width="720" alt="ライブプレビュー付きの出力スタイル設定">
</picture>

システム標準のコントロールで構成され、English、繁體中文、简体中文、日本語に対応しています。

## 今後の予定

| | |
| --- | --- |
| **Mac版** | 範囲、ウインドウ、画面、要素、カラー取得、スタイル、フォーマット、サムネイル、注釈、マスキング、テキスト取得、翻訳、画像の固定、履歴、スクロールキャプチャ、画面収録、HDR、「ショートカット」、コントロールセンター |
| **Windows版** | 範囲、ウインドウ、画面、要素、カラー取得、スタイル、フォーマット、サムネイル、注釈、マスキング、テキスト取得、翻訳、画像の固定、履歴、スクロールキャプチャ、画面収録 |
| **将来** | Linux |

設計の全体像は[`spec/`](spec/DESIGN.md)（繁体字中国語）にあります。

## 自分でビルドする

Xcode 26以降とRustが必要です。

```sh
git clone https://github.com/zoefix/screenshot.git
cd screenshot
macos/scripts/build-app.sh --host-only
open dist/Screenshot.app
```

インターフェースはSwiftで書かれており、メニューバーアプリにAppKit、設定、履歴、エディタにSwiftUIを使っています。ピクセルを扱う処理はすべて[`core/`](core)のRustコアにまとめられ、macOS、Linux、Windowsでテストされています。`swift run --package-path macos ScreenshotProbe pictures <folder>`を実行すると、権限なしでアプリのすべての画面を描画できます。

Windows版は[`windows/`](windows)にあります。常駐するプログラムはRustで、設定・履歴・エディタはC#とWinUI 3で書かれています。ビルドの手順は[自動テスト](.github/workflows/windows.yml)にすべて含まれています。

## 制作

[zoefix](https://github.com/zoefix)と[Claude](https://claude.com)

## ライセンス

[MIT](LICENSE)
