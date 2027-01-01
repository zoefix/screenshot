using Screenshot.Studio.Preferences;
using Screenshot.Studio.Saving;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>With the same examples as the tests of the core (core/screenshot-store/src/file_name.rs), which makes the real names.</summary>
public sealed class FileNameTests
{
    private static readonly Dictionary<string, string> s_values = new()
    {
        ["date"] = "2026-12-29", ["time"] = "14.20.36", ["app"] = "Safari", ["window"] = "Apple", ["width"] = "2560", ["height"] = "1440",
        ["number"] = "7",
    };

    private static readonly Dictionary<string, string> s_anonymous = new(s_values) { ["app"] = "", ["window"] = "  " };

    [Theory]
    [InlineData("Screenshot {date} at {time}", "Screenshot 2026-12-29 at 14.20.36")]
    [InlineData("{app} - {window} {width}x{height} #{number}", "Safari - Apple 2560x1440 #7")]
    [InlineData("{app}{app}", "SafariSafari")]
    [InlineData("{user} {Date} {date", "{user} {Date} {date")]
    [InlineData("{{app}} {} }{", "{Safari} {} }{")]
    [InlineData("a/b\\c:d*e?f\"g<h>i|j", "a-b-c-d-e-f-g-h-i-j")]
    [InlineData("a\tb\nc\u007Fd\0e", "a b c d e")]
    [InlineData("photo\u202Egnp.exe", "photognp.exe")]
    [InlineData(" ..hidden. . ", "hidden")]
    [InlineData("....", "Screenshot")]
    [InlineData("", "Screenshot")]
    [InlineData(" \u3000\t", "Screenshot")]
    [InlineData("con", "con_")]
    [InlineData("NUL.txt", "NUL_.txt")]
    [InlineData("Com1 .backup", "Com1_ .backup")]
    [InlineData("LPT³", "LPT³_")]
    [InlineData("CON. .", "CON_")]
    [InlineData("Console", "Console")]
    [InlineData("COM10", "COM10")]
    [InlineData("my con", "my con")]
    public void Makes_a_name(string template, string name) => Assert.Equal(name, FileName.Render(template, s_values));

    [Theory]
    [InlineData("{app} {date}", "2026-12-29")]
    [InlineData("{date} {app}", "2026-12-29")]
    [InlineData("Screenshot {window} {date}", "Screenshot 2026-12-29")]
    [InlineData("{app} - {date}", "2026-12-29")]
    [InlineData("A - {app} - B", "A - B")]
    [InlineData("{date}_{app}_{time}", "2026-12-29_14.20.36")]
    [InlineData("{app} {window} {date}", "2026-12-29")]
    [InlineData("{date} {app} {window}", "2026-12-29")]
    [InlineData("{app}", "Screenshot")]
    public void A_missing_value_takes_one_separator_along(string template, string name) =>
        Assert.Equal(name, FileName.Render(template, s_anonymous));

    [Fact]
    public void Values_keep_their_own_separators()
    {
        var values = new Dictionary<string, string>(s_values) { ["app"] = "Foo Inc_", ["window"] = "" };
        Assert.Equal("Foo Inc_", FileName.Render("{app}{window}", values));
        Assert.Equal("Foo Inc_7", FileName.Render("{app}{window} {number}", values));
        values["window"] = "../../etc/passwd";
        Assert.Equal("-..-etc-passwd", FileName.Render("{window}", values));
    }

    [Fact]
    public void Is_never_longer_than_file_systems_allow()
    {
        Assert.Equal(new string('a', 200), FileName.Render(new string('a', 500), s_values));
        // Three bytes each: 66 of them fit, and two bytes stay unused.
        Assert.Equal(new string('圖', 66), FileName.Render(new string('圖', 100), s_values));
        Assert.Equal(new string('a', 199), FileName.Render($"{new string('a', 199)} b", s_values));
    }

    // The template in the settings

    private const string Standard = "Screenshot {date} {time}";

    [Fact]
    public void The_usual_template_is_stored_as_nothing()
    {
        Assert.Equal("", FileNameTemplate.Stored(Standard, Standard));
        Assert.Equal("", FileNameTemplate.Stored($"  {Standard} ", Standard));
        Assert.Equal("", FileNameTemplate.Stored(" ", Standard));
        Assert.Equal(Standard, FileNameTemplate.Shown("", Standard));
    }

    [Fact]
    public void Keeps_what_the_user_has_typed()
    {
        Assert.Equal("{app} {date}", FileNameTemplate.Stored("{app} {date} ", Standard));
        Assert.Equal("{app}", FileNameTemplate.Shown("{app}", Standard));
        Assert.Equal(200, FileNameTemplate.Stored(new string('a', 900), Standard).Length);
    }

    [Fact]
    public void The_example_looks_like_a_real_file()
    {
        var moment = new DateTime(2026, 12, 9, 7, 5, 3);
        Assert.Equal("Screenshot 2026-12-09 07.05.03.jpg", FileNameTemplate.Example(Standard, moment, "Edge", ImageFormat.Jpeg));
        Assert.Equal("Edge 1280x720.webp", FileNameTemplate.Example("{app} {width}x{height}", moment, "Edge", ImageFormat.Webp));
    }
}

public sealed class SaveFolderTests : IDisposable
{
    private readonly string _folder = Path.Combine(AppContext.BaseDirectory, $"folder-{Guid.NewGuid():N}");

    public void Dispose()
    {
        if (Directory.Exists(_folder)) Directory.Delete(_folder, recursive: true);
    }

    [Fact]
    public void The_usual_one_is_never_missing()
    {
        var folder = new SaveFolder("", _folder);
        Assert.True(folder.IsUsual && !folder.IsMissing);
        Assert.Equal(_folder, folder.Path);
    }

    [Fact]
    public void Notices_one_that_is_gone()
    {
        var folder = new SaveFolder(_folder, "elsewhere");
        Assert.True(folder.IsMissing);
        Directory.CreateDirectory(_folder);
        Assert.False(folder.IsMissing);
    }

    [Fact]
    public void Accepts_only_folders_that_can_be_written_to()
    {
        var folder = new SaveFolder("", "elsewhere");
        Assert.Null(folder.Stored(_folder));
        Directory.CreateDirectory(_folder);
        Assert.Equal(_folder, folder.Stored(_folder));
        Assert.Equal(_folder, folder.Stored(_folder + Path.DirectorySeparatorChar));
        Assert.Empty(Directory.GetFileSystemEntries(_folder));
        var file = Path.Combine(_folder, "file");
        File.WriteAllText(file, "");
        Assert.Null(folder.Stored(file));
    }

    [Fact]
    public void To_choose_the_usual_one_is_to_choose_nothing()
    {
        Directory.CreateDirectory(_folder);
        Assert.Equal("", new SaveFolder("elsewhere", _folder).Stored(_folder));
    }
}
