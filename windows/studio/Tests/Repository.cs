using System.Reflection;

namespace Screenshot.Studio.Tests;

/// <summary>What the programs have agreed on lies next to their sources.</summary>
internal static class Repository
{
    public static string Folder { get; } =
        typeof(Repository).Assembly.GetCustomAttributes<AssemblyMetadataAttribute>().First(one => one.Key == "Repository").Value!;

    /// <summary>Git may have changed the ends of the lines.</summary>
    public static string Read(string file) => File.ReadAllText(Path.Combine(Folder, file)).ReplaceLineEndings("\n");
}
