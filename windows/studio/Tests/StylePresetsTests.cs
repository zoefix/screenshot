using System.Text.Json;
using System.Text.Json.Nodes;
using Screenshot.Studio.Looks;
using Screenshot.Studio.Preferences;
using Xunit;

namespace Screenshot.Studio.Tests;

/// <summary>What the tests of the app for macOS want to know as well (StylePresetsTests.swift).</summary>
public sealed class StylePresetsTests
{
    private readonly Bench _bench = new();

    private PreferenceModel Preferences => _bench.Preferences;

    private StylePreset Preset(string name, OutputStyle style = OutputStyle.Backdrop) => new(name, style, StyleSettings.Of(Preferences));

    private static StylePresets Presets(params ReadOnlySpan<StylePreset> all)
    {
        var presets = new StylePresets();
        foreach (var preset in all) Assert.True(presets.Keep(preset));
        return presets;
    }

    [Fact]
    public void A_look_comes_back_as_it_was()
    {
        var picture = Guid.NewGuid().ToString().ToUpperInvariant();
        Preferences.Set(Key.FollowSystemCorners, false);
        Preferences.Set(Key.CornerRadius, 24);
        Preferences.Set(Key.Shadow, ShadowChoice.Soft);
        Preferences.Set(Key.ShadowRoom, 12);
        Preferences.Set(Key.Backdrop, BackdropChoice.Picture);
        Preferences.Set(Key.BackdropPicture, picture);
        Preferences.Set(Key.BackdropPadding, 80);
        Preferences.Set(Key.Ratio, OutputRatio.Portrait);
        Preferences.Set(Key.Watermark, "Aurora “2026”");
        Preferences.Set(Key.Format, ImageFormat.Webp);
        Presets(Preset("Blog")).StoreIn(Preferences);
        var kept = Assert.Single(StylePresets.Of(Preferences).All);
        Assert.Equal(Preset("Blog"), kept);

        var other = new Bench();
        kept.Settings.StoreIn(other.Preferences);
        Assert.Equal(StyleSettings.Of(Preferences), StyleSettings.Of(other.Preferences));
        Assert.Equal(kept.Look, OutputLook.Of(StyleSettings.Of(other.Preferences), OutputStyle.Backdrop));
        Assert.Equal(ImageFormat.Png, other.Preferences.Get(Key.Format));
    }

    [Fact]
    public void Leaves_the_color_and_the_picture_alone_that_it_does_not_need()
    {
        Preferences.Set(Key.BackdropPicture, "somebody's own");
        Preferences.Set(Key.BackdropColor, "#123456");
        var dawn = Preset("Dawn");
        Assert.True(dawn.Settings.Picture is null && dawn.Settings.Color is null);
        dawn.Settings.StoreIn(Preferences);
        Assert.Equal("somebody's own", Preferences.Get(Key.BackdropPicture));
        Assert.Equal("#123456", Preferences.Get(Key.BackdropColor));
    }

    /// <summary>Until 1.0.1 nobody could choose how much room a shadow has.</summary>
    [Theory]
    [InlineData(ShadowChoice.System, 56)]
    [InlineData(ShadowChoice.Soft, 14 * 2.8)]
    public void An_old_preset_looks_the_way_it_did(ShadowChoice choice, double room)
    {
        Preferences.Set(Key.Shadow, choice);
        var entries = JsonNode.Parse(Presets(Preset("Clear", OutputStyle.Transparent), Preset("Blog")).Write())!.AsArray();
        foreach (var entry in entries) Assert.True(entry!["settings"]!.AsObject().Remove("shadowRoom"));
        var presets = StylePresets.Read(entries.ToJsonString())!;
        var (clear, blog, shadow) = (presets["Clear"]!, presets["Blog"]!, Shadow.Of(choice)!);
        Assert.Equal(new OutputLook { CornerRadius = 16, Shadow = shadow, Room = Room.For(shadow) }, clear.Look);

        blog.Settings.StoreIn(Preferences);
        // It says nothing about transparent images.
        Assert.Equal(28, Preferences.Get(Key.ShadowRoom));
        clear.Settings.StoreIn(Preferences);
        Assert.Equal(room, Preferences.Get(Key.ShadowRoom));
        Assert.Equal(clear.Look, OutputLook.Of(StyleSettings.Of(Preferences), OutputStyle.Transparent));
    }

