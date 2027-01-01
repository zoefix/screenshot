namespace Screenshot.Studio.Desktop;

/// <summary>Where people find files again that they have deleted.</summary>
internal static unsafe class RecycleBin
{
    private const uint Delete = 3;
    private const ushort Silent = 0x0004;
    private const ushort WithoutAsking = 0x0010;
    private const ushort CanBeUndone = 0x0040;
    private const ushort WithoutErrors = 0x0400;

    /// <summary>A memory card has no such place. There the user has to agree that the file is gone for good.</summary>
    private const ushort WarnsOfLoss = 0x4000;

    /// <summary>Puts a file there. If that does not work, or if the user does not want it, the file stays where it is.</summary>
    /// <param name="window">The one that a question would lie over.</param>
    public static Task Take(string file, nint window)
    {
        var done = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread = new Thread(() =>
        {
            Move(file, window);
            done.SetResult();
        });
        // A question needs a thread of this kind, and the window goes on meanwhile.
        thread.SetApartmentState(ApartmentState.STA);
        thread.IsBackground = true;
        thread.Start();
        return done.Task;
    }

    private static void Move(string file, nint window)
    {
        // It is a list, which ends with two zeros. One of them is there already.
        fixed (char* list = file + "\0")
        {
            var operation = new Win32.FileOperation
            {
                Window = window, Kind = Delete, From = list,
                Flags = Silent | WithoutAsking | CanBeUndone | WithoutErrors | WarnsOfLoss,
            };
            var result = Win32.SHFileOperation(&operation);
            if (result != 0) Trouble.Note($"a file does not go to the recycle bin, error {result:X}");
        }
    }
}
