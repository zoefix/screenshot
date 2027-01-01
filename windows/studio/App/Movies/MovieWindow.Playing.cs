using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Wording;

namespace Screenshot.Studio.Movies;

/// <summary>Opens the movie, plays it, and lets go of it when the window closes.</summary>
internal sealed partial class MovieWindow
{
    /// <summary>Most movies are open before anybody could see that there is something to wait for.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromMilliseconds(400);

    /// <summary>In seconds. Whoever plays it from so near to the end wants to see it from the beginning.</summary>
    private const double Near = 0.05;

    private bool _isPlayable;
    private bool _isPlaying;

    /// <summary>Everybody knows by now that only small pictures of the movie can be shown.</summary>
    private bool _hasToldSo;

    /// <summary>Windows does not know this kind of movie.</summary>
    private bool _isUnplayable;

    /// <summary>The playhead follows the movie, and not the other way around.</summary>
    private bool _isFollowing;
    private bool _isClosed;

    private void Connect()
    {
        ConnectActions();
        _model.Changed += OnChanged;
        _model.Moved += OnMoved;
        _player.Opened += OnOpened;
        _player.Failed += OnFailed;
        _player.Ended += () =>
        {
            if (_isPlaying) Finish();
        };
        Texts.Changed += Speak;
        _desk.Preferences.Changed += _model.Follow;
        _root.Loaded += (_, _) =>
        {
            TakeDensity();
            _root.XamlRoot.Changed += (_, _) => TakeDensity();
        };
        Closed += (_, _) =>
        {
            _isClosed = true;
            Pause();
            _model.Changed -= OnChanged;
            _model.Moved -= OnMoved;
            Texts.Changed -= Speak;
            _desk.Preferences.Changed -= _model.Follow;
            _pane?.Leave();
            _player.Dispose();
            _model.Close();
        };
    }

    /// <summary>Opens the movie that the model is about.</summary>
    /// <param name="replaced">The file that has taken the place of the movie, if there is one.</param>
    private async void Begin(string? replaced = null)
    {
        _isPlayable = _isUnplayable = _stage.ShowsStills = _hasToldSo = _unplayable.IsOpen = false;
        _nothing.Hide();
        WaitVisibly();
        var opening = replaced is null ? _model.Open() : _model.Reopen(replaced);
        _player.Open(_model.Movie);
        await opening;
    }

    private async void WaitVisibly()
    {
        await Task.Delay(s_patience);
        if (_model.Phase == MoviePhase.Loading && !_isClosed) _ring.Visibility = Visibility.Visible;
    }

    private void OnChanged()
    {
        if (_model.Phase != MoviePhase.Loading) _ring.Visibility = Visibility.Collapsed;
        // It plays without a graphics card as well, but what Windows has for that only shows black then.
        if (_model.About is { HasCard: false }) _stage.ShowsStills = true;
        // The cards at the side say what there is to choose, and nobody knows that before.
        var hasChanged = (_pane is not null) != (_model.Phase == MoviePhase.Ready);
        if (hasChanged) MakePane();
        if (_model.Phase == MoviePhase.Failed && _nothing.Visibility == Visibility.Collapsed)
        {
            ShowFailure();
            _nothing.First?.Focus(FocusState.Programmatic);
        }
        Show();
        if (hasChanged && _pane is not null) TakeKeyboard();
        TellSo();
        Hear();
        if (_isPlaying) _player.Play(_model.Choices.Speed);
    }

    private void OnMoved()
    {
        _controls.ShowTime();
        _stage.ShowTime();
        if (!_isFollowing) ShowPicture();
    }

    private void OnOpened(MovieFormat? format)
    {
        _isPlayable = true;
        if (format is { } known) _model.Recognize(known);
        Hear();
        ShowPicture();
    }

    /// <summary>
    /// Nothing here can play it. If the other program can open it nevertheless it is most likely HEVC, which Windows only knows with an
    /// extension from its store.
    /// </summary>
    private void OnFailed()
    {
        Pause();
        (_isPlayable, _isUnplayable, _stage.ShowsStills) = (false, true, true);
        _model.Recognize(MovieFormat.Hevc);
    }

    /// <summary>A file that nobody can open at all has a sign of its own.</summary>
    private void TellSo()
    {
        if (_hasToldSo || !_isUnplayable || _model.Phase != MoviePhase.Ready) return;
        _hasToldSo = _unplayable.IsOpen = true;
        Fit(_root.ActualWidth);
    }

    /// <summary>Another screen may have more or fewer pixels for each point.</summary>
    private void TakeDensity()
    {
        if (_isClosed || _root.XamlRoot is not { } root || root.RasterizationScale == _model.Density) return;
        _model.Density = root.RasterizationScale;
        Show();
    }

    // Playing

    private void Toggle()
    {
        if (_isPlaying)
        {
            Pause();
            return;
        }
        if (!_isPlayable || _model is not { Phase: MoviePhase.Ready, IsMaking: false, Cropping: null }) return;
        if (_model.Time < _model.Start || _model.Time >= _model.End - Near) _model.Go(_model.Start);
        _isPlaying = true;
        _player.Play(_model.Choices.Speed);
        _controls.ShowPlaying(true);
        CompositionTarget.Rendering += OnRendering;
    }

    private void Pause()
    {
        if (!_isPlaying) return;
        _isPlaying = false;
        CompositionTarget.Rendering -= OnRendering;
        _player.Pause();
        _controls.ShowPlaying(false);
    }

    private void OnRendering(object? sender, object args)
    {
        var time = _player.Time;
        if (time >= _model.End)
        {
            Finish();
            return;
        }
        _isFollowing = true;
        _model.Go(time);
        _isFollowing = false;
    }

    /// <summary>It has played until the end of the part that stays.</summary>
    private void Finish()
    {
        Pause();
        _model.Go(_model.End);
    }

    private void ShowPicture()
    {
        if (!_isPlayable) return;
        // At the very end there is no picture any more.
        _player.Go(Math.Min(_model.Time, Math.Max(_model.Seconds - _model.Step, 0)));
    }

    /// <summary>
    /// What is to be heard of the result, as far as that is possible before it is made: one sound, and not louder than it was recorded.
    /// </summary>
    private void Hear()
    {
        var sound = _model.Volumes.TakeWhile(volume => volume == 0).Count();
        var isSilent = sound == _model.Volumes.Count || _model.Choices.Format.IsAnimation();
        _player.Hear(isSilent ? null : sound, isSilent ? 0 : _model.Volumes[sound]);
    }

    // For the pictures that the program takes of itself

    /// <summary>As when the window has just opened.</summary>
    internal async void Reset()
    {
        using var busy = PictureLoader.Expect();
        _model.Cancel();
        while (_model.IsMaking) await Task.Delay(1);
        Pause();
        (_showsPane, _isPeeking, _notice.IsOpen) = (true, false, false);
        _ring.Visibility = Visibility.Collapsed;
        _status.Hide();
        Begin(_model.Movie);
    }

    /// <summary>Somebody has waited long enough to wonder.</summary>
    internal void ShowWaiting() => _ring.Visibility = Visibility.Visible;
}
