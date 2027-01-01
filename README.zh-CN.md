<div align="center">

<img src="assets/icon/icon-1024.png" width="128" alt="Screenshot 图标">

# Screenshot

**像 Apple 自己做的截屏，出自一个平时几乎注意不到的 App。**<br>
原生、开源，待机时只有 16 MB。

[English](README.md) · [繁體中文](README.zh-TW.md) · [简体中文](README.zh-CN.md) · [日本語](README.ja.md)

[![发布版本](https://img.shields.io/github/v/release/zoefix/screenshot?style=flat-square)](https://github.com/zoefix/screenshot/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/zoefix/screenshot/ci.yml?branch=main&style=flat-square&label=tests)](https://github.com/zoefix/screenshot/actions/workflows/ci.yml)
![macOS 26 或更高版本](https://img.shields.io/badge/macOS-26%2B-black?style=flat-square&logo=apple)
![Windows 10 22H2 或更高版本](https://img.shields.io/badge/Windows-10%2022H2%2B-black?style=flat-square)
[![许可证：MIT](https://img.shields.io/badge/license-MIT-green?style=flat-square)](LICENSE)

<img src="docs/images/select.webp" width="900" alt="选取屏幕的一部分：周围变暗，工具浮在选区下方">

</div>

## 安装

### Mac

**macOS 26 或更高版本**，支持 Apple 芯片与 Intel。粘贴到终端运行：

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh
```

脚本会从 GitHub 下载最新版本，校验 SHA-256、Apple 公证和开发者签名，安装后打开 App。也可以下载 [Screenshot-macOS.zip](https://github.com/zoefix/screenshot/releases/latest)，解压后将 Screenshot 移到“应用程序”。

<details>
<summary>卸载</summary>

```sh
curl -fsSL https://raw.githubusercontent.com/zoefix/screenshot/main/install.sh | sh -s -- --uninstall
```

加上 `--purge` 会同时移除设置和缓存。
</details>

### Windows

**Windows 11，或 Windows 10 22H2。** 下载安装程序并打开，不需要管理员权限。

- 大多数电脑：[Screenshot-Windows-x64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-x64.exe)
- 使用 ARM 处理器的电脑，例如骁龙：[Screenshot-Windows-arm64.exe](https://github.com/zoefix/screenshot/releases/latest/download/Screenshot-Windows-arm64.exe)

浏览器和 Windows 都会警告你，因为安装程序由我们自己签名，没有付费请别的公司担保。请保留文件，再依次点击“更多信息”和“仍要运行”。开启了“智能应用控制”的电脑则无法安装。

截屏的快捷键是 <kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>1</kbd>，录屏是 <kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>2</kbd>。下面介绍的功能，几乎全部都能在 Windows 上用。不同的只有这些：

- **翻译需要模型或 Agent**，因为 Windows 没有内置的翻译。请先在设置里选一个。只有简体与繁体中文互换无需设置。
- **“快捷指令”与控制中心是 macOS 独有的**。其他程序可以改用 App 的[网址](#从哪里都能开始)。
- **没有 MOV、ProRes 和透明的 MP4**，因为 Windows 做不出这些格式。背景透明的视频请保存为 WebP 或 APNG。
- **Windows 11 在真机上测试过**，Windows 10 只在虚拟机上测试过。

## 截屏

按下 <kbd>⇧</kbd><kbd>⌘</kbd><kbd>1</kbd>，屏幕随即冻结，打开的菜单和视频也会定格。点按窗口、卡片或按钮即可单独截取，或拖动框选区域。按 <kbd>↩</kbd> 复制，可直接粘贴。

| 按键 | 选取时 | 按键 | 选好区域后 |
| --- | --- | --- | --- |
| <kbd>Tab</kbd> / <kbd>⇧</kbd><kbd>Tab</kbd> | 切换为更大或更小的元素 | <kbd>↩</kbd> 或 <kbd>C</kbd> | 复制 |
| <kbd>T</kbd> | 原地翻译 | <kbd>R</kbd> | 录屏 |
| <kbd>O</kbd> | 不要图片，只提取文字 | <kbd>S</kbd> | 保存 |
| <kbd>C</kbd> | 复制鼠标指针下的颜色 | <kbd>E</kbd> | 在编辑器中打开 |
| <kbd>M</kbd> | 测量边缘之间的距离 | <kbd>F</kbd> | 切换样式 |
| <kbd>↩</kbd> | 整个屏幕 | 按住 <kbd>⇧</kbd> 拖动 | 再加一个选区 |
| 拖动时按住 <kbd>⇧</kbd>、<kbd>⌥</kbd>、<kbd>Space</kbd> | 正方形、从中心展开、移动 | 方向键，搭配 <kbd>⇧</kbd> 或 <kbd>⌘</kbd> | 移动 1 像素、10 像素、调整大小 |

按住 <kbd>?</kbd> 可查看所有按键。随后，缩略图会在角落停留几秒，可直接拖入任意 App，也可以再次复制、标注或保存。

## 直接画在上面

<img src="docs/images/annotate.webp" width="900" alt="直接在选区里画上箭头、荧光笔、方框、编号与马赛克">

在选好的地方直接画，不用另开窗口。<kbd>1</kbd> 到 <kbd>0</kbd> 切换工具：箭头、矩形、椭圆、画笔、荧光笔、文本、编号、遮盖、聚光与放大镜。

- **遮住不该外泄的内容**。可用马赛克、模糊或纯色色块；点一下就能找出电子邮件、电话、卡号和密钥并全部遮盖。像素是真的被替换掉，不只是盖上一层。
- **之后还能反悔**。画上去的内容和图片分开保存。明天再打开同一张截屏，照样能移动箭头、裁剪、旋转或翻转。

## 把字取出来

<img src="docs/images/text.webp" width="760" alt="贴在屏幕上的图片，文字亮起，其余变暗">

框选之前或之后按 <kbd>O</kbd>，选区里的文字就进了剪贴板。

- **在图上直接选**。无论是贴在屏幕上的图片，还是历史记录和编辑器里，按 <kbd>O</kbd> 就能让文字亮起。拖动选一段、双击选一个词、按 <kbd>⌘</kbd><kbd>C</kbd> 复制，和在网页上一样。
- **拿到就能用**。段落不会夹杂排版造成的换行，代码保留缩进，表格粘贴进电子表格依然是表格。二维码和条形码也能一起读出来。
- **任何图片都行**。剪贴板中的图片可以，访达里的也可以：右键点按图片，选择“服务”→“复制图片中的文字”。

全程在你的 Mac 上完成，由一个做完即退出的小型程序负责。

## 用你的语言看

<img src="docs/images/translate.webp" width="900" alt="同一页面的原文与译文并排：译文就在原文的位置上，大小和颜色都一样">

框选之前或之后按 <kbd>T</kbd>，选区里的文字就在原地换成你的语言：同样的位置、大小和颜色，就像页面本来就是这样做的。

- **免费、离线、不外传**。你的 Mac 自己就能翻译 20 种语言，通常不到一秒，内容不会离开 Mac。Windows 没有这个能力，请从下面两种里选一种。
- **搭配模型更准**。填入 OpenAI、Anthropic、Google、DeepSeek、Kimi、Qwen、GLM、MiniMax、Grok、Mistral、OpenRouter 或其他兼容服务的密钥。Mac 的译文会立刻出现，能看到整个画面的模型接着逐句改得更好。用哪个模型、思考多久、能看到什么，都由你决定。
- **也能用你已有的**。Codex、Antigravity、DeepSeek Harness 与 Qwen Code 直接用你现有的套餐翻译，不需要密钥。使用 Ollama 与 LM Studio 里的模型，内容则完全不会离开你的电脑。
- **不该动的不会动**。代码、网址、数字、快捷键、图标，以及你词汇表里的名称都会保持原样。
- **随时看原文**。按住 <kbd>⌥</kbd> 可查看原文，或把两者并排对照。点按任意一句，就能复制或修改。
- **谨慎对待机密**。卡号与密钥只有经你同意才会发给模型，而且会先遮盖。网上银行这类 App 可以完全排除。

## 随时找得回来

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/history-dark.webp">
  <img src="docs/images/history.webp" width="760" alt="历史记录：按日期排列的截屏与搜索栏">
</picture>

- **长截图**。按 <kbd>L</kbd> 然后滚动，网页、对话或表格就能拼成一张长图，页眉和页脚只会出现一次。允许之后，页面还能自己滚动：按下播放，看着就好。
- **贴在屏幕上**。按 <kbd>P</kbd>，图片就会一直留在最上层。滚动可以缩放，同时按住 <kbd>⌥</kbd> 调整透明度，也可以让鼠标穿透到下方。
- **历史记录**。截屏会在你的 Mac 上保留 30 天，保留多久由你决定。可以按 App 或日期查找，开启选项后还能搜索图片中的文字。

## 录屏

<img src="docs/images/record.webp" width="900" alt="录制一块区域：红色四角、圆形摄像头小窗、按下的按键，以及一排小巧的控制按钮">

按下 <kbd>⇧</kbd><kbd>⌘</kbd><kbd>2</kbd>，或在选取区域时按 <kbd>R</kbd>。一块区域、一个窗口或整个屏幕都能录，菜单栏会显示时长，控制栏不会被录进去。

- **讲解需要的都有**。电脑的声音和你的声音各自一轨；摄像头放在圆形小窗里，每次点按都有圆圈，按下的快捷键会显示出来，还能边讲边用画笔在屏幕上画。
- **刚才发生的事也留得住**。开启即时回放，最近 15、30 或 60 秒随时可以保存下来。
- **当场就能剪好**。修剪、裁剪、调整速度和音量、加上圆角与背景，或压缩到 10 MB 以内发到聊天窗口。
- **不怕中断**。视频每秒都会写入磁盘。就算 Mac 死机，下次打开 App 时，死机前的内容都会恢复并保存。
- **MP4、MOV、GIF、WebP 与 APNG**，编码可选 H.264、HEVC 或 ProRes，也支持透明背景；只要声音的话，还有 M4A 与 WAV。

## 截好就能发

| 透明 | 带背景 |
| --- | --- |
| <img src="docs/images/output-transparent.webp" alt="透明背景上的圆角与柔和阴影"> | <img src="docs/images/output-backdrop.webp" alt="同一张图放在渐变背景上"> |

- **像系统窗口一样的外观**。圆角与阴影均基于真实 macOS 窗口实测：相同的连续曲线，相同形状的阴影。阴影默认缩小一半，四周不会留下太多空白；用一个滑块就能从没有留白调到和系统窗口一样大。
- **带背景**，适合会把图片转成 JPEG 而丢失透明效果的 App：渐变、你的墙纸、自己的图片，或任意颜色。可以指定比例，例如幻灯片用的 16:9；在图片下方放上你的名字；再把整套样式存为预设。
- **HDR**。在能显示 HDR 的屏幕上，HEIC 与 JPEG 文件会保留视频和照片中比白色更亮的部分。在其他地方看起来与平常一样。
- **PNG、JPEG、HEIC、AVIF、WebP、TIFF 与 PDF**，可选与屏幕相同或标准分辨率，支持 sRGB 或保留屏幕完整色彩。
- **文件名与文件夹**按模板生成，需要时也可以按 App 分文件夹。

## 从哪里都能开始

- **“快捷指令”、聚焦与 Siri**。截屏、提取文字、翻译、录屏、保存刚才的画面，都能成为任何快捷指令的一个步骤。
- **控制中心**。把截屏、录屏、提取文字与翻译的按钮加进去，或直接放在菜单栏上。
- **脚本和其他 App**。打开网址即可，例如在 Mac 上用 `open -g "screenshot://capture/area?delay=3"`，在 Windows 上用 `start screenshot://capture/area?delay=3`。

<details>
<summary>所有网址</summary>

| 网址 | 作用 |
| --- | --- |
| `screenshot://capture/area`、`…/window`、`…/screen`、`…/last` | 截屏，与快捷键相同 |
| `screenshot://capture/text`、`…/translation`、`…/recording` | 选取要提取文字、翻译或录屏的区域 |
| `screenshot://recording/stop`、`screenshot://replay/save` | 停止并保留录屏、保存最后几秒 |
| `screenshot://clipboard/edit`、`…/pin`、`…/text`、`…/translation` | 使用剪贴板中的图片 |
| `screenshot://history`、`screenshot://settings` | 打开这些窗口 |

除了录屏，截取都可以延迟 1 到 60 秒。录屏仍然要按下它自己的按钮才会开始。
</details>

## 每个人都能用

- **不需要鼠标**。框出区域、放上箭头、提取文字、翻译、录屏，每项功能都有按键，按 <kbd>?</kbd> 就能看到全部。
- **“旁白”与 Windows 的“讲述人”找得到一切**：窗口与区域、每个标注、每句译文、缩略图与贴在屏幕上的图片，以及能对它们做的所有事。
- **跟随你的电脑**。增强对比度、降低透明度、减弱动态效果、不以颜色区分，以及 Windows 的对比度主题，在系统里设置过一次，这里就同样有效。

## 刻意保持轻量

留在菜单栏待机的 App 只做必须即时响应的事。设置、编码和更新分别运行在各自独立的小型程序里，做完即退出，占用的内存直接归还给 macOS，不会越积越多。

| MacBook Pro（M5 Pro）实测 | |
| --- | --- |
| 启动后的内存 | 16 MB |
| 连续截取 200 次 5K 屏幕后的内存（与前五次相比） | 没有比之前多 |
| 从按下快捷键到可以选取区域（三个屏幕，最高 5K） | 59 ms |
| 从按下 <kbd>↩</kbd> 到写入剪贴板、保存文件与显示缩略图（1960 × 1280 像素） | 35 ms |
| 识别 5K 屏幕上的所有元素 | 2.5 ms |
| 以每秒 60 帧录制 5K 屏幕 | 85 MB，单个核心的 9% |

内存检查已纳入自动测试：会让内存增长的改动无法合并。

## 隐私

- **只需一个权限：录屏与系统录音**。仅在你按下快捷键时使用。麦克风、摄像头，以及用于显示按键的“输入监控”，只有你在录屏时开启才会询问。控制 Mac 的权限，只有在你开启长截图自动滚动时才会询问。
- **保留什么由你决定**。可以关闭历史记录、设置上限，或排除网上银行这类不想留下记录的 App。
- **除非你要求，否则什么都不会离开你的 Mac**。没有账号，没有统计分析，没有服务器。App 会向 GitHub 检查是否有新版本，且可以关闭；只有在你选择了翻译用的模型时，才会连接该模型。你的密钥保存在钥匙串里（Windows 是凭据管理器），每一把只会发给对应的服务，不会发往别处。
- **更新会先经过验证**，在替换任何文件之前，都会核对该版本的文件大小、SHA-256，以及已安装 App 的 Apple 开发者签名。在 Windows 上，则改为核对只有发布者才能生成的签名。

## 设置

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/settings-dark.webp">
  <img src="docs/images/settings.webp" width="720" alt="带实时预览的输出样式设置">
</picture>

采用系统原生控件构建，支持 English、繁體中文、简体中文与日本語。

## 接下来

| | |
| --- | --- |
| **Mac 版** | 区域、窗口、屏幕、元素、取色、样式、格式、缩略图、标注、遮盖、提取文字、翻译、贴在屏幕上的图片、历史记录、长截图、录屏、HDR、“快捷指令”、控制中心 |
| **Windows 版** | 区域、窗口、屏幕、元素、取色、样式、格式、缩略图、标注、遮盖、提取文字、翻译、贴在屏幕上的图片、历史记录、长截图、录屏 |
| **未来** | Linux |

完整的设计文档见 [`spec/`](spec/DESIGN.md)（繁体中文）。

## 自行构建

需要 Xcode 26 或更高版本和 Rust。

```sh
git clone https://github.com/zoefix/screenshot.git
cd screenshot
macos/scripts/build-app.sh --host-only
open dist/Screenshot.app
```

界面使用 Swift 编写：菜单栏 App 采用 AppKit，设置、历史记录与编辑器采用 SwiftUI。所有涉及像素的处理都在 [`core/`](core) 的 Rust 核心中，并在 macOS、Linux 与 Windows 上测试。运行 `swift run --package-path macos ScreenshotProbe pictures <folder>` 无需任何权限即可绘制 App 的每个界面。

Windows 版在 [`windows/`](windows)：常驻程序使用 Rust，设置、历史记录与编辑器使用 C# 与 WinUI 3。构建的每个步骤见[它的自动测试](.github/workflows/windows.yml)。

## 制作

[zoefix](https://github.com/zoefix) 与 [Claude](https://claude.com)

## 许可证

[MIT](LICENSE)
