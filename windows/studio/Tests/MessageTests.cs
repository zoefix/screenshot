using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Translation;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>The other program reads the same examples in its tests (windows/settings/src/messages.rs).</summary>
public sealed class MessageTests
{
    private static readonly JsonElement s_agreed = JsonDocument.Parse(Repository.Read("spec/fixtures/windows/messages.json")).RootElement;
    private static readonly IComparer<Type> s_byName = Comparer<Type>.Create((one, other) => string.CompareOrdinal(one.Name, other.Name));

    [Fact]
    public void Everything_that_the_other_program_says_is_understood()
    {
        foreach (var message in s_agreed.GetProperty("toStudio").EnumerateArray())
        {
            var read = MessageReader.Read(Encoding.UTF8.GetBytes(message.GetRawText()));
            Assert.True(read is not null, $"{message} makes no sense");
            var again = JsonDocument.Parse(Describe(read).ToJsonString()).RootElement;
            Assert.True(JsonElement.DeepEquals(message, again), $"{message} became {again}");
        }
    }

    [Fact]
    public void Everything_that_this_program_says_is_what_was_agreed()
    {
        foreach (var message in s_agreed.GetProperty("fromStudio").EnumerateArray())
        {
            var line = Encoding.UTF8.GetString(MessageWriter.Write(Order(message)));
            Assert.True(JsonElement.DeepEquals(message, JsonDocument.Parse(line).RootElement), $"{message} became {line}");
        }
    }

    [Fact]
    public void There_is_an_example_for_every_kind_of_message()
    {
        var known = s_agreed.GetProperty("toStudio").EnumerateArray()
            .Select(message => MessageReader.Read(Encoding.UTF8.GetBytes(message.GetRawText()))!.GetType()).ToHashSet();
        Check.Same(typeof(ToStudio).GetNestedTypes().Order(s_byName), known.Order(s_byName));
        var said = s_agreed.GetProperty("fromStudio").EnumerateArray().Select(message => Order(message).GetType()).ToHashSet();
        Check.Same(typeof(FromStudio).GetNestedTypes().Order(s_byName), said.Order(s_byName));
    }

    [Theory]
    [InlineData("")]
    [InlineData("{}")]
    [InlineData("[]")]
    [InlineData("null")]
    [InlineData("nonsense")]
    [InlineData("""{"type":"nonsense"}""")]
    [InlineData("""{"type":5}""")]
    [InlineData("""{"type":"show"}""")]
    [InlineData("""{"type":"show","window":"weather"}""")]
    [InlineData("""{"type":"used","captures":[],"action":"burn","files":[]}""")]
    [InlineData("""{"type":"used","captures":["A"],"action":"save"}""")]
    [InlineData("""{"type":"settings","values":5}""")]
    [InlineData("""{"type":"taken-keys","names":[5]}""")]
    [InlineData("""{"type":"update","state":"available"}""")]
    [InlineData("""{"type":"update","state":"available","news":{"version":null}}""")]
    [InlineData("""{"type":"about","version":"1.0","saveFolder":null,"backdrops":"","wallpaper":null,"history":""}""")]
    [InlineData("""{"type":"about","version":"1.0","saveFolder":"","backdrops":"","wallpaper":null}""")]
    [InlineData("""{"type":"model-key","id":-1,"isKept":true,"check":null}""")]
    [InlineData("""{"type":"model-key","id":1,"isKept":true,"check":{"problem":null}}""")]
    [InlineData("""{"type":"model-key","id":1,"isKept":true,"check":{"models":[{"id":"m","name":5}]}}""")]
    [InlineData("""{"type":"assistants","reports":[{"trouble":null}]}""")]
    public void Nonsense_is_no_message(string line) => Assert.Null(MessageReader.Read(Encoding.UTF8.GetBytes(line)));

    [Fact]
    public void A_page_that_this_version_does_not_have_leads_to_the_window()
    {
        var read = MessageReader.Read("""{"type":"show","window":"settings","pane":"history"}"""u8.ToArray());
        Assert.Equal(new ToStudio.Show(WindowKind.Settings, null, null, null), read);
    }

    [Fact]
    public void Formats_that_this_version_does_not_know_are_left_out()
    {
        var read = Assert.IsType<ToStudio.Formats>(MessageReader.Read("""{"type":"formats","names":["png","jxl","pdf"]}"""u8.ToArray()));
        Check.Same([ImageFormat.Png, ImageFormat.Pdf], read.Names);
    }

    [Fact]
    public void A_problem_that_this_version_does_not_know_is_still_one()
    {
        var line = """{"type":"model-key","id":1,"isKept":false,"check":{"models":[],"problem":{"type":"full-moon"}}}"""u8;
        var read = Assert.IsType<ToStudio.ModelKey>(MessageReader.Read(line.ToArray()));
        Assert.Equal(new ModelProblem(ProblemKind.Other), read.Check?.Problem);
    }

