namespace Screenshot.Studio.Preferences;

public enum Language
{
    System,
    TraditionalChinese,
    SimplifiedChinese,
    English,
    Japanese,
}

public enum OutputStyle
{
    /// <summary>Rounded corners and a shadow on real transparency.</summary>
    Transparent,

    /// <summary>The same on a backdrop, for apps that turn images into JPEG.</summary>
    Backdrop,

    /// <summary>The pixels as they were on the screen.</summary>
    Plain,
}

public enum ShadowChoice
{
    System,
    Soft,
    None,
}

public enum BackdropChoice
{
    Dawn,
    Dusk,
    Mist,
    Graphite,
    Paper,
    Wallpaper,

    /// <summary>One of the user's own.</summary>
    Picture,

    /// <summary>A single color.</summary>
    Solid,
}

/// <summary>The shape of a finished image on a backdrop, width to height.</summary>
public enum OutputRatio
{
    Free,
    Square,
    FourThree,
    ThreeTwo,
    Wide,
    Portrait,
    Tall,
}

public enum ImageFormat
{
    Png,
    Jpeg,
    Heic,
    Avif,
    Webp,
    Tiff,
    Pdf,
}

public enum ImageScale
{
    /// <summary>As many pixels as the screen has.</summary>
    Native,

    /// <summary>One pixel for each point.</summary>
    Single,
}

public enum ColorFormat
{
    Hex,
    Rgb,
    Oklch,
}

/// <summary>Who translates what is on a picture.</summary>
public enum TranslationEngine
{
    /// <summary>Nobody is asked. Only one way of writing Chinese is turned into the other.</summary>
    System,

    /// <summary>A model in the cloud, with a key of the user.</summary>
    Cloud,

    /// <summary>A model on this computer.</summary>
    Local,

    /// <summary>A program on this computer that the user is signed in to, such as Codex.</summary>
    Assistant,
}

/// <summary>How a translation begins to be shown.</summary>
public enum TranslationView
{
    /// <summary>In place of the original.</summary>
    Translation,

    /// <summary>Next to it.</summary>
    Both,
}

public enum ThumbnailSide
{
    Right,
    Left,
}

/// <summary>What a recording becomes.</summary>
public enum RecordFormat
{
    /// <summary>With H.264.</summary>
    Mp4,
    Hevc,
    Gif,
    Webp,
    Apng,
}

public enum CameraShape
{
    Circle,
    Square,
}

/// <summary>Where the picture of the camera rests in the recorded area.</summary>
public enum CameraCorner
{
    BottomRight,
    BottomLeft,
    TopLeft,
    TopRight,
}

/// <summary>Which of the keys that are pressed a recording shows.</summary>
public enum ShownKeys
{
    Off,

    /// <summary>Those with Ctrl, Alt or the Windows key, but nothing that is typed.</summary>
    Shortcuts,
    All,
}

/// <summary>What can be chosen, with the names in the file, which are the same on all systems. The app comes with the first one.</summary>
public sealed class Names<T>
    where T : struct, Enum
{
    private readonly (T Choice, string Name)[] _all;

    internal Names(params (T Choice, string Name)[] all)
    {
        _all = all;
        All = Array.ConvertAll(all, one => one.Choice);
    }

    public IReadOnlyList<T> All { get; }

    public string Of(T choice) => Array.Find(_all, one => EqualityComparer<T>.Default.Equals(one.Choice, choice)).Name;

    public T? Find(string? name)
    {
        foreach (var one in _all)
        {
            if (one.Name == name) return one.Choice;
        }
        return null;
    }
}

/// <summary>The same as in windows/settings/src/choices.rs.</summary>
public static class Choices
{
    public static Names<Language> Languages { get; } = new(
        (Language.System, "system"), (Language.TraditionalChinese, "zh-Hant"), (Language.SimplifiedChinese, "zh-Hans"),
        (Language.English, "en"), (Language.Japanese, "ja"));

    public static Names<OutputStyle> Styles { get; } = new(
        (OutputStyle.Transparent, "transparent"), (OutputStyle.Backdrop, "backdrop"), (OutputStyle.Plain, "plain"));

    public static Names<ShadowChoice> Shadows { get; } = new(
        (ShadowChoice.System, "system"), (ShadowChoice.Soft, "soft"), (ShadowChoice.None, "none"));

    public static Names<BackdropChoice> Backdrops { get; } = new(
        (BackdropChoice.Dawn, "dawn"), (BackdropChoice.Dusk, "dusk"), (BackdropChoice.Mist, "mist"),
        (BackdropChoice.Graphite, "graphite"), (BackdropChoice.Paper, "paper"), (BackdropChoice.Wallpaper, "wallpaper"),
        (BackdropChoice.Picture, "picture"), (BackdropChoice.Solid, "solid"));

