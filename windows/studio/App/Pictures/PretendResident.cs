using Microsoft.UI.Dispatching;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Painting;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Resident;

namespace Screenshot.Studio.Pictures;

/// <summary>Behaves like the program that stays open, with settings that somebody could have, and keeps nothing.</summary>
internal sealed class PretendResident : ILink
{
    private const string OwnPicture = "3F2504E0-4F89-41D3-9A0C-0305E82C3301";

    private readonly DispatcherQueue _queue = DispatcherQueue.GetForCurrentThread();
    private readonly Dictionary<string, object?> _values = [];
    private readonly string _folder;

    /// <param name="folder">Where the user's own backdrops would be.</param>
    public PretendResident(string folder)
    {
        _folder = folder;
        Directory.CreateDirectory(folder);
        File.WriteAllBytes(Path.Combine(folder, $"{OwnPicture}.jpg"), Sea());
        SampleCaptures.Write(Path.Combine(folder, "history"));
        SampleMovie.Settle(Path.Combine(folder, "Videos"));
        Reset();
    }

    /// <summary>What this one says comes some time later, as from another program.</summary>
    public event Action<ToStudio>? Said;

    /// <summary>Whether somebody has captured anything yet.</summary>
    public bool HasCaptures { get; set; } = true;

    public ToStudio.About About => new(
        "1.1.0", @"C:\Users\you\Pictures\Screenshots", _folder, Path.Combine(_folder, $"{OwnPicture}.jpg"),
        Path.Combine(_folder, HasCaptures ? "history" : "nothing"));

    /// <summary>All but AVIF, as on most computers.</summary>
    public static ToStudio.Formats Formats { get; } = new([.. Choices.Formats.All.Where(format => format != ImageFormat.Avif)]);

    public ToStudio.Settings Settings => new(new Dictionary<string, object?>(_values));

    public void Send(FromStudio message)
    {
        switch (message)
        {
            case FromStudio.Change change:
                _values[change.Name] = change.Value ?? Key.All.First(setting => setting.Name == change.Name).RawStandard;
                var settings = Settings;
                _queue.TryEnqueue(() => Said?.Invoke(settings));
                break;
            case FromStudio.Use use:
                Use(use);
                break;
            case FromStudio.ModelKey order when SampleModels.Answer(order) is { } answer:
                Say(answer);
                break;
            case FromStudio.LookAtAssistants:
                Say(new ToStudio.Assistants(SampleModels.Assistants));
                break;
        }
    }

    /// <summary>Somebody is waiting for this, so there is no picture before it is there.</summary>
    private void Say(ToStudio answer)
    {
        var busy = PictureLoader.Expect();
        _queue.TryEnqueue(() =>
        {
            Said?.Invoke(answer);
            busy.Dispose();
        });
    }

    /// <summary>Back to what the app came with, apart from what makes a picture more telling.</summary>
    public void Reset(params ReadOnlySpan<(Setting Setting, object? Value)> changes)
    {
        foreach (var setting in Key.All) _values[setting.Name] = setting.RawStandard;
        _values[Key.WindowKey.Name] = "ctrl+shift+51";
        _values[Key.BackdropPicture.Name] = OwnPicture;
        _values[Key.LastUpdateCheck.Name] = 1_798_700_000.0;
        foreach (var (setting, value) in changes) _values[setting.Name] = value;
    }

    /// <summary>Makes finished images where files are wanted, and says about everything else that it is done.</summary>
    private async void Use(FromStudio.Use use)
    {
        var folder = Path.Combine(_folder, "finished");
        string[] files = use.Action is CaptureAction.Export or CaptureAction.Save
            ? await Task.Run(() => use.Captures.Select(id => SampleCaptures.Export(id, folder)).ToArray())
            : [];
        _queue.TryEnqueue(() => Said?.Invoke(new ToStudio.Used(use.Captures, use.Action, files)));
    }

    /// <summary>Something like the sea in the evening. Windows looks at the content of a file and not at its name.</summary>
    private static byte[] Sea()
    {
        const int width = 960, height = 600;
        Rgb[] shades = [new(24, 32, 72), new(98, 76, 132), new(240, 148, 110), new(38, 62, 96), new(12, 24, 48)];
        double[] places = [0, 0.38, 0.6, 0.605, 1];
        var pixels = new byte[width * height * 4];
        for (var row = 0; row < height; row++)
        {
            var at = row / (height - 1.0);
            var next = Math.Max(Array.FindIndex(places, place => place >= at), 1);
            var shade = Rgb.Between(shades[next - 1], shades[next], (at - places[next - 1]) / (places[next] - places[next - 1]));
            for (var column = 0; column < width; column++)
            {
                var start = (row * width + column) * 4;
                (pixels[start], pixels[start + 1], pixels[start + 2], pixels[start + 3]) = (shade.Blue, shade.Green, shade.Red, 255);
            }
        }
        return Png.Encode(pixels, width, height);
    }
}
