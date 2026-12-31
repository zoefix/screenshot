// The build compiles this by itself (Texts.targets), without any package. So it does without what is new in .NET.

using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;
using System.Text.RegularExpressions;
using Microsoft.Build.Framework;
using Microsoft.Build.Utilities;

/// <summary>
/// Makes one file of all texts: { "zh-Hant": { key: text }, … }. Fails when a language lacks a text, or when the languages do not
/// fill in the same values.
/// </summary>
public class MergeTexts : Task
{
    private static readonly string[] Languages = { "zh-Hant", "zh-Hans", "en", "ja" };

    /// <summary>What to show instead of a text that nobody has translated yet.</summary>
    private static readonly Dictionary<string, string> StandIns =
        new Dictionary<string, string> { { "zh-Hans", "zh-Hant" }, { "ja", "en" } };

    private static readonly Regex Placeholder = new Regex(@"%(?:([1-9])\$)?([@d])|%%|%");
    private static readonly Regex Token = new Regex(@"\{[a-z]+\}");

    private readonly SortedDictionary<string, Entry> entries = new SortedDictionary<string, Entry>(StringComparer.Ordinal);

    [Required]
    public ITaskItem[] Shared { get; set; }

    [Required]
    public ITaskItem[] Windows { get; set; }

    public bool AllowMissing { get; set; }

    [Required]
    public string Output { get; set; }

    public override bool Execute()
    {
        foreach (ITaskItem file in Shared) Load(file.GetMetadata("FullPath"), false);
        foreach (ITaskItem file in Windows) Load(file.GetMetadata("FullPath"), true);
        foreach (KeyValuePair<string, Entry> entry in entries) Check(entry.Key, entry.Value);
        if (Log.HasLoggedErrors) return false;
        Write();
        Log.LogMessage(MessageImportance.Normal, entries.Count + " texts in " + Languages.Length + " languages");
        return true;
    }

    private void Load(string file, bool isWindows)
    {
        var reader = new Reader(File.ReadAllText(file, Encoding.UTF8));
        try
        {
            reader.Members(key =>
            {
                var entry = new Entry { File = file, Line = reader.Line, IsWindows = isWindows };
                reader.Members(language =>
                {
                    if (entry.Texts.ContainsKey(language)) Problem(file, reader.Line, key + " has two texts for " + language);
                    entry.Texts[language] = reader.Text();
                });
                Add(key, entry);
            });
            reader.End();
        }
        catch (FormatException error)
        {
            Problem(file, reader.Line, error.Message);
        }
    }

    private void Add(string key, Entry entry)
    {
        Entry known;
        // Two programs for Windows may say the same, but not something different.
        if (entries.TryGetValue(key, out known) && known.IsWindows == entry.IsWindows && !(entry.IsWindows && known.IsSame(entry)))
        {
            Problem(entry.File, entry.Line, key + " is already in " + Path.GetFileName(known.File));
            return;
        }
        entries[key] = entry;
    }

    private void Check(string key, Entry entry)
    {
        foreach (KeyValuePair<string, string> text in entry.Texts)
        {
            if (!Languages.Contains(text.Key)) Problem(entry.File, entry.Line, key + " has the unknown language " + text.Key);
            if (text.Value.Trim().Length == 0) Problem(entry.File, entry.Line, key + " is empty in " + text.Key);
        }
        string[] missing = Languages.Where(language => !entry.Texts.ContainsKey(language)).ToArray();
        foreach (string language in missing)
        {
            string other;
            if (AllowMissing && StandIns.TryGetValue(language, out other) && entry.Texts.ContainsKey(other))
            {
                entry.Texts[language] = entry.Texts[other];
            }
            else
            {
                Problem(entry.File, entry.Line, key + " has no text for " + language);
            }
        }
        string english;
        if (!entry.Texts.TryGetValue("en", out english)) return;
        foreach (KeyValuePair<string, string> text in entry.Texts)
        {
            string where = " in " + text.Key + " than in en";
            if (Values(text.Value) != Values(english)) Problem(entry.File, entry.Line, key + " takes other values" + where);
            if (Tokens(text.Value) != Tokens(english)) Problem(entry.File, entry.Line, key + " has other {tokens}" + where);
        }
    }