    [Fact]
    public void Names_are_short_and_unique()
    {
        var presets = new StylePresets();
        Assert.True(presets.Keep(Preset("  My \n  blog ")));
        Assert.Equal("My blog", Assert.Single(presets.All).Name);
        // The new one takes the place of the old one.
        Assert.True(presets.Keep(Preset("my BLOG", OutputStyle.Plain)));
        Assert.Equal(OutputStyle.Plain, Assert.Single(presets.All).Style);
        Assert.Equal("my BLOG", presets["MY blog"]?.Name);
        Assert.True(presets.Keep(Preset(new string('長', 99))));
        Assert.Equal(StylePresets.LongestName, presets.All[^1].Name.Length);
        Assert.False(presets.Keep(Preset(" \n ")));
        Assert.Equal(2, presets.All.Count);
    }

    [Fact]
    public void There_are_not_too_many()
    {
        var presets = new StylePresets();
        for (var number = 1; number <= StylePresets.Limit; number++) Assert.True(presets.Keep(Preset($"Style {number}")));
        Assert.True(presets.IsFull);
        Assert.False(presets.Keep(Preset("One more")));
        // Each of them can still be changed.
        Assert.True(presets.Keep(Preset("Style 3", OutputStyle.Plain)));
        Assert.Equal(OutputStyle.Plain, presets["Style 3"]?.Style);
        presets.Remove("Style 3");
        Assert.False(presets.IsFull);
        Assert.Null(presets["Style 3"]);
    }

    [Fact]
    public void Suggests_a_name_that_nobody_has()
    {
        static string Name(int number) => $"Style {number}";
        Assert.Equal("Style 1", new StylePresets().FreeName(Name));
        Assert.Equal("Style 3", Presets(Preset("style 1"), Preset("Style 2"), Preset("Style 4")).FreeName(Name));
    }

    [Fact]
    public void What_is_broken_is_left_out()
    {
        var entries = JsonNode.Parse(Presets(Preset("Blog"), Preset("Chat")).Write())!.AsArray();
        JsonNode Changed(Action<JsonObject> change)
        {
            var entry = entries[0]!.DeepClone();
            change(entry.AsObject());
            return entry;
        }
        var mixed = new JsonArray(
            5, "Blog", new JsonObject(), Changed(entry => entry["name"] = " "), Changed(entry => entry["style"] = "sepia"),
            Changed(entry =>
            {
                entry["name"] = "Red";
                entry["settings"]!["backdrop"] = "solid";
                entry["settings"]!["color"] = "red";
            }),
            Changed(entry =>
            {
                entry["name"] = "Path";
                entry["settings"]!["backdrop"] = "picture";
                entry["settings"]!["picture"] = @"..\..\secret";
            }),
            entries[0]!.DeepClone(), entries[1]!.DeepClone(), Changed(entry => entry["style"] = "plain"));
        var presets = StylePresets.Read(mixed.ToJsonString())!;
        Check.Same(["Blog", "Chat"], presets.All.Select(preset => preset.Name));
        Assert.Equal(OutputStyle.Backdrop, presets.All[0].Style);
        foreach (var nonsense in new[] { "", "{}", "[", "null", "5" }) Assert.Null(StylePresets.Read(nonsense));
    }

    [Fact]
    public void Is_stored_as_on_macOS()
    {
        var entry = JsonDocument.Parse(Presets(Preset("Blog")).Write()).RootElement[0];
        Check.Same(["name", "style", "settings"], entry.EnumerateObject().Select(member => member.Name));
        Check.Same(
            ["followsSystemCorners", "cornerRadius", "shadow", "shadowRoom", "backdrop", "padding", "ratio", "watermark"],
            entry.GetProperty("settings").EnumerateObject().Select(member => member.Name));
    }
}
