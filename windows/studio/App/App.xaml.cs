using Microsoft.UI.Xaml;
using Screenshot.Studio.Desktop;

namespace Screenshot.Studio;

public sealed partial class App : Application
{
    private readonly Action _launched;

    /// <param name="launched">Everything is ready for the first window.</param>
    /// <param name="fail">Gets what nobody has taken care of. The program goes on.</param>
    internal App(Action launched, Action<Exception> fail)
    {
        _launched = launched;
        // It lives as long as somebody needs it, not as long as there are windows.
        DispatcherShutdownMode = DispatcherShutdownMode.OnExplicitShutdown;
        UnhandledException += (_, args) =>
        {
            args.Handled = true;
            fail(args.Exception);
        };
        // Says which one it is that is missing.
        DebugSettings.IsXamlResourceReferenceTracingEnabled = true;
        DebugSettings.XamlResourceReferenceFailed += (_, args) => Trouble.Note(args.Message);
        InitializeComponent();
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args) => _launched();
}