    /// <summary>The position and the type of every value that a text takes.</summary>
    private static string Values(string text)
    {
        int count = 0;
        IEnumerable<string> values = Placeholder.Matches(text).Cast<Match>().Where(match => match.Groups[2].Success)
            .Select(match => (match.Groups[1].Success ? match.Groups[1].Value : (++count).ToString()) + match.Groups[2].Value);
        return string.Join(" ", values.OrderBy(value => value, StringComparer.Ordinal).ToArray());
    }

    private static string Tokens(string text)
    {
        IEnumerable<string> tokens = Token.Matches(text).Cast<Match>().Select(match => match.Value).Distinct();
        return string.Join(" ", tokens.OrderBy(token => token, StringComparer.Ordinal).ToArray());
    }

    private void Problem(string file, int line, string what)
    {
        Log.LogError(null, "TEXT", null, file, line, 0, 0, 0, what);
    }

    private void Write()
    {
        var json = new StringBuilder("{");
        foreach (string language in Languages)
        {
            if (json.Length > 1) json.Append(',');
            Quote(json, language);
            json.Append(":{");
            bool isFirst = true;
            foreach (KeyValuePair<string, Entry> entry in entries)
            {
                if (!isFirst) json.Append(',');
                isFirst = false;
                json.Append('\n');
                Quote(json, entry.Key);
                json.Append(':');
                Quote(json, entry.Value.Texts[language]);
            }
            json.Append("\n}");
        }
        json.Append("}\n");
        Directory.CreateDirectory(Path.GetDirectoryName(Path.GetFullPath(Output)));
        File.WriteAllText(Output, json.ToString(), new UTF8Encoding(false));
    }

    private static void Quote(StringBuilder json, string text)
    {
        json.Append('"');
        foreach (char letter in text)
        {
            if (letter == '"' || letter == '\\') json.Append('\\').Append(letter);
            else if (letter < ' ') json.Append("\\u").Append(((int)letter).ToString("x4"));
            else json.Append(letter);
        }
        json.Append('"');
    }

    private sealed class Entry
    {
        public readonly Dictionary<string, string> Texts = new Dictionary<string, string>();
        public string File;
        public int Line;
        public bool IsWindows;

        public bool IsSame(Entry other)
        {
            return Texts.Count == other.Texts.Count
                && Texts.All(text => other.Texts.ContainsKey(text.Key) && other.Texts[text.Key] == text.Value);
        }
    }

    /// <summary>Reads JSON that consists of objects and texts only, and knows in which line it is.</summary>
    private sealed class Reader
    {
        private readonly string json;
        private int at;

        public Reader(string json)
        {
            this.json = json;
        }

        public int Line
        {
            get { return json.Take(Math.Min(at, json.Length)).Count(letter => letter == '\n') + 1; }
        }

        /// <summary>Calls back for every name in an object. Whoever is called has to read the value.</summary>
        public void Members(Action<string> read)
        {
            Expect('{');
            if (Next() == '}') return;
            at--;
            char next;
            do
            {
                string name = Text();
                Expect(':');
                read(name);
                next = Next();
            }
            while (next == ',');
            if (next != '}') throw new FormatException("a comma or a brace is missing");
        }

        public string Text()
        {
            Expect('"');
            var text = new StringBuilder();
            while (true)
            {
                char letter = Take();
                if (letter == '"') return text.ToString();
                if (letter < ' ') throw new FormatException("a text goes on in the next line");
                text.Append(letter == '\\' ? Escaped() : letter);
            }
        }

        public void End()
        {
            while (at < json.Length)
            {
                if (!char.IsWhiteSpace(json[at++])) throw new FormatException("there is something behind the end");
            }
        }

        private char Escaped()
        {
            char letter = Take();
            switch (letter)
            {
                case 'n': return '\n';
                case 't': return '\t';
                case '"':
                case '\\':
                case '/': return letter;
                case 'u':
                    if (at + 4 > json.Length) throw new FormatException("the file ends too early");
                    at += 4;
                    return (char)Convert.ToInt32(json.Substring(at - 4, 4), 16);
                default: throw new FormatException("nobody knows \\" + letter);
            }
        }

        private void Expect(char wanted)
        {
            if (Next() != wanted) throw new FormatException(wanted + " is missing");
        }

        /// <summary>The next letter that is no space.</summary>
        private char Next()
        {
            char letter;
            do letter = Take(); while (char.IsWhiteSpace(letter));
            return letter;
        }

        private char Take()
        {
            if (at >= json.Length) throw new FormatException("the file ends too early");
            return json[at++];
        }
    }
}
