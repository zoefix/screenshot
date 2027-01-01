using System.ComponentModel;
using System.Diagnostics;
using System.Text;
using Screenshot.Studio.Movies;

namespace Screenshot.Studio.Desktop;

/// <summary>
/// The program that records, beside the one that stays open. Nothing else knows the devices, and it makes other files of movies as well.
/// </summary>
internal sealed class RecorderProgram : IExportProgram
{
    /// <summary>It ends by itself as soon as nobody needs it, unless something is wrong with it.</summary>
    private static readonly TimeSpan s_patience = TimeSpan.FromSeconds(6);

    private readonly Process _process;

    private RecorderProgram(Process process) => _process = process;

    public Stream Requests => _process.StandardInput.BaseStream;

    public Stream Answers => _process.StandardOutput.BaseStream;

    /// <summary>Waits for requests from now on.</summary>
    /// <exception cref="MovieException">It is not there.</exception>
    public static RecorderProgram Start()
    {
        try
        {
            return new RecorderProgram(Run("--export"));
        }
        catch (Win32Exception error)
        {
            Trouble.Note(error);
            throw new MovieException(MovieProblem.Other);
        }
    }

    /// <summary>The microphones and cameras that are connected right now.</summary>
    public static async Task<RecordingDevices> Devices()
    {
        try
        {
            using var process = Run("--devices");
            process.StandardInput.Close();
            try
            {
                return await process.StandardOutput.ReadLineAsync().WaitAsync(s_patience) is { } line
                    ? RecordingDevices.Read(line)
                    : RecordingDevices.None;
            }
            catch (TimeoutException)
            {
                process.Kill();
                throw;
            }
        }
        // There is still the one that Windows prefers.
        catch (Exception error)
        {
            Trouble.Note(error);
            return RecordingDevices.None;
        }
    }

    public void Dispose()
    {
        try
        {
            // That tells it that nobody wants anything any more.
            _process.StandardInput.Close();
        }
        catch (IOException error)
        {
            Trouble.Note(error);
        }
        End();
    }

    private static Process Run(string purpose) => Process.Start(new ProcessStartInfo(AppPlaces.Recorder)
    {
        ArgumentList = { purpose }, UseShellExecute = false, CreateNoWindow = true,
        // Otherwise it would listen to what is meant for this program.
        RedirectStandardInput = true, RedirectStandardOutput = true, StandardOutputEncoding = Encoding.UTF8,
    })!;

    private async void End()
    {
        try
        {
            using (_process)
            {
                try
                {
                    await _process.WaitForExitAsync().WaitAsync(s_patience);
                }
                catch (TimeoutException)
                {
                    _process.Kill();
                }
            }
        }
        // It may have ended just now.
        catch (Exception error)
        {
            Trouble.Note(error);
        }
    }
}
