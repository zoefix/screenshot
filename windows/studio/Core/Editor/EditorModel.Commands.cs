namespace Screenshot.Studio.Editor;

/// <summary>What the keys and the buttons do.</summary>
public sealed partial class EditorModel
{
    /// <returns>False when there was nothing to do, so that the key may mean something else.</returns>
    public bool Perform(EditorCommand command)
    {
        switch (command.Action)
        {
            case EditorAction.Fit: Fit(); return true;
            case EditorAction.Actual: ZoomTo(1); return true;
            case EditorAction.ZoomIn: ZoomTo(State.Zoom * EditorZoom.Step); return true;
            case EditorAction.ZoomOut: ZoomTo(State.Zoom / EditorZoom.Step); return true;
            case EditorAction.Leave: return Leave();
            default: return IsCropping ? PerformCropping(command) : PerformDrawing(command);
        }
    }

    /// <summary>One step back. That never closes the window, because nobody means that in the middle of something.</summary>
    private bool Leave()
    {
        if (IsPicking) TogglePicking();
        else if (IsCropping) Ask(EditorRequest.EndCrop(applies: false));
        else if (IsTyping) EndTyping();
        else if (State.HasSelection || State.Tool is not null) Ask(EditorRequest.Deselect);
        else return false;
        return true;
    }

    private bool PerformCropping(EditorCommand command)
    {
        switch (command.Action)
        {
            case EditorAction.Move: Ask(EditorRequest.Move(command.Dx, command.Dy)); return true;
            case EditorAction.Resize: Ask(EditorRequest.Resize(command.Dx, command.Dy)); return true;
            case EditorAction.Accept: Ask(EditorRequest.EndCrop(applies: true)); return true;
            default: return false;
        }
    }

    private bool PerformDrawing(EditorCommand command)
    {
        switch (command.Action)
        {
            case EditorAction.Undo when State.CanUndo: Ask(EditorRequest.Undo); return true;
            case EditorAction.Redo when State.CanRedo: Ask(EditorRequest.Redo); return true;
            case EditorAction.Delete when State.HasSelection: Ask(EditorRequest.Delete); return true;
            case EditorAction.Duplicate when State.HasSelection: Ask(EditorRequest.Duplicate); return true;
            case EditorAction.Move when State.HasSelection: Ask(EditorRequest.Move(command.Dx, command.Dy)); return true;
            case EditorAction.Resize when State.HasSelection: Ask(EditorRequest.Resize(command.Dx, command.Dy)); return true;
            case EditorAction.Place when State.HasSelection || State.Tool is not null: Ask(EditorRequest.Place); return true;
            case EditorAction.WalkOn: return Walk(isForward: true);
            case EditorAction.WalkBack: return Walk(isForward: false);
            case EditorAction.Tool when command.Tool is { } tool: Ask(EditorRequest.Tool(tool)); return true;
            case EditorAction.PickColor when CanPick: TogglePicking(); return true;
            case EditorAction.Crop: Ask(EditorRequest.BeginCrop); return true;
            case EditorAction.Rotate: Ask(EditorRequest.Rotate); return true;
            case EditorAction.Flip: Ask(EditorRequest.Flip); return true;
            default: return false;
        }
    }

    /// <summary>Behind the last mark the key leads out of the canvas, as everywhere else.</summary>
    private bool Walk(bool isForward)
    {
        var before = State.Selection;
        Ask(EditorRequest.Walk(isForward));
        return State.Selection != before;
    }
}
