using Windows.ApplicationModel.DataTransfer;
using Windows.Storage;
using Windows.Storage.Streams;

namespace Screenshot.Studio.Editor;

/// <summary>Hands a finished image to the window of Windows in which people choose whom or what it is for.</summary>
internal static class EditorShare
{
    /// <param name="window">The one that it lies over.</param>
    /// <param name="file">Stays there, because whoever gets it may read it much later. The other program tidies up after a day.</param>
    public static async Task Show(nint window, string file, string name)
    {
        var image = await StorageFile.GetFileFromPathAsync(file);
        var manager = DataTransferManagerInterop.GetForWindow(window);
        manager.DataRequested += OnRequested;
        DataTransferManagerInterop.ShowShareUIForWindow(window);

        void OnRequested(DataTransferManager sender, DataRequestedEventArgs args)
        {
            // The next time it is about another image.
            sender.DataRequested -= OnRequested;
            List<IStorageItem> items = [image];
            args.Request.Data.Properties.Title = name;
            args.Request.Data.SetStorageItems(items);
            args.Request.Data.SetBitmap(RandomAccessStreamReference.CreateFromFile(image));
        }
    }
}
