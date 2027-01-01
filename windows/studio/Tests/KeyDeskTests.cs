using Screenshot.Studio.Messages;
using Screenshot.Studio.Translation;
using Xunit;

namespace Screenshot.Studio.Tests;

public sealed class KeyDeskTests
{
    private static readonly ModelAccess s_access = new(
        "openai", "chat", "https://api.openai.com/v1", ModelChoice.None, new ModelOptions(null, null, null, true, ""), "");

    private readonly List<FromStudio.ModelKey> _sent = [];
    private readonly KeyDesk _desk;

    public KeyDeskTests() => _desk = new KeyDesk(message => _sent.Add((FromStudio.ModelKey)message), TimeSpan.FromMinutes(1));

    private static CancellationToken Token => TestContext.Current.CancellationToken;

    [Fact]
    public async Task Every_answer_finds_its_question()
    {
        var look = _desk.Ask(KeyAction.Look, s_access, Token);
        var check = _desk.Ask(KeyAction.Check, s_access, Token);
        Check.Same([KeyAction.Look, KeyAction.Check], _sent.Select(message => message.Action));
        _desk.Take(new ToStudio.ModelKey(_sent[1].Id, true, new ModelCheck([], null, null, 0.5)));
        Assert.Equal(0.5, (await check)?.Check?.Seconds);
        Assert.False(look.IsCompleted);
        _desk.Take(new ToStudio.ModelKey(_sent[0].Id, true, null));
        Assert.Equal(new KeyAnswer(true), await look);
        // Nobody waits for this one any more.
        _desk.Take(new ToStudio.ModelKey(_sent[0].Id, false, null));
    }

    [Fact]
    public async Task Nobody_waits_forever()
    {
        var desk = new KeyDesk(_ => { }, TimeSpan.FromMilliseconds(5));
        Assert.Null(await desk.Ask(KeyAction.Keep, s_access, Token));
        // A service may take longer than that, and the other program knows how long.
        using var stop = new CancellationTokenSource();
        var check = desk.Ask(KeyAction.Check, s_access, stop.Token);
        await Task.Delay(30, Token);
        Assert.False(check.IsCompleted);
        await stop.CancelAsync();
        await Assert.ThrowsAnyAsync<OperationCanceledException>(() => check);
    }

    [Fact]
    public async Task All_who_ask_about_the_assistants_get_the_same_answer()
    {
        var count = 0;
        var desk = new AssistantDesk(_ => count++, TimeSpan.FromMinutes(1));
        var (one, other) = (desk.Look(Token), desk.Look(Token));
        desk.Take(new ToStudio.Assistants([new AssistantReport("codex", null, [], null)]));
        Assert.Equal((1, 1, 2), ((await one).Count, (await other).Count, count));
        Assert.Empty(await new AssistantDesk(_ => { }, TimeSpan.FromMilliseconds(5)).Look(Token));
    }
}
