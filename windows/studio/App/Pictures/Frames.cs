using Microsoft.UI.Xaml.Media;
using Screenshot.Studio.Desktop;

namespace Screenshot.Studio.Pictures;

/// <summary>Waits until what has been laid out is on the screen.</summary>
internal static class Frames
{
    /// <summary>Much longer than any frame takes. Sometimes XAML draws one and tells nobody.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromMilliseconds(400);

    /// <summary>XAML hands over a frame, and then the desktop shows it.</summary>
    public static async Task Next()
    {
        var done = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        CompositionTarget.Rendering += OnRendering;
        CompositionTarget.Rendered += OnRendered;
        await Task.WhenAny(done.Task, Task.Delay(s_patience));
        Stop();
        Win32.DwmFlush();

        // XAML only draws frames without changes while somebody listens to this.
        static void OnRendering(object? sender, object args)
        {
        }

        void OnRendered(object? sender, RenderedEventArgs args) => done.TrySetResult();

        void Stop()
        {
            CompositionTarget.Rendering -= OnRendering;
            CompositionTarget.Rendered -= OnRendered;
        }
    }

    /// <summary>Waits until nobody reads files any more, but not forever.</summary>
    public static async Task Quiet(int most)
    {
        for (var count = 0; count < most && PictureLoader.IsBusy; count++) await Next();
    }
}