    /// <summary>It is part of this message and of nothing else, whoever writes that down.</summary>
    [Fact]
    public void Nobody_finds_a_key_in_a_log()
    {
        var access = new ModelAccess(
            "openai", "chat", "https://api.openai.com/v1", ModelChoice.None, new ModelOptions(null, null, null, true, ""), "sk-secret");
        Assert.DoesNotContain("secret", $"{access} {new FromStudio.ModelKey(1, KeyAction.Keep, access)}");
        Assert.Contains("sk-secret", Encoding.UTF8.GetString(MessageWriter.Write(new FromStudio.ModelKey(1, KeyAction.Keep, access))));
    }

    [Fact]
    public void A_message_is_one_line()
    {
        var line = MessageWriter.Write(new FromStudio.Change(Key.Watermark.Name, "two\nlines"));
        Assert.Equal(line.Length - 1, Array.IndexOf(line, (byte)'\n'));
    }

    [Fact]
    public void Whole_numbers_have_no_point_because_some_settings_only_take_those() =>
        Assert.Contains("\"value\":10}", Encoding.UTF8.GetString(MessageWriter.Write(new FromStudio.Change(Key.Delay.Name, 10.0))));

    // The stream

    [Fact]
    public void Lines_come_out_one_after_the_other_however_they_arrive()
    {
        var text = """{"type":"tried"}""" + "\n" + "nonsense\n" + """{"type":"close"}""" + "\n" + """{"type":"tried"}""";
        foreach (var size in new[] { 1, 7, 1000 })
        {
            List<ToStudio> received = [];
            List<long> rejected = [];
            Assert.True(MessageStream.Read(new Drip(Encoding.UTF8.GetBytes(text), size), received.Add, rejected.Add));
            // The last one has no end, so nobody knows whether it is complete.
            Check.Same([new ToStudio.Tried(), new ToStudio.Close()], received);
            Check.Same([8L], rejected);
        }
    }

    [Fact]
    public void A_message_that_never_ends_is_the_last_one()
    {
        var endless = new byte[MessageReader.Longest + (1 << 17)];
        Assert.False(MessageStream.Read(new MemoryStream(endless), _ => Assert.Fail("there is no message"), _ => { }));
    }

    /// <summary>The message as JSON again, so that nothing in it can get lost without anybody noticing.</summary>
    private static JsonObject Describe(ToStudio message) => message switch
    {
        ToStudio.About about => new()
        {
            ["type"] = "about", ["version"] = about.Version, ["saveFolder"] = about.SaveFolder, ["backdrops"] = about.Backdrops,
            ["wallpaper"] = about.Wallpaper, ["history"] = about.History,
        },
        ToStudio.Settings settings => new()
        {
            ["type"] = "settings",
            ["values"] = JsonSerializer.SerializeToNode(settings.Values),
        },
        ToStudio.Show show => new()
        {
            ["type"] = "show", ["window"] = show.Window.ToString().ToLowerInvariant(), ["pane"] = show.Pane?.ToString().ToLowerInvariant(),
            ["capture"] = show.Capture, ["movie"] = show.Movie,
        },
        ToStudio.TakenKeys taken => new() { ["type"] = "taken-keys", ["names"] = JsonSerializer.SerializeToNode(taken.Names) },
        ToStudio.Formats formats => new()
        {
            ["type"] = "formats", ["names"] = JsonSerializer.SerializeToNode(formats.Names.Select(Choices.Formats.Of)),
        },
        ToStudio.Update update => Describe(update.State),
        ToStudio.Problem problem => new() { ["type"] = "problem", ["problem"] = problem.Text },
        ToStudio.Tried => new() { ["type"] = "tried" },
        ToStudio.Used used => new()
        {
            ["type"] = "used", ["captures"] = JsonSerializer.SerializeToNode(used.Captures),
            ["action"] = CaptureActions.Names.Of(used.Action), ["files"] = JsonSerializer.SerializeToNode(used.Files),
        },
        ToStudio.ModelKey key => new()
        {
            ["type"] = "model-key", ["id"] = key.Id, ["isKept"] = key.IsKept,
            ["check"] = key.Check is { } check ? Describe(check) : null,
        },
        ToStudio.Assistants assistants => new()
        {
            ["type"] = "assistants", ["reports"] = new JsonArray([.. assistants.Reports.Select(report => Describe(report))]),
        },
        ToStudio.Close => new() { ["type"] = "close" },
        _ => throw new ArgumentOutOfRangeException(nameof(message), message, null),
    };

    private static JsonObject Describe(UpdateState state)
    {
        var name = state.GetType().Name.ToLowerInvariant();
        var described = new JsonObject { ["type"] = "update", ["state"] = name };
        if (state.About is not null || state is UpdateState.Failed) described["news"] = state.About is { } news ? Describe(news) : null;
        if (state is UpdateState.Loading loading) described["share"] = loading.Share;
        if (state is UpdateState.Failed failed) described["problem"] = failed.Problem;
        return described;
    }

