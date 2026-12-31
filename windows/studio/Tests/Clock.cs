namespace Screenshot.Studio.Tests;

/// <summary>Time that only goes on when a test wants it to.</summary>
internal sealed class Clock : TimeProvider
{
    private long _now = 1;

    public override long TimestampFrequency => TimeSpan.TicksPerSecond;

    public override long GetTimestamp() => _now;

    public void Wait(int milliseconds) => _now += TimeSpan.FromMilliseconds(milliseconds).Ticks;
}
