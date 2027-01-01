namespace Screenshot.Studio.Pictures;

/// <summary>Release notes with everything that can be in them, in all languages, as the real ones are.</summary>
internal static class SampleNotes
{
    public const string Text = """
        <!-- Nobody sees this. -->
        ## 繁體中文

        ### 新功能

        - **自己的背景**：把任何圖片拖進設定，就能放在截圖後面。
        - 浮水印會自動選擇白色或黑色，在每一種背景上都看得清楚。
          - 留白太小時，會提醒你調整。
        - 新的檔名格式：`{date} {time} {app}`

        ### 修正

        1. 兩個螢幕的縮放比例不同時，選取範圍不會再偏移。
        2. 更多說明請看[使用手冊](https://github.com/zoefix/screenshot)。

        ## 简体中文

        ### 新功能

        - **自己的背景**：把任意图片拖进设置，就能放在截图后面。
        - 水印会自动选择白色或黑色，在每一种背景上都清晰可见。
          - 留白太小时，会提醒你调整。
        - 新的文件名格式：`{date} {time} {app}`

        ### 修复

        1. 两个屏幕的缩放比例不同时，选取范围不会再偏移。
        2. 更多说明请看[使用手册](https://github.com/zoefix/screenshot)。

        ## English

        ### New

        - **Your own backdrop**: drag any picture into the settings to put it behind your screenshots.
        - The watermark turns white or black by itself, so it can be read on every backdrop.
          - It tells you when the padding leaves no room for it.
        - New parts for file names: `{date} {time} {app}`

        ### Fixed

        1. The selection stays where it belongs when two displays have different scales.
        2. There is more in the [manual](https://github.com/zoefix/screenshot).

        ## 日本語

        ### 新機能

        - **自分の背景**：好きな画像を設定にドラッグすると、スクリーンショットの背景になります。
        - 透かしは自動で白か黒になり、どの背景でも読みやすくなりました。
          - 余白が小さすぎるときはお知らせします。
        - 新しいファイル名の形式：`{date} {time} {app}`

        ### 修正

        1. 2台のディスプレイの倍率が違っても、選択範囲がずれなくなりました。
        2. 詳しくは[マニュアル](https://github.com/zoefix/screenshot)をご覧ください。
        """;
}
