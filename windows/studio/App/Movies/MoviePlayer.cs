using System.Diagnostics;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Desktop;
using Windows.Media.Core;
using Windows.Media.Playback;
using Windows.Storage;

namespace Screenshot.Studio.Movies;

/// <summary>Plays with what Windows has for that. It tells everything on threads of its own.</summary>
internal sealed partial class MoviePlayer : IMoviePlayer
{
    /// <summary>Nobody waits longer than that for a picture before asking for the next one.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromMilliseconds(500);

    private readonly DispatcherQueue _queue = DispatcherQueue.GetForCurrentThread();
    private readonly MediaPlayerElement _element = new()
    {
        AreTransportControlsEnabled = false, Stretch = Stretch.Fill, IsTabStop = false, IsHitTestVisible = false,
    };

    private MediaPlayer? _player;
    private MediaSource? _source;
    private MediaPlaybackItem? _item;

    /// <summary>Goes up whenever a movie is opened or let go. What is said for an older number is about something that is over.</summary>
    private int _turn;

    /// <summary>When it was asked for the picture that is on its way, and where that is.</summary>
    private (long Moment, double Second)? _asked;

    /// <summary>Where somebody wants to go as soon as that is there.</summary>
    private double? _wanted;

    public event Action<MovieFormat?>? Opened;

    public event Action? Failed;

    public event Action? Ended;

    public FrameworkElement Surface => _element;

    /// <summary>It is there already for everybody else, although the picture may still be on its way.</summary>
    public double Time => _wanted ?? Asked ?? _player?.PlaybackSession.Position.TotalSeconds ?? 0;

    private double? Asked => _asked is { } asked && Stopwatch.GetElapsedTime(asked.Moment) < s_patience ? asked.Second : null;

    public async void Open(string movie)
    {
        Close();
        var turn = _turn;
        try
        {
            var file = await StorageFile.GetFileFromPathAsync(movie);
            if (turn != _turn) return;
            _player = new MediaPlayer { AutoPlay = false };
            // The keys that pause music belong to the music.
            _player.CommandManager.IsEnabled = false;
            _player.MediaOpened += (_, _) => Later(turn, Begin);
            _player.MediaFailed += (_, args) =>
            {
                var error = args.Error;
                Later(turn, () =>
                {
                    Trouble.Note($"the movie cannot be played: {error}");
                    Failed?.Invoke();
                });
            };
            _player.MediaEnded += (_, _) => Later(turn, () => Ended?.Invoke());
            _player.PlaybackSession.SeekCompleted += (_, _) => Later(turn, GoOn);
            _source = MediaSource.CreateFromStorageFile(file);
            _item = new MediaPlaybackItem(_source);
            _player.Source = _item;
            _element.SetMediaPlayer(_player);
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            if (turn == _turn) Failed?.Invoke();
        }
    }

    public void Close()
    {
        _turn++;
        (_asked, _wanted) = (null, null);
        // In this order, or the element would still show something that is gone.
        if (_player is not null) _element.SetMediaPlayer(null);
        _player?.Dispose();
        _source?.Dispose();
        (_player, _item, _source) = (null, null, null);
    }

    public void Dispose() => Close();

    public void Play(double speed)
    {
        if (_player is null) return;
        _player.PlaybackSession.PlaybackRate = speed;
        _player.Play();
    }

    public void Pause() => _player?.Pause();

    public void Go(double second)
    {
        _wanted = second;
        // Somebody who drags asks for far more pictures than anybody can decode, so only the newest one counts.
        if (Asked is null) GoOn();
    }

    public void Hear(int? sound, double volume)
    {
        if (_player is null || _item is null) return;
        (_player.IsMuted, _player.Volume) = (sound is null, Math.Clamp(volume, 0, 1));
        if (sound is { } index && index < _item.AudioTracks.Count && _item.AudioTracks.SelectedIndex != index)
        {
            _item.AudioTracks.SelectedIndex = index;
        }
    }

    private void Begin()
    {
        // Without the right decoder there may still be a sound.
        if (_player is not { PlaybackSession.NaturalVideoHeight: > 0 } || _item is not { VideoTracks: [var track, ..] })
        {
            Failed?.Invoke();
            return;
        }
        Opened?.Invoke(track.GetEncodingProperties().Subtype.ToUpperInvariant() switch
        {
            "HEVC" or "HVC1" or "HEV1" => MovieFormat.Hevc,
            "H264" or "AVC1" => MovieFormat.H264,
            _ => null,
        });
    }

    /// <summary>The picture is there that was asked for last.</summary>
    private void GoOn()
    {
        _asked = null;
        if (_player is null || _wanted is not { } second) return;
        (_asked, _wanted) = ((Stopwatch.GetTimestamp(), second), null);
        _player.PlaybackSession.Position = TimeSpan.FromSeconds(second);
    }

    private void Later(int turn, Action work) => _queue.TryEnqueue(() =>
    {
        if (turn == _turn) work();
    });
}
