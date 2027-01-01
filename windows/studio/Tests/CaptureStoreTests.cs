using System.Text.Json.Nodes;
using Screenshot.Studio.Bridging;
using Screenshot.Studio.History;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>Through the library that the windows use, with a history in files.</summary>
public sealed class CaptureStoreTests : IDisposable
{
    private readonly string _root = Directory.CreateTempSubdirectory("screenshot-history-").FullName;
    private readonly CaptureStore _store;

    public CaptureStoreTests() => _store = new CaptureStore(_root);

    public void Dispose() => Directory.Delete(_root, recursive: true);

    /// <summary>Writes a capture as the other program does.</summary>
    private string Add(int number, DateTimeOffset date, Action<JsonObject>? change = null)
    {
        var entry = new JsonObject
        {
            ["id"] = Entries.Id(number), ["date"] = date.UtcDateTime.ToString("yyyy-MM-dd'T'HH:mm:ss.fff'Z'"), ["kind"] = "window",
            ["appName"] = "Excel", ["width"] = 400, ["height"] = 200, ["scale"] = 2, ["isShaped"] = true, ["style"] = "backdrop",
        };
        change?.Invoke(entry);
        var folder = Directory.CreateDirectory(Path.Combine(_root, Entries.Id(number))).FullName;
        File.WriteAllText(Path.Combine(folder, "entry.json"), entry.ToJsonString());
        File.WriteAllBytes(Path.Combine(folder, "image.png"), new byte[1000]);
        File.WriteAllBytes(Path.Combine(folder, "preview.png"), new byte[100]);
        return folder;
    }

    [Fact]
    public void Reads_what_the_other_program_has_written()
    {
        Assert.Empty(_store.Entries());
        var date = Entries.Date("2026-12-31T15:26");
        Add(1, date, entry => entry["text"] = "1, 2, 3");
        Add(2, date.AddHours(1), entry => (entry["hasMarks"], entry["kind"], entry["isTemporary"]) = (true, "long", true));
        // Only a newer version of the app knows what that is.
        Add(3, date, entry => entry["kind"] = "hologram");

        var (second, first) = (_store.Entries()[0], _store.Entries()[1]);
        Assert.Equal(2, _store.Entries().Count);
        Assert.Equal((Entries.Id(1), date, CaptureKind.Window, 400, 200), (first.Id, first.Date, first.Kind, first.Width, first.Height));
        Assert.Equal((2.0, OutputStyle.Backdrop, "Excel", "1, 2, 3"), (first.Scale, first.Style, first.App, first.Text));
        Assert.Equal((true, false, false), (first.IsShaped, first.HasMarks, first.IsTemporary));
        Assert.Equal((CaptureKind.Long, true, true), (second.Kind, second.HasMarks, second.IsTemporary));
        Assert.Equal(first, _store.Entry(Entries.Id(1)));
        Assert.Null(_store.Entry(Entries.Id(9)));
    }

    [Fact]
    public void Knows_where_the_files_are()
    {
        var folder = Add(1, DateTimeOffset.UtcNow);
        var files = _store.Files(Entries.Id(1))!;
        Assert.Equal((Path.Combine(folder, "image.png"), Path.Combine(folder, "preview.png")), (files.Image, files.Preview));
        Assert.Null(files.Marks);
        Assert.Equal((400, 200), (files.Width, files.Height));
        Assert.Null(_store.Files(Entries.Id(9)));
        Assert.True(_store.Size() > 1100);
    }

    [Fact]
    public void Deletes_what_it_is_asked_to_delete()
    {
        for (var number = 1; number <= 3; number++) Add(number, DateTimeOffset.UtcNow.AddDays(-20 * number));
        Assert.Equal(2, _store.CountOutdated(30, 0));
        Assert.Equal(0, _store.CountOutdated(0, 0));
        _store.Clean(50, 0);
        Assert.Equal(2, _store.Entries().Count);
        Assert.True(_store.Remove([Entries.Id(1), Entries.Id(9)]));
        Assert.Equal(Entries.Id(2), Assert.Single(_store.Entries()).Id);
        Assert.False(_store.Remove([".."]));
        Assert.True(_store.RemoveAll());
        Assert.Empty(Directory.EnumerateDirectories(_root));
    }

    [Fact]
    public void Says_why_there_is_no_answer()
    {
        Assert.Equal("invalid", Assert.Throws<BridgeException>(() => new CaptureStore("History").Size()).Problem);
        Assert.Equal("nonsense", Assert.Throws<BridgeException>(() => Bridge.Ask(writer => writer.WriteNullValue())).Problem);
    }
}
