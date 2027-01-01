using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Screenshot.Studio.Controls;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;
using Windows.ApplicationModel.DataTransfer;
using Windows.Foundation;
using Windows.Graphics.Imaging;
using Windows.Storage;
using static Screenshot.Studio.Controls.Parts;

namespace Screenshot.Studio.History;

/// <summary>Captures leave for other programs, and pictures come from there.</summary>
internal sealed partial class HistoryWindow
{
    /// <summary>Of the picture under the pointer, in points.</summary>
    private const double DraggedSide = 200;

    /// <summary>Each of them opens a window.</summary>
    private const int MostAtOnce = 10;

    /// <summary>What Windows can read, as far as it has the parts for it.</summary>
    private static readonly string[] s_kinds =
        [".png", ".jpg", ".jpeg", ".webp", ".heic", ".heif", ".avif", ".bmp", ".gif", ".tif", ".tiff", ".jxr"];

    /// <summary>What is on its way to another program. What is dragged over the window then is its own.</summary>
    private IReadOnlyList<string>? _dragged;
    private SoftwareBitmap? _dragPicture;

    private void ConnectDragging()
    {
        _grid.DragBegun += (args, cell) => Lend(args, [.. _model.Selected], cell.Entry);
        _grid.DragEnded += TakeBack;
        _viewer.DragBegun += args => Lend(args, Targets, _viewer.Entry);
        _viewer.DragEnded += TakeBack;
        _root.AllowDrop = true;
        _root.DragEnter += OnDragOver;
        _root.DragOver += OnDragOver;
        _root.DragLeave += (_, _) => _target.Visibility = Visibility.Collapsed;
        _root.Drop += OnDrop;
    }

    // Out of the window

    /// <summary>They have to be files before the drag begins, because hardly any program takes the promise of one.</summary>
    /// <param name="first">The one under the pointer.</param>
    private async void Lend(DragStartingEventArgs args, IReadOnlyList<CaptureEntry> entries, CaptureEntry? first)
    {
        if (first is null || !HistoryAction.Copy.Takes(entries.Count))
        {
            args.Cancel = true;
            return;
        }
        var deferral = args.GetDeferral();
        _dragged = [];
        try
        {
            args.AllowedOperations = DataPackageOperation.Copy;
            args.Data.RequestedOperation = DataPackageOperation.Copy;
            await ShowDragged(args, first);
            List<string> files = [];
            List<IStorageItem> items = [];
            foreach (var entry in entries)
            {
                if (await _finished.Get(entry.Id, _model.VersionOf(entry.Id)) is not { } file) continue;
                files.Add(file);
                items.Add(await StorageFile.GetFileFromPathAsync(file));
            }
            if (items.Count > 0) args.Data.SetStorageItems(items);
            else args.Cancel = true;
            _dragged = files;
        }
        catch (Exception error)
        {
            Trouble.Note(error);
            args.Cancel = true;
        }
        finally
        {
            // Nobody hears about the end of a drag that has never begun.
            if (args.Cancel) TakeBack(DataPackageOperation.None);
            deferral.Complete();
        }
    }

    /// <summary>Only the picture, without the name and everything else around it.</summary>
    private async Task ShowDragged(DragStartingEventArgs args, CaptureEntry entry)
    {
        var store = _desk.Captures;
        var files = await Task.Run(() => store.Files(entry.Id));
        if ((files?.Preview ?? files?.Image) is not { } file) return;
        var side = DraggedSide * (_root.XamlRoot?.RasterizationScale ?? 1);
        _dragPicture = await PictureLoader.LoadCapture(
            file, (width, height) => side / Math.Max(width, height), CancellationToken.None, CaptureThumbnails.Tallest);
        if (_dragPicture is null) return;
        var middle = new Point(_dragPicture.PixelWidth / 2.0, _dragPicture.PixelHeight / 2.0);
        args.DragUI.SetContentFromSoftwareBitmap(_dragPicture, middle);
    }

    private void TakeBack(DataPackageOperation result)
    {
        // Another program has the files now, or will read them in a moment.
        if (result != DataPackageOperation.None && _dragged is not null) _finished.GiveAway(_dragged);
        _dragged = null;
        _dragPicture?.Dispose();
        _dragPicture = null;
    }

    // Into the window

    private Border Target()
    {
        var line = Words(T("history.drop"), "StrongStyle");
        line.VerticalAlignment = VerticalAlignment.Center;
        return new Border
        {
            Style = Look("FloatingStyle"), Padding = new Thickness(18, 12, 18, 12), Child = Row(10, Sign("\uE8B9"), line),
            HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center,
        };
    }

    internal void ShowTarget() => _target.Visibility = Visibility.Visible;

    private void OnDragOver(object sender, DragEventArgs args)
    {
        if (_dragged is not null || !args.DataView.Contains(StandardDataFormats.StorageItems)) return;
        args.AcceptedOperation = DataPackageOperation.Copy;
        args.DragUIOverride.Caption = T("history.drop");
        args.Handled = true;
        ShowTarget();
    }

    private async void OnDrop(object sender, DragEventArgs args)
    {
        _target.Visibility = Visibility.Collapsed;
        if (_dragged is not null || !args.DataView.Contains(StandardDataFormats.StorageItems)) return;
        args.Handled = true;
        var deferral = args.GetDeferral();
        try
        {
            var items = await args.DataView.GetStorageItemsAsync();
            // Something from the inside of another program may have no file.
            string[] files = [.. items.Select(item => item.Path).Where(IsPicture).Take(MostAtOnce)];
            if (files.Length > 0) _desk.Send(new FromStudio.Import(files));
            else Complain(HistoryFailure.Of("open.failed"));
        }
        catch (Exception error)
        {
            Trouble.Note(error);
        }
        finally
        {
            deferral.Complete();
        }
    }

    /// <summary>The other program finds out whether it really is one.</summary>
    private static bool IsPicture(string path) =>
        s_kinds.Contains(Path.GetExtension(path), StringComparer.OrdinalIgnoreCase) && File.Exists(path);

    private void OnImportFailed(string problem) => Complain(HistoryFailure.Of(problem));
}
