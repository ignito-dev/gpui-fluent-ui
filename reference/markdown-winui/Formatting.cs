using System.Text;
using System.Text.RegularExpressions;

namespace MarkdownWinUI;

// WinUI selection offsets are UTF-16 code units. Use the TextBox's single
// carriage returns here, converting to the file's original ending on save.
internal record struct Replacement(int Start, int Length, string Text, int SelectAt, int SelectLength);

internal static class Formatting
{
    public static Replacement Apply(string text, int start, int length, string command)
    {
        string marker = command switch
        {
            "bold" => "**", "italic" => "_", "strike" => "~~", "code" => "`", "link" => "[", _ => ""
        };
        int end = start + length;
        if (marker.Length == 0) return Lines(text, start, end, command);

        string label = length == 0 ? "text" : text[start..end];
        if (command == "link")
        {
            const string url = "https://";
            return new(start, length, $"[{label}]({url})",
                length == 0 ? start + 1 : end + 3, length == 0 ? label.Length : url.Length);
        }

        int n = marker.Length;
        if (text.AsSpan(0, start).EndsWith(marker) && text.AsSpan(end).StartsWith(marker))
            return new(start - n, length + 2 * n, text[start..end], start - n, length);
        if (length >= 2 * n && label.StartsWith(marker) && label.EndsWith(marker))
            return new(start, length, label[n..^n], start, length - 2 * n);
        return new(start, length, marker + label + marker, start + n, label.Length);
    }

    private static Replacement Lines(string text, int from, int to, string command)
    {
        int start = text.AsSpan(0, from).LastIndexOf('\r') + 1;
        int end = to > from && text[to - 1] == '\r' ? to - 1 : text.IndexOf('\r', to);
        if (end < 0) end = text.Length;
        string[] lines = text[start..end].Split('\r');
        const string bullet = @"^[-+*] ", number = @"^[0-9]+[.)] ";
        bool list = command is "bullet" or "number";
        bool clear = list && lines.All(line => Regex.IsMatch(line, command == "bullet" ? bullet : number));
        var replacement = new StringBuilder();
        for (int i = 0; i < lines.Length; i++)
        {
            if (i > 0) replacement.Append('\r');
            int offset = start + replacement.Length;
            int old = Regex.Match(lines[i], list ? bullet + "|" + number : "^#{1,6} ").Length;
            string prefix = clear ? "" : command switch
            {
                "bullet" => "- ", "number" => $"{i + 1}. ",
                "h1" => "# ", "h2" => "## ", "h3" => "### ", _ => ""
            };
            int Shift(int pos) => pos < offset ? pos : Math.Max(offset, pos - old) + prefix.Length;
            from = Shift(from);
            to = Shift(to);
            replacement.Append(prefix).Append(lines[i].AsSpan(old));
        }
        return new(start, end - start, replacement.ToString(), from, to - from);
    }
}
