using System.Text;
using System.Text.Json;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Movies;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>The other program reads the same examples in its tests (windows/movie/src/service.rs).</summary>
public sealed class MovieMessageTests
{
    private const string Folder = @"C:\Users\somebody\Videos\";

    private static readonly MovieJob s_full = new()
    {
        Start = 1.5, Crop = new PixelArea(10, 20, 300, 200), Speed = 2, Volumes = [1, 0.5], Format = MovieFormat.Hevc, Width = 1280,
        Rate = 30, LargestSize = 25_000_000, Scale = 2,
        Look = new OutputLook
        {
            CornerRadius = 16, Shadow = Shadow.System, Backdrop = Backdrop.Of(BackdropChoice.Dawn, null, null), Room = Room.All(56),
            Ratio = 1.5, Watermark = "two \"words\"",
        },
    };

    private static readonly ToExport[] s_requests =
    [
        new ToExport.Open($"{Folder}Recording.mp4", new StripSize(14, 240, 160)),
        new ToExport.Export($"{Folder}Recording.mp4", $"{Folder}Recording 2.mp4", s_full, null),
        new ToExport.Estimate(
            $"{Folder}Recording.mp4",
            new MovieJob
            {
                End = 12.25, Format = MovieFormat.Webp, Rate = 15, Quality = 0.5, Scale = 1.5,
                Look = new OutputLook { Backdrop = new Backdrop.Picture("sea") },
            },
            @"C:\Users\somebody\AppData\Roaming\Screenshot\Backdrops\sea.jpg"),
        new ToExport.Export(
            $"{Folder}Recording.mp4", $"{Folder}Recording.wav", new MovieJob { Format = MovieFormat.Wav }, null),
        new ToExport.Cancel(),
    ];

    private static string[] Lines(string file) =>
        Repository.Read($"windows/movie/fixtures/{file}").Split('\n', StringSplitOptions.RemoveEmptyEntries);

    private static JsonElement Parsed(string line) => JsonDocument.Parse(line).RootElement;

    private static FromExport? Read(string line) => ExportReader.Read(Encoding.UTF8.GetBytes(line));

    [Fact]
    public void Everything_that_this_program_asks_for_is_what_was_agreed()
    {
        var agreed = Lines("to-export.jsonl");
        Assert.Equal(agreed.Length, s_requests.Length);
        foreach (var (line, request) in agreed.Zip(s_requests))
        {
            var written = Encoding.UTF8.GetString(ExportWriter.Write(request));
            Assert.EndsWith("\n", written);
            Assert.True(JsonElement.DeepEquals(Parsed(line), Parsed(written)), $"{line} became {written}");
        }
    }

    [Fact]
    public void Everything_that_the_other_program_answers_is_understood()
    {
        var answers = Lines("from-export.jsonl").Select(Read).ToList();
        var about = Assert.IsType<FromExport.About>(answers[0]);
        Assert.Equal(new StripSize(2, 1, 1), about.Strip);
        var movie = about.Movie;
        Assert.Equal((12.5, 1920, 1080, 59.5, 1_234_567L), (movie.Seconds, movie.Width, movie.Height, movie.Rate, movie.Bytes));
        Check.Same([MovieSound.System, MovieSound.Microphone], movie.Sounds);
        Assert.False(movie.HasCard);
        Check.Same(
            [
                new FromExport.Progress(0.25), new FromExport.Done(61_000_000, 1280, 720, 6.25), new FromExport.Estimated(5_000_000_000),
                new FromExport.Failed(MovieProblem.Nothing, null), new FromExport.Failed(MovieProblem.NoMedia, null),
                new FromExport.Failed(MovieProblem.NoEncoder, null), new FromExport.Failed(MovieProblem.DiskFull, null),
                new FromExport.Failed(MovieProblem.Other, 1_578_948),
            ],
            answers.Skip(1));
    }

    [Theory]
    [InlineData("")]
    [InlineData("nonsense")]
    [InlineData("[]")]
    [InlineData("""{"type":"party"}""")]
    [InlineData("""{"type":"progress"}""")]
    [InlineData("""{"type":"estimated","bytes":1e99}""")]
    [InlineData("""{"type":"failed","problem":{}}""")]
    [InlineData("""{"type":"about","movie":{"seconds":0,"width":2,"height":2,"rate":1,"bytes":1,"sounds":[]},"strip":[0,0,0]}""")]
    [InlineData("""{"type":"about","movie":{"seconds":1,"width":0,"height":2,"rate":1,"bytes":1,"sounds":[]},"strip":[0,0,0]}""")]
    [InlineData("""{"type":"about","movie":{"seconds":1,"width":2,"height":99999999,"rate":1,"bytes":1,"sounds":[]},"strip":[0,0,0]}""")]
    [InlineData("""{"type":"about","movie":{"seconds":1,"width":2,"height":2,"rate":1,"bytes":1,"sounds":[]},"strip":[1,1]}""")]
    public void Nonsense_is_no_answer(string line) => Assert.Null(Read(line));

    [Fact]
    public void What_this_version_does_not_know_still_counts()
    {
        Assert.Equal(new FromExport.Failed(MovieProblem.Other, null), Read("""{"type":"failed","problem":{"kind":"bad-weather"}}"""));
        Assert.Equal(new FromExport.Progress(1), Read("""{"type":"progress","share":7}"""));
    }

    [Fact]
    public void A_single_color_is_one_stop()
    {
        var look = new OutputLook { Backdrop = Backdrop.Of(BackdropChoice.Solid, "#102030", null) };
        var line = Encoding.UTF8.GetString(ExportWriter.Write(new ToExport.Estimate("a", new MovieJob { Look = look }, null)));
        Assert.Contains("\"backdrop\":{\"Colors\":{\"stops\":[{\"position\":0,\"color\":1056816}],\"angle\":0}}", line);
    }

    // Devices

    [Fact]
    public void Devices_have_a_name_and_something_to_remember_them_by()
    {
        var devices = RecordingDevices.Read(
            """{"microphones":[{"id":"{1}","name":"Headset"},{"id":"","name":"x"},{"id":"{2}","name":""}],"cameras":[]}""");
        Check.Same([new NamedDevice("{1}", "Headset")], devices.Microphones);
        Assert.Empty(devices.Cameras);
        foreach (var nonsense in new[] { "", "[]", "{}", """{"microphones":5,"cameras":[]}""" })
        {
            Assert.Empty(RecordingDevices.Read(nonsense).Microphones);
        }
    }

    [Fact]
    public void A_device_that_is_chosen_but_not_connected_stays_in_the_list()
    {
        NamedDevice[] connected = [new("{1}", "Headset")];
        Check.Same(["usual", "Headset"], Names(""));
        Check.Same(["usual", "Headset"], Names("{1}"));
        Check.Same(["usual", "Headset", "gone"], Names("{2}"));

        IEnumerable<string> Names(string chosen) =>
            RecordingDevices.Offered(connected, chosen, "usual", "gone").Select(device => device.Name);
    }
}