    public static Names<OutputRatio> Ratios { get; } = new(
        (OutputRatio.Free, "free"), (OutputRatio.Square, "1:1"), (OutputRatio.FourThree, "4:3"), (OutputRatio.ThreeTwo, "3:2"),
        (OutputRatio.Wide, "16:9"), (OutputRatio.Portrait, "4:5"), (OutputRatio.Tall, "9:16"));

    public static Names<ImageFormat> Formats { get; } = new(
        (ImageFormat.Png, "png"), (ImageFormat.Jpeg, "jpeg"), (ImageFormat.Heic, "heic"), (ImageFormat.Avif, "avif"),
        (ImageFormat.Webp, "webp"), (ImageFormat.Tiff, "tiff"), (ImageFormat.Pdf, "pdf"));

    public static Names<ImageScale> Scales { get; } = new((ImageScale.Native, "native"), (ImageScale.Single, "single"));

    public static Names<ColorFormat> Colors { get; } = new(
        (ColorFormat.Hex, "hex"), (ColorFormat.Rgb, "rgb"), (ColorFormat.Oklch, "oklch"));

    public static Names<TranslationEngine> Engines { get; } = new(
        (TranslationEngine.System, "system"), (TranslationEngine.Cloud, "cloud"), (TranslationEngine.Local, "local"),
        (TranslationEngine.Assistant, "assistant"));

    public static Names<TranslationView> TranslationViews { get; } = new(
        (TranslationView.Translation, "translation"), (TranslationView.Both, "both"));

    public static Names<ThumbnailSide> Sides { get; } = new((ThumbnailSide.Right, "right"), (ThumbnailSide.Left, "left"));

    public static Names<RecordFormat> RecordFormats { get; } = new(
        (RecordFormat.Mp4, "mp4"), (RecordFormat.Hevc, "hevc"), (RecordFormat.Gif, "gif"), (RecordFormat.Webp, "webp"),
        (RecordFormat.Apng, "apng"));

    public static Names<CameraShape> CameraShapes { get; } = new((CameraShape.Circle, "circle"), (CameraShape.Square, "square"));

    public static Names<CameraCorner> CameraCorners { get; } = new(
        (CameraCorner.BottomRight, "bottomRight"), (CameraCorner.BottomLeft, "bottomLeft"), (CameraCorner.TopLeft, "topLeft"),
        (CameraCorner.TopRight, "topRight"));

    public static Names<ShownKeys> ShownKeys { get; } = new(
        (Preferences.ShownKeys.Off, "off"), (Preferences.ShownKeys.Shortcuts, "shortcuts"), (Preferences.ShownKeys.All, "all"));

    /// <summary>Width divided by height, or nothing for whatever comes of it.</summary>
    public static double? Value(this OutputRatio ratio) => ratio switch
    {
        OutputRatio.Square => 1,
        OutputRatio.FourThree => 4.0 / 3,
        OutputRatio.ThreeTwo => 3.0 / 2,
        OutputRatio.Wide => 16.0 / 9,
        OutputRatio.Portrait => 4.0 / 5,
        OutputRatio.Tall => 9.0 / 16,
        _ => null,
    };

    /// <summary>Hardly any program plays one of them as a movie, and none of them has a sound.</summary>
    public static bool IsAnimation(this RecordFormat format) => format is RecordFormat.Gif or RecordFormat.Webp or RecordFormat.Apng;

    public static bool HasQuality(this ImageFormat format) =>
        format is ImageFormat.Jpeg or ImageFormat.Heic or ImageFormat.Avif or ImageFormat.Webp;

    public static bool HasTransparency(this ImageFormat format) => format != ImageFormat.Jpeg;

    public static string Extension(this ImageFormat format) => format == ImageFormat.Jpeg ? "jpg" : Formats.Of(format);

    /// <summary>Not every Windows can write all of them.</summary>
    /// <param name="writable">Null or empty as long as nobody knows.</param>
    public static bool IsWritable(this ImageFormat format, IReadOnlyList<ImageFormat>? writable) =>
        writable is null or { Count: 0 } || writable.Contains(format);

    /// <summary>The formats to choose from. The one that is chosen stays, or nobody would see what the matter is.</summary>
    public static IReadOnlyList<ImageFormat> Offered(IReadOnlyList<ImageFormat>? writable, ImageFormat chosen) =>
        [.. Formats.All.Where(format => format == chosen || format.IsWritable(writable))];

    /// <summary>As people write it.</summary>
    public static string DisplayName(this ImageFormat format) =>
        format == ImageFormat.Webp ? "WebP" : Formats.Of(format).ToUpperInvariant();
}
