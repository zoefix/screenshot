using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.History;
using Screenshot.Studio.Keyboard;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Preferences;
using Screenshot.Studio.Wording;
using Windows.System;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.Editor;

/// <summary>What the keys and the buttons do, and what the user is told about it.</summary>
internal sealed partial class EditorWindow
{
    private const string Done = "\uE73E";

    private KeyboardPlace _place = KeyboardPlace.Tools;

    /// <summary>What has the keyboard now belongs to the look.</summary>
    private bool _isInLook;

    /// <summary>A finished image is on its way.</summary>
    private bool _isBusy;

    internal HistoryStatus Status => _status;

    private void ConnectActions()
    {
        _header.Wanted += command => Perform(command);
        _header.ZoomWanted += zoom => _model?.ZoomTo(zoom);
        _tools.Wanted += command => Perform(command);
        _options.Chosen += (option, choice) => _model?.Ask(EditorRequest.Choose(option, choice));
        _crop.RatioChosen += ratio => _model?.Ask(EditorRequest.Ratio(ratio));
        _crop.ResetWanted += () => _model?.Ask(EditorRequest.ResetCrop);
        _crop.Ended += applies => _model?.Ask(EditorRequest.EndCrop(applies));
        _notice.Closed += (_, _) => Fit(_root.ActualWidth);

        _root.PreviewKeyDown += OnKeyDown;
        _root.PreviewKeyUp += (_, args) =>
        {
            if (!_canvas.IsDrawing || !Input.IsModifier(args.Key)) return;
            args.Handled = true;
            _canvas.Reconsider();
        };
        // It comes here last, after the look has heard of it.
        _side.GotFocus += (_, _) => _isInLook = true;
        _root.GotFocus += (_, args) =>
        {
            _place = args.OriginalSource switch
            {
                EditorCanvas => KeyboardPlace.Canvas,
                TextBox => KeyboardPlace.Text,
                _ => _isInLook ? KeyboardPlace.Look : KeyboardPlace.Tools,
            };
            _isInLook = false;
            _canvas.Notice(args.OriginalSource);
        };
        // Whoever goes on with the image has seen enough of its look.
        _canvas.AddHandler(UIElement.PointerPressedEvent, new PointerEventHandler((_, _) =>
        {
            if (_isAbove && _isPeeking) ToggleLook();
        }), true);
    }

    // The keyboard

    private void OnKeyDown(object sender, KeyRoutedEventArgs args)
    {
        if (_model is null) return;
        if (_canvas.IsDrawing)
        {
            // Alt by itself would open a menu, and no other key means anything in the middle of a line.
            args.Handled = true;
            if (Input.IsModifier(args.Key)) _canvas.Reconsider();
            return;
        }
        var held = Input.Held();
        if ((held, args.Key) == (Modifiers.None, VirtualKey.F6))
        {
            args.Handled = true;
            StepOn();
            return;
        }
        // What is selected of the text comes before the image.
        if (_place is KeyboardPlace.Canvas or KeyboardPlace.Tools && _canvas.PressText(args.Key, held))
        {
            args.Handled = true;
            return;
        }
        if ((held, args.Key, _place) == (Modifiers.None, VirtualKey.Escape, KeyboardPlace.Look))
        {
            args.Handled = true;
            if (_isAbove && _isPeeking) ToggleLook();
            else _canvas.TakeKeyboard();
            return;
        }
        if (EditorKeys.Find((ushort)args.Key, held, _place) is not { } command) return;
        args.Handled = (args.KeyStatus.WasKeyDown && !EditorKeys.Repeats(command.Action)) || Perform(command);
    }

    /// <summary>From the image to the tools and back, as the key does in every program for Windows.</summary>
    private void StepOn()
    {
        _model?.EndTyping();
        if (_place != KeyboardPlace.Canvas || _tools.Visibility == Visibility.Collapsed) _canvas.TakeKeyboard();
        else _tools.TakeKeyboard();
    }

