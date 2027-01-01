namespace Screenshot.Studio.Messages;

/// <summary>A version that can be installed. All of it comes from the network.</summary>
/// <param name="Notes">Markdown.</param>
/// <param name="Size">In bytes.</param>
public sealed record News(string Version, string Title, string Notes, string Page, DateTimeOffset? PublishedAt, long Size);

public abstract record UpdateState
{
    private UpdateState()
    {
    }

    /// <summary>The version it is about, if there is one.</summary>
    public virtual News? About => null;

    /// <summary>Nobody has asked yet.</summary>
    public sealed record Unknown : UpdateState;

    public sealed record Checking : UpdateState;

    /// <summary>This is the newest version.</summary>
    public sealed record Current : UpdateState;

    public sealed record Available(News News) : UpdateState
    {
        public override News About => News;
    }

    /// <param name="Share">From 0 to 1.</param>
    public sealed record Loading(News News, double Share) : UpdateState
    {
        public override News About => News;
    }

    /// <summary>The app ends any moment and comes back as the new version.</summary>
    public sealed record Installing(News News) : UpdateState
    {
        public override News About => News;
    }

    /// <param name="Problem">The key of a text.</param>
    public sealed record Failed(News? News, string Problem) : UpdateState
    {
        public override News? About => News;
    }
}
