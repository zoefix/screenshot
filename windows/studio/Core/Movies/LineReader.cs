namespace Screenshot.Studio.Movies;

/// <summary>Takes lines out of a stream, and the bytes that come right behind some of them. Waits where there is nothing yet.</summary>
internal sealed class LineReader(Stream stream)
{
    /// <summary>In bytes. No line is longer.</summary>
    private const int Longest = 1 << 20;

    private readonly byte[] _buffer = new byte[1 << 16];
    private int _start;
    private int _end;

    /// <summary>The next line without its end. Null when there is none any more, or when it never ends.</summary>
    public byte[]? Line()
    {
        using var line = new MemoryStream();
        while (line.Length <= Longest)
        {
            var known = _buffer.AsSpan(_start, _end - _start);
            if (known.IndexOf((byte)'\n') is >= 0 and var length)
            {
                line.Write(known[..length]);
                _start += length + 1;
                return line.ToArray();
            }
            line.Write(known);
            if (!Fill()) return null;
        }
        return null;
    }

    /// <summary>Null when there are not so many.</summary>
    public byte[]? Bytes(int count)
    {
        var bytes = new byte[count];
        var known = Math.Min(_end - _start, count);
        _buffer.AsSpan(_start, known).CopyTo(bytes);
        _start += known;
        return stream.ReadAtLeast(bytes.AsSpan(known), count - known, throwOnEndOfStream: false) == count - known ? bytes : null;
    }

    private bool Fill()
    {
        (_start, _end) = (0, stream.Read(_buffer));
        return _end > 0;
    }
}
