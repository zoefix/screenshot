using Microsoft.UI.Xaml;
using Screenshot.Studio.Translation;
using Screenshot.Studio.Wording;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Settings.Translating;

/// <summary>A line in the list of models. Public, because XAML reads it.</summary>
public sealed partial class ModelLine
{
    private readonly ModelTraits _traits;

    private ModelLine(string id, string name, string note, ModelTraits traits, bool isChosen) =>
        (Id, Name, Note, _traits, IsChosen) = (id, name, note, traits, isChosen);

    public string Name { get; }

    /// <summary>What a request needs, where that is not what people read.</summary>
    public string Note { get; }

    public Visibility NoteVisibility => Shown(Note.Length > 0);

    public string Sight => T("translation.model.sees");

    public Visibility SightVisibility => Shown(Sees);

    public string Thought => T("translation.model.thinks");

    public Visibility ThoughtVisibility => Shown(Thinks);

    public Visibility ChoiceVisibility => Shown(IsChosen);

    internal string Id { get; }

    internal bool IsChosen { get; }

    private bool Sees => _traits.Sees == true;

    private bool Thinks => _traits.Efforts is { Count: > 0 };

    /// <summary>What screen readers say.</summary>
    public override string ToString()
    {
        List<string> told = [Name];
        if (Sees) told.Add(Sight);
        if (Thinks) told.Add(Thought);
        return string.Join(", ", told);
    }

    internal static ModelLine Of(ModelChoice model, bool isChosen) =>
        new(model.Id, model.Name, model.Name == model.Id ? "" : model.Id, model.Traits, isChosen);

    /// <summary>For a name that the service has not told.</summary>
    internal static ModelLine Typed(string name) =>
        new(name, Texts.Of("translation.model.use", name), "", ModelTraits.Unknown, isChosen: false);

    private static Visibility Shown(bool isShown) => isShown ? Visibility.Visible : Visibility.Collapsed;
}
