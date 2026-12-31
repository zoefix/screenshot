using System.Runtime.InteropServices;

// The core lies next to the program, and everything else belongs to Windows.
[assembly: DefaultDllImportSearchPaths(DllImportSearchPath.AssemblyDirectory | DllImportSearchPath.System32)]

namespace Screenshot.Studio.Painting;

/// <summary>The parts of core/include/screenshot_core.h that this program needs.</summary>
internal static unsafe partial class Native
{
    private const uint AbiVersion = 2;
    private const string Library = "screenshot_core";

    static Native()
    {
        var version = sc_abi_version();
        if (version != AbiVersion) throw new InvalidOperationException($"The core has interface {version} instead of {AbiVersion}.");
    }

    public static void Check(int status, string step)
    {
        if (status != 0) throw new InvalidOperationException($"{step} failed with status {status}.");
    }

    [LibraryImport(Library)]
    public static partial int sc_look_size(nuint contentWidth, nuint contentHeight, ScLook* look, nuint* width, nuint* height);

    [LibraryImport(Library)]
    public static partial int sc_look_render(ScImage* content, ScLook* look, ScImage* output);

    [LibraryImport(Library)]
    public static partial int sc_png_encode(ScImage* image, ScLook* look, ScPngOptions* options, ScBuffer* png);

    [LibraryImport(Library)]
    public static partial void sc_buffer_free(ScBuffer buffer);

    [LibraryImport(Library)]
    private static partial uint sc_abi_version();
}

/// <summary>8 bit BGRA, premultiplied, top row first. Both ScImage and ScImageMut, which only differ in who may write.</summary>
[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ScImage
{
    public byte* Data;
    public nuint Width;
    public nuint Height;
    public nuint Stride;
}

[StructLayout(LayoutKind.Sequential)]
internal struct ScColorStop
{
    public double Position;
    public byte Red;
    public byte Green;
    public byte Blue;
    public byte Alpha;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ScLook
{
    public double Scale;
    public double CornerRadius;
    public byte ContentIsShaped;
    public double ShadowSigma;
    public double ShadowOffsetY;
    public double ShadowOpacity;
    public double PaddingTop;
    public double PaddingLeft;
    public double PaddingBottom;
    public double PaddingRight;
    public ScColorStop* Stops;
    public nuint StopCount;
    public double GradientAngle;
    public ScImage Backdrop;
    public ScImage Stamp;
    public nuint StampLeft;
    public nuint StampTop;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ScPngOptions
{
    public byte* IccProfile;
    public nuint IccLength;
    public double PixelsPerPoint;
    public byte Effort;
}

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct ScBuffer
{
    public byte* Data;
    public nuint Length;
    public nuint Capacity;
}
