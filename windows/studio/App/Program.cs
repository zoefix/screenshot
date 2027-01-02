using System.Diagnostics;
using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Screenshot.Studio.Pictures;
using Screenshot.Studio.Resident;
using Screenshot.Studio.Shell;

namespace Screenshot.Studio;

internal static class Program
{
    private static int s_result;

    [STAThread]
    private static int Main(string[] arguments)
    {
        Computer.LimitLibraries();
        switch (Options.Parse(arguments))
        {
            case Options.Alone:
                return OpenThroughResident();
            case Options.Child:
                // Reading begins before everything else, because loading the windows takes longest.
                var link = new PipeLink();
                return Run(() => Serve(link), Trouble.Note);
            case Options.Pictures pictures:
                return Run(() => TakePictures(pictures), Fail);
            default:
                Console.Error.WriteLine(Options.Usage);
                return 2;
        }
    }

    /// <summary>Shows windows until nobody needs them any more.</summary>
    /// <param name="launched">Everything is ready for the first one.</param>
    private static int Run(Action launched, Action<Exception> fail)
    {
        WinRT.ComWrappersSupport.InitializeComWrappers();
        Application.Start(parameters =>
        {
            var context = new DispatcherQueueSynchronizationContext(DispatcherQueue.GetForCurrentThread());
            SynchronizationContext.SetSynchronizationContext(context);
            _ = new App(launched, fail);
        });
        return s_result;
    }

    /// <summary>The settings belong to the program that stays open, so only that one can show them.</summary>
    private static int OpenThroughResident()
    {
        var program = Path.GetFullPath(Path.Combine(AppContext.BaseDirectory, "..", "Screenshot.exe"));
        try
        {
            Process.Start(new ProcessStartInfo(program) { ArgumentList = { "--settings" }, UseShellExecute = false })?.Dispose();
            return 0;
        }
        catch (System.ComponentModel.Win32Exception error)
        {
            Trouble.Note(error);
            Computer.Alert("studio.alone", "studio.alone.note");
            return 1;
        }
    }

    // With the program that stays open

    private static async void Serve(PipeLink link)
    {
        Shield.Watch();
        var desk = new Desk(link);
        var keeper = new WindowKeeper(desk);
        var isFinished = false;
        var shown = 0u;
        keeper.Idle += Leave;
        await link.Deliver(Receive);
        Finish();

        void Receive(ToStudio message)
        {
            try
            {
                switch (message)
                {
                    // The other program notices that this one has not counted it.
                    case ToStudio.Show when isFinished:
                        break;
                    case ToStudio.Show show:
                        shown++;
                        keeper.Show(show);
                        break;
                    case ToStudio.Close:
                        Finish();
                        break;
                    default:
                        desk.Receive(message);
                        break;
                }
            }
            // Whatever goes wrong with one message, the next one still counts.
            catch (Exception error)
            {
                Trouble.Note(error);
            }
        }

        // Until the program is gone, the next one can already show what somebody wants to see.
        void Leave()
        {
            if (!isFinished) desk.Send(new FromStudio.Leaving(shown));
            Finish();
        }

        void Finish()
        {
            if (isFinished) return;
            isFinished = true;
            desk.Preferences.Flush();
            // From here on nobody hears what the windows say, such as that the guide was closed.
            link.Finish();
            keeper.CloseAll();
            Application.Current.Exit();
        }
    }

    // Without it

    private static async void TakePictures(Options.Pictures options)
    {
        try
        {
            s_result = await new Photographer(options.Folder, options.Only).TakeAll() ? 0 : 1;
            Application.Current.Exit();
        }
        catch (Exception error)
        {
            Fail(error);
        }
    }

    /// <summary>A picture may show less than it should then.</summary>
    private static void Fail(Exception error)
    {
        Trouble.Note(error);
        s_result = 1;
        Application.Current.Exit();
    }
}
