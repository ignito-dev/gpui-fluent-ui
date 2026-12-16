using System.Text;

namespace MarkdownWinUI;

internal sealed class Document
{
    public string? FilePath { get; private set; }
    public string Name => FilePath == null ? "Untitled" : Path.GetFileName(FilePath);
    public string SavedText { get; private set; } = "";
    public bool CrLf { get; private set; } = true;
    public bool Bom { get; private set; }

    public static async Task<Document> Read(string path)
    {
        byte[] bytes = await File.ReadAllBytesAsync(path);
        string text = new UTF8Encoding(false, true).GetString(bytes);
        if (text.Contains('\0')) throw new InvalidDataException("Expected a UTF-8 text file.");
        bool bom = text.StartsWith('\uFEFF');
        return new Document
        {
            FilePath = path,
            CrLf = text.Contains("\r\n"),
            Bom = bom,
            SavedText = (bom ? text[1..] : text).Replace("\r\n", "\r").Replace('\n', '\r')
        };
    }

    public static string Markdown(string source) => source.Replace("\r\n", "\r").Replace('\r', '\n');

    public async Task Write(string path, string source)
    {
        // Only replace an existing file once the whole write has succeeded.
        string target = File.Exists(path) ? File.ResolveLinkTarget(path, true)?.FullName ?? path : path;
        string temp = Path.Combine(Path.GetDirectoryName(target)!, Path.GetRandomFileName());
        try
        {
            string text = Markdown(source);
            if (CrLf) text = text.Replace("\n", "\r\n");
            await File.WriteAllTextAsync(temp, text, new UTF8Encoding(Bom, true));
            File.Move(temp, target, overwrite: true);
        }
        finally
        {
            File.Delete(temp);
        }
        FilePath = path;
        SavedText = source;
    }
}
