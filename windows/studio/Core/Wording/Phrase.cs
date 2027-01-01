namespace Screenshot.Studio.Wording;

/// <summary>Something to say, in whatever language it is going to be.</summary>
/// <param name="Key">That of a text.</param>
/// <param name="Values">What the text takes.</param>
public sealed record Phrase(string Key, params object[] Values)
{
    /// <param name="text">The text for a key.</param>
    public string In(Func<string, string> text) => Filling.Fill(text(Key), Values);
}
