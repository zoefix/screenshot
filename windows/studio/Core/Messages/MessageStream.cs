namespace Screenshot.Studio.Messages;

/// <summary>Takes the messages out of a stream, one on each line.</summary>
public static class MessageStream
{
    /// <summary>Reads until the stream ends, and waits where there is nothing yet.</summary>
    /// <param name="receive">Gets every message that makes sense.</param>
    /// <param name="reject">Gets the length of every line that does not.</param>
    /// <returns>False when a message never ends, after which nothing makes sense any more.</returns>
    public static bool Read(Stream stream, Action<ToStudio> receive, Action<long> reject)
    {
        using var line = new MemoryStream();
        var chunk = new byte[1 << 16];
        while (stream.Read(chunk) is > 0 and var count)
        {
            ReadOnlySpan<byte> rest = chunk.AsSpan(0, count);
            while (rest.IndexOf((byte)'\n') is >= 0 and var end)
            {
                line.Write(rest[..end]);
                rest = rest[(end + 1)..];
                Finish();
            }
            line.Write(rest);
            if (line.Length > MessageReader.Longest) return false;
        }
        return true;

        void Finish()
        {
            if (MessageReader.Read(line.GetBuffer().AsMemory(0, (int)line.Length)) is { } message) receive(message);
            else reject(line.Length);
            line.SetLength(0);
        }
    }
}
