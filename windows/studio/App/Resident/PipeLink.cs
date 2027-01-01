using System.Collections.Concurrent;
using System.Threading.Channels;
using Screenshot.Studio.Desktop;
using Screenshot.Studio.Messages;

namespace Screenshot.Studio.Resident;

/// <summary>
/// Talks to the program that has started this one, over the standard input and output. Reading begins at once, while the first window is
/// still being prepared.
/// </summary>
internal sealed class PipeLink : ILink
{
    private static readonly TimeSpan s_patience = TimeSpan.FromSeconds(1);

    private readonly Channel<ToStudio> _inbox = Channel.CreateUnbounded<ToStudio>(new() { SingleReader = true, SingleWriter = true });
    private readonly BlockingCollection<byte[]> _outbox = [];
    private readonly Thread _writer;

    public PipeLink()
    {
        _writer = new Thread(Write) { IsBackground = true, Name = "writer" };
        _writer.Start();
        new Thread(Read) { IsBackground = true, Name = "reader" }.Start();
    }

    /// <summary>Whoever does not listen must not keep a window waiting, so another thread writes.</summary>
    public void Send(FromStudio message)
    {
        if (!_outbox.IsAddingCompleted) _outbox.Add(MessageWriter.Write(message));
    }

    /// <summary>Hands on the messages one after the other, on the thread that calls this, until the other side ends.</summary>
    public async Task Deliver(Action<ToStudio> receive)
    {
        await foreach (var message in _inbox.Reader.ReadAllAsync()) receive(message);
    }

    /// <summary>Waits until everything is written.</summary>
    public void Finish()
    {
        _outbox.CompleteAdding();
        _writer.Join(s_patience);
    }

    private void Read()
    {
        try
        {
            using var input = Console.OpenStandardInput();
            var isWhole = MessageStream.Read(
                input, message => _inbox.Writer.TryWrite(message), length => Trouble.Note($"a message of {length} bytes makes no sense"));
            if (!isWhole) Trouble.Note("a message never ends");
        }
        catch (IOException error)
        {
            Trouble.Note(error);
        }
        // There is nobody left to work for.
        _inbox.Writer.Complete();
    }

    private void Write()
    {
        try
        {
            using var output = Console.OpenStandardOutput();
            foreach (var line in _outbox.GetConsumingEnumerable())
            {
                output.Write(line);
                output.Flush();
            }
        }
        catch (IOException error)
        {
            Trouble.Note(error);
        }
    }
}
