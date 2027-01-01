using Xunit;

namespace Screenshot.Studio.Tests;

internal static class Check
{
    /// <summary>Compares two lists, whatever kinds of lists they are.</summary>
    public static void Same<T>(IEnumerable<T> expected, IEnumerable<T> actual) => Assert.Equal(expected.ToList(), actual.ToList());
}
