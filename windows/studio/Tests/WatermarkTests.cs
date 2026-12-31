using Screenshot.Studio.Looks;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>With the same numbers as the tests of the app for macOS (WatermarkTests.swift).</summary>
public sealed class WatermarkTests
{
    [Theory]
    [InlineData(400, 13)]
    [InlineData(56, 13)]
    [InlineData(30, 10.8)]
    [InlineData(20, 7.2)]
    public void Grows_with_the_room(double strip, double size) => Assert.Equal(size, Watermark.Size(strip)!.Value, 0.001);

    [Theory]
    [InlineData(19)]
    [InlineData(0)]
    public void Vanishes_without_room(double strip) => Assert.Null(Watermark.Size(strip));

    [Fact]
    public void Gets_smaller_where_it_is_too_long()
    {
        Assert.Equal(974, Watermark.Width(1000, 13));
        Assert.Equal(7.8, Watermark.Fitted(13, 1000, 600), 1e-9);
        Assert.Equal(Watermark.Smallest, Watermark.Fitted(13, 1000, 300));
        // There is no reason to be larger than what fits in height.
        Assert.Equal(9, Watermark.Fitted(9, 100, 600));
        Assert.Equal(9, Watermark.Fitted(9, 0, 600));
    }

    /// <summary>The middle of the backdrops below the image, where the line stands.</summary>
    [Theory]
    [InlineData(0xF4F1EB, false)]
    [InlineData(0xBAD5EA, false)]
    [InlineData(0xC7A8F5, false)]
    [InlineData(0x3A3D46, true)]
    [InlineData(0x6C468E, true)]
    public void Is_easy_to_read_on_any_backdrop(int ground, bool isWhite)
    {
        var color = Rgb.Of((uint)ground);
        Assert.Equal(isWhite, Watermark.IsWhite(color.Red / 255.0, color.Green / 255.0, color.Blue / 255.0));
    }

    [Fact]
    public void Is_one_short_line()
    {
        Assert.Equal("© Aurora  2026", Watermark.Cleaned(" © Aurora\r\n 2026 "));
        Assert.Null(Watermark.Cleaned(" \n\t "));
        Assert.Null(Watermark.Cleaned(""));
        Assert.Equal(Watermark.Longest, Characters.Count(Watermark.Cleaned(new string('長', 99))!));
    }

    [Fact]
    public void Counts_what_people_take_for_one_character()
    {
        const string wave = "👋🏽";
        Assert.Equal(3, Characters.Count($"a{wave}é"));
        Assert.Equal($"a{wave}", Characters.First($"a{wave}é", 2));
    }
}
