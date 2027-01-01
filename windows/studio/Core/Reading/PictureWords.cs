using System.Text.Json;
using Screenshot.Studio.Bridging;
using Screenshot.Studio.History;

namespace Screenshot.Studio.Reading;

/// <summary>A part of a picture with round corners, which stays bright when everything else gets dark.</summary>
public readonly record struct Light(Box Area, double Radius);

/// <summary>What is under the pointer.</summary>
public enum Pointed
{
    /// <summary>Nothing that belongs to the text, so it is about the picture.</summary>
    Nothing,
    Text,

    /// <summary>An address or a code.</summary>
    Target,
}

/// <summary>An address or a code in a picture.</summary>
/// <param name="Title">The same for a place with little room.</param>
/// <param name="Page">The web page that it leads to, if it does.</param>
public sealed record Offer(string Text, string Title, string? Page);

/// <summary>What counts as a double click, as the user has set it up.</summary>
/// <param name="Milliseconds">The most between two of them.</param>
/// <param name="Reach">How far apart they can be, in pixels of the picture.</param>
public readonly record struct Pace(uint Milliseconds, double Reach);

/// <summary>
/// The text in a picture, and what somebody has selected of it. What the pointer and the keys do with it is decided in windows/reading, for
/// all windows of the app. All places are pixels of the picture. Belongs to a single thread.
/// </summary>
public sealed class PictureWords : IDisposable
{
    private readonly Bridge.TextHandle _text;

    private PictureWords(Bridge.TextHandle text, JsonElement found)
    {
        _text = text;
        (Width, Height) = (found.GetProperty("width").GetInt32(), found.GetProperty("height").GetInt32());
        Lights = [.. found.GetProperty("lights").EnumerateArray().Select(light =>
            new Light(BoxOf(light.GetProperty("area")), light.GetProperty("radius").GetDouble()))];
        Reach = Boxes(found.GetProperty("reach"));
        HasText = found.GetProperty("hasText").GetBoolean();
        Everything = found.GetProperty("everything").GetString() ?? "";
    }

    /// <summary>Of the picture.</summary>
    public int Width { get; }

    public int Height { get; }

    /// <summary>One for each line and each code. No two of them have anything in common.</summary>
    public IReadOnlyList<Light> Lights { get; }

    /// <summary>Where the pointer is about the text or a code.</summary>
    public IReadOnlyList<Box> Reach { get; }

    /// <summary>Something can be selected. There may be codes without any text.</summary>
    public bool HasText { get; }

    /// <summary>What to copy when somebody wants all of it: the text, or what the codes say. Empty when there is nothing.</summary>
    public string Everything { get; }

    /// <summary>Where the selected text is, or the chosen code.</summary>
    public IReadOnlyList<Box> Selected { get; private set; } = [];

    /// <summary>The address or the code that somebody has chosen last, as long as nothing else is selected.</summary>
    public Offer? Offer { get; private set; }

    /// <summary>The selected text, or what the chosen code says. Null when there is neither.</summary>
    public string? Chosen => Selected.Count > 0 ? Bridge.AskText(_text, "text").GetString() : null;

    /// <summary>
    /// Where something is that should not leave the computer by accident, one place for each line of it. It rather finds too much than too
    /// little, and still it may miss something.
    /// </summary>
    public IReadOnlyList<Box> Secrets() => Boxes(Bridge.AskText(_text, "secrets"));

    /// <summary>A capture as somebody has left it: what is covered or cropped away has no text. Takes a while.</summary>
    /// <param name="root">The folder of the history.</param>
    /// <param name="program">The one that reads pictures.</param>
    /// <exception cref="BridgeException">There is no such capture, or nobody could read it.</exception>
    internal static PictureWords Read(string root, string id, string program, CancellationToken token) => Open(writer =>
    {
        writer.WriteStartObject("capture");
        writer.WriteString("root", root);
        writer.WriteString("id", id);
        writer.WriteString("program", program);
        writer.WriteEndObject();
    }, token);

