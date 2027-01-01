using Screenshot.Studio.Preferences;

namespace Screenshot.Studio.History;

/// <summary>What a capture shows.</summary>
public enum CaptureKind
{
    Selection,
    Window,
    Display,

    /// <summary>One long image of something that scrolled.</summary>
    Long,

    /// <summary>An image from elsewhere, opened to draw on it.</summary>
    Imported,
}

public static class CaptureKinds
{
    /// <summary>The names that the history has on all platforms.</summary>
    public static Names<CaptureKind> Names { get; } = new(
        (CaptureKind.Selection, "selection"), (CaptureKind.Window, "window"), (CaptureKind.Display, "display"), (CaptureKind.Long, "long"),
        (CaptureKind.Imported, "imported"));

    /// <summary>The key of the text that names it.</summary>
    public static string Text(this CaptureKind kind) => $"history.kind.{Names.Of(kind)}";
}

/// <summary>A capture as the history describes it, without its pixels.</summary>
/// <param name="Width">In pixels, like the height.</param>
/// <param name="Scale">Pixels per point.</param>
public sealed record CaptureEntry(
    string Id, DateTimeOffset Date, CaptureKind Kind, int Width, int Height, double Scale, OutputStyle Style)
{
    /// <summary>The program that it shows. Nothing for images from elsewhere, and where nobody knows.</summary>
    public string? App { get; init; }

    /// <summary>The image has the transparent corners of its window already.</summary>
    public bool IsShaped { get; init; }

    /// <summary>Somebody has drawn on it, or has turned or cropped it.</summary>
    public bool HasMarks { get; init; }

    /// <summary>What is written in the image, if somebody has looked.</summary>
    public string? Text { get; init; }

    /// <summary>Only here while somebody works with it: the user does not want to keep it.</summary>
    public bool IsTemporary { get; init; }

    /// <summary>What it is called: the program that it shows, or how it was taken if there is none.</summary>
    /// <param name="text">The text for a key.</param>
    public string Name(Func<string, string> text) => string.IsNullOrWhiteSpace(App) ? text(Kind.Text()) : App;
}

/// <summary>Where the files of a capture are, and how large the picture is that somebody has made of it.</summary>
/// <param name="Image">The picture as it was captured.</param>
/// <param name="Preview">The finished image in small.</param>
/// <param name="Marks">What was drawn on it, which is not in the picture.</param>
/// <param name="Width">After turning and cropping, in pixels, like the height.</param>
public sealed record CaptureFiles(string Image, string? Preview, string? Marks, int Width, int Height);
