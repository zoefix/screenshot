using Screenshot.Studio.Desktop;
using Screenshot.Studio.Editor;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio.Pictures;

/// <summary>Every state of the editor. Whatever is on the image was drawn the way people do it.</summary>
internal static class EditorShots
{
    public static IReadOnlyList<Shot> All { get; } =
    [
        Of("open", Coverage.Everything, _ => { }),
        // Where there is little room it lies over the image then, and otherwise it goes.
        Of("look", Coverage.Sizes, editor => editor.ToggleLook()),
        Of("backdrop", Coverage.Languages, editor => ModelOf(editor).Choose(OutputStyle.Backdrop)),
        Of("marks", Coverage.Colors, editor =>
        {
            var model = ModelOf(editor);
            Draw(model, "highlighter", (0.08, 0.246), (0.5, 0.246));
            Draw(model, "rectangle", (0.62, 0.145), (0.94, 0.585));
            Draw(model, "redaction", (0.08, 0.7), (0.36, 0.8));
            Draw(model, "counter", (0.055, 0.357));
            Go(model, (0.62, 0.145));
            Draw(model, "pen", (0.1, 0.63), (0.16, 0.6), (0.22, 0.63), (0.28, 0.6), (0.34, 0.63));
            Draw(model, "arrow", (0.46, 0.74), (0.6, 0.52));
        }),
        Of("text", Coverage.Colors, editor =>
        {
            var model = ModelOf(editor);
            Draw(model, "text", (0.44, 0.68));
            model.Type("Aurora");
            model.EndTyping();
            model.Ask(EditorRequest.Choose("background", "filled"));
        }),
        Of("typing", Coverage.Colors, editor =>
        {
            var model = ModelOf(editor);
            Draw(model, "text", (0.44, 0.66));
            model.Ask(EditorRequest.Choose("size", "28"));
            editor.Canvas.Write("Aurora\r1, 2, 3");
        }),
        Of("redaction", Coverage.Single, editor => Draw(ModelOf(editor), "redaction", (0.08, 0.7), (0.36, 0.8))),
        Of("stamp", Coverage.Colors, editor => Draw(ModelOf(editor), "stamp", (0.78, 0.72))),
        Of("lenses", Coverage.Colors, editor =>
        {
            var model = ModelOf(editor);
            Draw(model, "spotlight", (0.06, 0.15), (0.94, 0.6));
            Draw(model, "magnifier", (0.66, 0.5), (0.72, 0.56));
        }),
        Of("cropping", Coverage.Everything, editor =>
        {
            ModelOf(editor).Ask(EditorRequest.BeginCrop);
            ModelOf(editor).Ask(EditorRequest.Ratio("four-three"));
        }),
        Of("closer", Coverage.Colors, editor =>
        {
            var model = ModelOf(editor);
            model.Ask(EditorRequest.Rotate);
            Draw(model, "ellipse", (0.3, 0.2), (0.7, 0.5));
            model.ZoomTo(2.5);
        }),
        Of("lit", Coverage.Single, editor => editor.Light()),
        Of("half", Coverage.Single, editor =>
        {
            ModelOf(editor).Scale = 0.5;
            editor.Side!.ShowEnd();
        }),
        Of("saved", Coverage.Colors, editor => editor.Status.Tell(
            Texts.Of("editor.saved", "Screenshots"), "\uE73E", [@"C:\Users\you\Pictures\Screenshots\Screenshot.png"])),
        new("editor-unsaved", WindowKind.Editor, subject =>
        {
            // As long as somebody has this file, nobody else can write it.
            var file = Path.Combine(subject.Desk.About.History, SampleCaptures.Marked, "marks.json");
            subject.Obstacle = new FileStream(file, FileMode.Create, FileAccess.Write, FileShare.None);
            Draw(ModelOf(subject.Editor), "rectangle", (0.62, 0.145), (0.94, 0.585));
            Wait(ModelOf(subject.Editor));
        })
        {
            Coverage = Coverage.Languages,
        },
        Of("waiting", Coverage.Colors, editor => editor.ShowWaiting()) with { IsRestless = true },
        Of("failed", Coverage.Languages, editor => editor.ShowFailure()),
    ];

    private static Shot Of(string name, Coverage coverage, Action<EditorWindow> arrange) =>
        new($"editor-{name}", WindowKind.Editor, subject => arrange(subject.Editor)) { Coverage = coverage };

    private static EditorModel ModelOf(EditorWindow editor) =>
        editor.Model ?? throw new InvalidOperationException("the capture for the pictures does not open");

    /// <summary>Draws with a tool, from one place to the next. Places are shares of the image.</summary>
    private static void Draw(EditorModel model, string tool, params ReadOnlySpan<(double X, double Y)> way)
    {
        model.Ask(EditorRequest.Tool(tool));
        Go(model, way);
    }

    /// <summary>The same with the tool that is chosen already.</summary>
    private static void Go(EditorModel model, params ReadOnlySpan<(double X, double Y)> way)
    {
        var content = model.State.Content;
        List<(double X, double Y)> places = [];
        foreach (var (x, y) in way) places.Add((content.X + content.Width * x, content.Y + content.Height * y));
        model.Ask(EditorRequest.Press(places[0].X, places[0].Y, clicks: 1));
        if (places.Count > 1) model.Drag(places.Skip(1), keepsShape: false, isCentered: false);
        model.Ask(EditorRequest.Release);
    }

    private static async void Wait(EditorModel model)
    {
        using var busy = PictureLoader.Expect();
        await model.Keep();
    }
}