    /// <summary>
    /// What somebody has read already, as the program that reads pictures says it. For tests, and for pictures of the windows.
    /// </summary>
    /// <param name="reading">Writes the object.</param>
    public static PictureWords Of(Action<Utf8JsonWriter> reading) => Open(writer =>
    {
        writer.WritePropertyName("reading");
        reading(writer);
    }, CancellationToken.None);

    public Pointed At(double x, double y) => Bridge.AskText(_text, "point", Place(x, y)).GetString() switch
    {
        "text" => Pointed.Text,
        "target" => Pointed.Target,
        _ => Pointed.Nothing,
    };

    /// <summary>The button goes down, which takes a letter, and after that a word and a paragraph.</summary>
    /// <param name="time">In milliseconds since any moment.</param>
    /// <param name="extends">The selection goes on from where it is.</param>
    public void Press(double x, double y, uint time, Pace pace, bool extends) => Change("press", writer =>
    {
        Place(x, y)(writer);
        writer.WriteNumber("time", time);
        writer.WriteNumber("patience", pace.Milliseconds);
        writer.WriteNumber("reach", pace.Reach);
        writer.WriteBoolean("isExtending", extends);
    });

    /// <summary>The pointer moves with the button down.</summary>
    public void Drag(double x, double y) => Change("drag", Place(x, y));

    /// <summary>The button goes up.</summary>
    /// <returns>The address or the code that somebody has clicked on.</returns>
    public Offer? Release(double x, double y)
    {
        Change("release", Place(x, y));
        return Offer;
    }

    /// <summary>The other button: about an address or a code, or else about what is selected, or about the word at that place.</summary>
    /// <returns>Null when it is about the text.</returns>
    public Offer? Choose(double x, double y)
    {
        Change("choose", Place(x, y));
        return Offer;
    }

    /// <summary>To the next paragraph, address or code, or to the one before.</summary>
    /// <returns>False when there is none.</returns>
    public bool Walk(bool isForward) =>
        Change("walk", writer => writer.WriteBoolean("isForward", isForward)).GetProperty("hasMoved").GetBoolean();

    /// <summary>Takes in a letter more or less, or a word.</summary>
    public void Extend(bool isForward, bool byWord) => Change("extend", writer =>
    {
        writer.WriteBoolean("isForward", isForward);
        writer.WriteBoolean("byWord", byWord);
    });

    public void SelectAll() => Change("select-all");

    public void Clear() => Change("clear");

    public void Dispose() => _text.Dispose();

    private static PictureWords Open(Action<Utf8JsonWriter> write, CancellationToken token)
    {
        var text = Bridge.OpenText(writer =>
        {
            writer.WriteStartObject();
            write(writer);
            writer.WriteEndObject();
        });
        try
        {
            using var stop = token.Register(() => Bridge.StopText(text));
            return new PictureWords(text, Bridge.AskText(text, "wait"));
        }
        catch (BridgeException) when (token.IsCancellationRequested)
        {
            text.Dispose();
            throw new OperationCanceledException(token);
        }
        catch
        {
            text.Dispose();
            throw;
        }
    }

    private JsonElement Change(string call, Action<Utf8JsonWriter>? write = null)
    {
        var shown = Bridge.AskText(_text, call, write);
        Selected = Boxes(shown.GetProperty("areas"));
        var offer = shown.GetProperty("offer");
        Offer = offer.ValueKind == JsonValueKind.Object ? new Offer(Text("text")!, Text("title")!, Text("page")) : null;
        return shown;

        string? Text(string name) => offer.GetProperty(name).GetString();
    }

    private static Action<Utf8JsonWriter> Place(double x, double y) => writer =>
    {
        writer.WriteNumber("x", x);
        writer.WriteNumber("y", y);
    };

    private static Box[] Boxes(JsonElement areas) => [.. areas.EnumerateArray().Select(BoxOf)];

    private static Box BoxOf(JsonElement area) => new(
        area.GetProperty("x").GetDouble(), area.GetProperty("y").GetDouble(), area.GetProperty("width").GetDouble(),
        area.GetProperty("height").GetDouble());
}