    /// <returns>False when there was nothing to do, so that the key may mean something else.</returns>
    internal bool Perform(EditorCommand command)
    {
        if (_model is not { } model) return false;
        switch (command.Action)
        {
            case EditorAction.Copy or EditorAction.Save or EditorAction.Share or EditorAction.Pin or EditorAction.Translate:
                // Nobody knows yet what is going to be left.
                if (!model.IsCropping) Order(model, command.Action);
                return true;
            case EditorAction.ShowLook:
                ToggleLook();
                return true;
            case EditorAction.Read:
                Light();
                return true;
            case EditorAction.Leave when _words is { Reader.IsLit: true } words:
                words.Reader.IsLit = false;
                return true;
            case EditorAction.Leave:
                if (!model.Perform(command)) _canvas.TakeKeyboard();
                return true;
        }
        if (!model.Perform(command)) return false;
        // Somebody who does not see the image hears which mark it is now.
        var isAboutAnother = command.Action is EditorAction.WalkOn or EditorAction.WalkBack or EditorAction.Place;
        if (isAboutAnother && model.State is { HasSelection: true, StyledTool: { } tool }) Speaker.Say(_canvas, T(MarkTools.Title(tool)));
        return true;
    }

    // Finished images

    private async void Order(EditorModel model, EditorAction action)
    {
        if (_isBusy) return;
        _isBusy = true;
        _status.Work(0, 1, null);
        var result = await Make(model, action switch
        {
            EditorAction.Copy => CaptureAction.Copy,
            EditorAction.Save => CaptureAction.Save,
            EditorAction.Pin => CaptureAction.Pin,
            EditorAction.Translate => CaptureAction.Translate,
            _ => CaptureAction.Export,
        });
        _isBusy = false;
        if (_isClosed) return;
        _status.Hide();
        if (result is null)
        {
            // The line at the top says why there is none, but not that nothing was translated.
            if (action == EditorAction.Translate) Complain(new HistoryFailure("editor.save.failed", "translate.editor.failed"));
            return;
        }
        if (result.Problem is { } problem) Complain(HistoryFailure.Of(problem));
        else if (action == EditorAction.Copy) _status.Tell(T("thumbnail.copied"), Done);
        else if (action == EditorAction.Save && result.Files is [var saved, ..])
        {
            _status.Tell(Texts.Of("editor.saved", HistoryWindow.FolderOf(saved)), Done, result.Files);
        }
        else if (action == EditorAction.Share && result.Files is [var file, ..]) Share(file);
        // Everybody sees by themselves that the image is in front of everything, or its translation.
    }

    /// <summary>Lets the other program make it, as soon as everything that was done is written.</summary>
    /// <returns>Null when that is not possible. Without what was covered last nobody may have the image.</returns>
    private async Task<JobResult?> Make(EditorModel model, CaptureAction action)
    {
        try
        {
            if (!await model.Keep()) return null;
            // What lies in front of everything is as sharp as it was.
            var scale = action is CaptureAction.Pin or CaptureAction.Translate ? 1 : model.Scale;
            return await _desk.Jobs.Run(new FromStudio.Use([_capture], action, scale));
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            return new JobResult([], "");
        }
    }

    private async void Share(string file)
    {
        try
        {
            await EditorShare.Show(Frame.Handle, file, Title);
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            if (!_isClosed) Complain(HistoryFailure.Of(""));
        }
    }

    /// <summary>A line above the image, which stays until somebody has read it. Screen readers read it out.</summary>
    internal void Complain(HistoryFailure failure)
    {
        var folder = _desk.Preferences.Get(Key.SaveFolder) is { Length: > 0 } own ? own : _desk.About.SaveFolder;
        _notice.IsOpen = false;
        (_notice.Title, _notice.Message) = (T(failure.Title), Texts.Of(failure.Note, HistoryWindow.NameOf(folder)));
        _notice.IsOpen = true;
        Fit(_root.ActualWidth);
    }

    /// <summary>There may be room on the disk by now.</summary>
    private async void Retry()
    {
        if (_model is { } model) await model.Retry();
    }
}
