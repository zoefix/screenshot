namespace Screenshot.Studio.Editor;

/// <summary>Works on one capture. Belongs to the thread that uses it, except for <see cref="Finish"/>.</summary>
public interface IEditorEngine
{
    /// <summary>Does something, and tells how everything is afterwards.</summary>
    EditorState Ask(EditorRequest request);

    /// <summary>How the tools were used last, for the settings.</summary>
    string Styles();

    /// <summary>Waits until everything is written. Any thread may do that.</summary>
    /// <returns>False when it could not be written.</returns>
    bool Finish();
}
