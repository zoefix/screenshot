using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Wording;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Movies;

/// <summary>What the keys and the buttons do, and what the user is told about it.</summary>
internal sealed partial class MovieWindow
{
    private const string Done = "\uE73E";

    /// <summary>What has the keyboard now belongs to the cards at the side.</summary>
    private bool _isInPane;
    private bool _wasInPane;

    private void ConnectActions()
    {
        _header.Wanted += action => Perform(action);
        _controls.Wanted += action => Perform(action);
        _controls.Touched += Pause;
        _stage.Pressed += Toggle;
        _stage.CropEnded += EndCropping;
        _crop.RatioChosen += ratio => _model.Cropping?.Choose(ratio);
        _crop.ResetWanted += () => _model.Cropping?.Reset();
        _crop.Ended += EndCropping;
        _progress.Stopped += _model.Cancel;
        foreach (var line in new[] { _unplayable, _notice }) line.Closed += (_, _) => Fit(_root.ActualWidth);

        _root.KeyDown += OnKeyDown;
        // It comes here last, after the side has heard of it.
        _side.GotFocus += (_, _) => _wasInPane = true;
        _root.GotFocus += (_, _) => (_isInPane, _wasInPane) = (_wasInPane, false);
        // Whoever goes on with the movie has seen enough of the side.
        _desktop.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler((_, _) =>
        {
            if (_isAbove && _isPeeking) TogglePane();
        }), true);
    }

    // Nobody has walked there, so there is no frame around it.
    private void TakeKeyboard()
    {
        _controls.UpdateLayout();
        _controls.Bar.TakeKeyboard();
    }

    // The keyboard

    private void OnKeyDown(object sender, KeyRoutedEventArgs args)
    {
        // Lists, sliders and buttons have taken what they need already.
        if (args.Handled) return;
        var held = Input.Held();
        if ((held, args.Key) == (Modifiers.None, VirtualKey.F6))
        {
            args.Handled = true;
            StepOn();
            return;
        }
        var isInPane = _isInPane || args.OriginalSource is TextBox;
        if (MovieKeys.Find((ushort)args.Key, held, isInPane) is not { } action) return;
        args.Handled = (args.KeyStatus.WasKeyDown && !MovieKeys.Repeats(action)) || Perform(action);
    }

    /// <summary>From the movie to what becomes of it and back, as the key does in every program for Windows.</summary>
    private void StepOn()
    {
        if (!_isInPane && _side.Visibility == Visibility.Collapsed) TogglePane();
        if (_isInPane || _pane is null || FocusManager.FindFirstFocusableElement(_pane) is not Control first) TakeKeyboard();
        else first.Focus(FocusState.Keyboard);
    }

    /// <returns>False when there was nothing to do, so that the key may mean something else.</returns>
    internal bool Perform(MovieAction action)
    {
        if (action == MovieAction.Leave) return Leave();
        if (_model is not { Phase: MoviePhase.Ready, IsMaking: false }) return false;
        var isCropping = _model.Cropping is not null;
        switch (action)
        {
            case MovieAction.Crop when isCropping:
                EndCropping(applies: false);
                break;
            case MovieAction.Crop:
                Pause();
                _model.BeginCropping();
                break;
            case MovieAction.ShowPane:
                TogglePane();
                break;
            // Nobody knows yet what is going to be left.
            case var _ when isCropping:
                return false;
            case MovieAction.Play:
                Toggle();
                break;
            case MovieAction.StepBack or MovieAction.StepOn:
                Pause();
                _model.Go(_model.Time + (action == MovieAction.StepOn ? _model.Step : -_model.Step));
                break;
            case MovieAction.SetStart:
                Pause();
                _model.SetStart(_model.Time);
                break;
            case MovieAction.SetEnd:
                Pause();
                _model.SetEnd(_model.Time);
                break;
            case MovieAction.Save:
                Make(replaces: false);
                break;
            case MovieAction.Replace when !_model.IsUnchanged && _model.Choices.Format.IsMovie():
                Make(replaces: true);
                break;
            default:
                return false;
        }
        return true;
    }

    /// <summary>Out of whatever is in the way.</summary>
    private bool Leave()
    {
        if (_model.IsMaking) _model.Cancel();
        else if (_model.Cropping is not null) EndCropping(applies: false);
        else if (_isAbove && _isPeeking) TogglePane();
        else if (_isInPane) TakeKeyboard();
        else return false;
        return true;
    }

    private void EndCropping(bool applies)
    {
        _model.EndCropping(applies);
        TakeKeyboard();
    }

    // Making something of it

    private async void Make(bool replaces)
    {
        Pause();
        _notice.IsOpen = false;
        var (movie, isUnchanged) = (_model.Movie, _model.IsUnchanged);
        try
        {
            var file = await _model.Make(replaces ? Discard : null);
            // Even if the window is closed by now, somebody may want to have it on the clipboard.
            if (file is not null && !isUnchanged) _desk.Send(new FromStudio.Made(file));
            if (_isClosed) return;
            // The movie may have stayed after all, and then it goes on with that.
            if (replaces && file is not null && (file == movie || !File.Exists(movie))) Begin(file);
            else GoOn();
            if (file is not null) _status.Tell(Texts.Of("editor.saved", HistoryWindow.FolderOf(file)), Done, [file]);
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            if (_isClosed) return;
            GoOn();
            Complain(error);
        }
        TakeKeyboard();

        // It had to let go of a movie that is still there.
        void GoOn()
        {
            if (!_isPlayable && !_stage.ShowsStills) _player.Open(movie);
        }
    }

    /// <summary>Makes room for the result. Nobody may read the movie any more by then.</summary>
    private async Task Discard(string movie)
    {
        _isPlayable = false;
        _player.Close();
        if (await MovieFiles.IsFree(movie)) await RecycleBin.Take(movie, Frame.Handle);
    }

    /// <summary>A line above the movie, which stays until somebody has read it. Screen readers read it out.</summary>
    internal void Complain(Exception error)
    {
        var why = error switch
        {
            MovieException { Smallest: not null } => "movie.failed.tooLarge",
            MovieException { Problem: MovieProblem.DiskFull } => "movie.failed.space",
            _ => "movie.failed.export.note",
        };
        (_notice.Title, _notice.Message, _notice.IsOpen) = (T("movie.failed.export"), T(why), true);
        Fit(_root.ActualWidth);
    }
}