    private static JsonObject Describe(News news) => new()
    {
        ["version"] = news.Version, ["title"] = news.Title, ["notes"] = news.Notes, ["page"] = news.Page,
        ["publishedAt"] = news.PublishedAt?.UtcDateTime.ToString("yyyy-MM-dd'T'HH:mm:ss'Z'"), ["size"] = news.Size,
    };

    private static JsonObject Describe(ModelCheck check) => new()
    {
        ["models"] = new JsonArray([.. check.Models.Select(model => new JsonObject
        {
            ["id"] = model.Id, ["name"] = model.Name, ["traits"] = Describe(model.Traits),
        })]),
        ["problem"] = check.Problem is { } problem ? Describe(problem) : null,
        ["traits"] = check.Traits is { } traits ? Describe(traits) : null,
        ["seconds"] = check.Seconds,
    };

    private static JsonObject Describe(ModelTraits traits)
    {
        var described = new JsonObject { ["without"] = JsonSerializer.SerializeToNode(traits.Without) };
        // What nobody knows is not there at all.
        if (traits.Sees is { } sees) described["sees"] = sees;
        if (traits.Efforts is { } efforts) described["efforts"] = JsonSerializer.SerializeToNode(efforts);
        return described;
    }

    private static JsonObject Describe(ModelProblem problem)
    {
        var described = new JsonObject { ["type"] = ModelProblem.Names.Of(problem.Kind) };
        if (problem.Kind == ProblemKind.TooManyRequests) described["seconds"] = problem.Seconds;
        if (problem.Kind == ProblemKind.Other) described["status"] = problem.Status;
        return described;
    }

    private static JsonObject Describe(AssistantReport report) => new()
    {
        ["assistant"] = report.Assistant, ["trouble"] = report.Trouble,
        ["models"] = new JsonArray([.. report.Models.Select(model => new JsonObject
        {
            ["id"] = model.Id, ["name"] = model.Name, ["efforts"] = JsonSerializer.SerializeToNode(model.Efforts),
            ["effort"] = model.Effort, ["by"] = model.By, ["paid"] = model.IsPaid,
        })]),
        ["usual"] = report.Usual is { } usual ? new JsonObject { ["model"] = usual.Model, ["effort"] = usual.Effort } : null,
    };

    /// <summary>What this program would have to want to say exactly that.</summary>
    private static FromStudio Order(JsonElement message)
    {
        string Text(string name) => message.GetProperty(name).GetString()!;
        string[] Texts(string name) => [.. message.GetProperty(name).EnumerateArray().Select(text => text.GetString()!)];
        return Text("type") switch
        {
            "change" => new FromStudio.Change(Text("name"), message.GetProperty("value") switch
            {
                { ValueKind: JsonValueKind.Null } => null,
                { ValueKind: JsonValueKind.String } text => text.GetString(),
                { ValueKind: JsonValueKind.Number } number => number.GetDouble(),
                var flag => flag.GetBoolean(),
            }),
            "pause-keys" => new FromStudio.PauseKeys(message.GetProperty("isPaused").GetBoolean()),
            "add-backdrop" => new FromStudio.AddBackdrop(Text("path")),
            "capture" => new FromStudio.Capture(),
            "guide-done" => new FromStudio.GuideDone(),
            "check-for-updates" => new FromStudio.CheckForUpdates(),
            "install-update" => new FromStudio.InstallUpdate(),
            "skip-version" => new FromStudio.SkipVersion(Text("version")),
            "use" => new FromStudio.Use(
                Texts("captures"), CaptureActions.Names.Find(Text("action"))!.Value,
                message.TryGetProperty("scale", out var scale) ? scale.GetDouble() : 1),
            "made" => new FromStudio.Made(Text("path")),
            "import" => new FromStudio.Import(Texts("paths")),
            "model-key" => new FromStudio.ModelKey(
                message.GetProperty("id").GetUInt32(), KeyActions.Names.Find(Text("action"))!.Value,
                ModelJson.ReadAccess(message.GetProperty("access"))),
            "look-at-assistants" => new FromStudio.LookAtAssistants(),
            "leaving" => new FromStudio.Leaving(message.GetProperty("shown").GetUInt32()),
            var type => throw new InvalidOperationException($"nobody here says {type}"),
        };
    }

    /// <summary>Gives a few bytes at a time, as a pipe may do.</summary>
    private sealed class Drip(byte[] bytes, int size) : MemoryStream(bytes)
    {
        public override int Read(byte[] buffer, int offset, int count) => base.Read(buffer, offset, Math.Min(count, size));

        public override int Read(Span<byte> buffer) => base.Read(buffer[..Math.Min(buffer.Length, size)]);
    }
}
