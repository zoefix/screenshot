namespace Screenshot.Studio.Controls;

/// <summary>Several controls in one, of which a single one speaks for all.</summary>
internal interface INamedControl
{
    /// <summary>What screen readers call it, and what they say about it on request.</summary>
    void Introduce(string name, string description);
}
