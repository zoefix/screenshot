namespace Screenshot.Studio.Desktop;

/// <summary>Shows files where they are.</summary>
internal static unsafe class Explorer
{
    /// <summary>Opens the folder of files or folders, and selects them there. It shows those that are in the same one as the first.</summary>
    public static void Reveal(IReadOnlyList<string> paths)
    {
        if (paths.Count == 0 || Path.GetDirectoryName(paths[0]) is not { } parent) return;
        var folder = Win32.ILCreateFromPath(parent);
        var near = paths.Where(path => parent.Equals(Path.GetDirectoryName(path), StringComparison.OrdinalIgnoreCase));
        // What is not there any more has no list.
        nint[] lists = [.. near.Select(Win32.ILCreateFromPath).Where(list => list != 0)];
        try
        {
            if (folder == 0) return;
            nint[] items = [.. lists.Select(Win32.ILFindLastID)];
            fixed (nint* start = items)
            {
                var result = Win32.SHOpenFolderAndSelectItems(folder, (uint)items.Length, start, 0);
                if (result < 0) Trouble.Note($"the File Explorer does not open, error {result:X8}");
            }
        }
        finally
        {
            foreach (var list in lists) Win32.ILFree(list);
            if (folder != 0) Win32.ILFree(folder);
        }
    }
}
