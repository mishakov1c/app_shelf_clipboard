using System.IO;
using System.Text;
using System.Text.Json;

namespace ClipboardPlugin;

[Flags]
internal enum ClipFormats { None=0, Text=1, Html=2, Rtf=4, Image=8, Files=16, Link=32 }
internal sealed record HistoryEntry(string Key,string Source,long Captured,long Bytes,bool Pinned,bool Favorite,string Summary,ClipFormats Formats);

internal static class HistoryContent
{
    private static ClipFormats Flag(string format)=>format switch {
        "unicode"=>ClipFormats.Text,"html"=>ClipFormats.Html,"rtf"=>ClipFormats.Rtf,
        "png" or "dib" or "dibv5"=>ClipFormats.Image,"files"=>ClipFormats.Files,_=>ClipFormats.None};
    internal static IReadOnlyList<ClipPart> Decode(byte[] payload)
    {
        if(payload.Length>HistoryStore.MaxItem||payload.Length<4)throw new InvalidDataException("Invalid history payload.");
        using var ms=new MemoryStream(payload,false);using var reader=new BinaryReader(ms,Encoding.UTF8);
        int n=reader.ReadInt32();if(n is <1 or >8)throw new InvalidDataException("Invalid history parts.");
        var seen=new HashSet<string>(StringComparer.Ordinal);var result=new List<ClipPart>(n);
        for(int i=0;i<n;i++)
        {
            // Encoded format names are small; reject malformed length before allocating.
            int nameBytes=reader.Read7BitEncodedInt();
            if(nameBytes<1||nameBytes>16||nameBytes>ms.Length-ms.Position)throw new InvalidDataException("Invalid format name.");
            string format=Encoding.UTF8.GetString(reader.ReadBytes(nameBytes));
            int len=reader.ReadInt32();
            if(Flag(format)==ClipFormats.None||!seen.Add(format)||len<1||len>ms.Length-ms.Position)throw new InvalidDataException("Invalid format payload.");
            result.Add(new ClipPart(format,reader.ReadBytes(len)));
        }
        if(ms.Position!=ms.Length)throw new InvalidDataException("Trailing history data.");
        return result;
    }
    internal static string? Text(ClipPart part)=>part.Format switch {
        "unicode"=>Encoding.Unicode.GetString(part.Data),
        "html" or "rtf"=>Encoding.UTF8.GetString(part.Data),
        "files"=>string.Join(Environment.NewLine,JsonSerializer.Deserialize<string[]>(part.Data)??[]),
        _=>null};
    internal static (string Summary,ClipFormats Formats) Describe(IReadOnlyList<ClipPart> parts)
    {
        ClipFormats flags=0;
        foreach(var p in parts)flags|=Flag(p.Format);
        var preferred=parts.FirstOrDefault(p=>p.Format=="unicode")??parts.FirstOrDefault(p=>p.Format=="files")??
            parts.FirstOrDefault(p=>p.Format=="html")??parts.FirstOrDefault(p=>p.Format=="rtf");
        string text=preferred==null?"":Text(preferred)??"";
        if(preferred?.Format=="unicode"&&text.Length<=4096&&Uri.TryCreate(text.Trim(),UriKind.Absolute,out var url)&&
            url.Scheme is "http" or "https")flags|=ClipFormats.Link;
        string summary=new string(text.Take(512).Select(c=>char.IsControl(c)?' ':c).ToArray());
        // Avoid a lone surrogate when truncating a Unicode pair.
        if(summary.Length>0&&char.IsHighSurrogate(summary[^1]))summary=summary[..^1];
        return (summary,flags);
    }
    internal static bool Matches(IReadOnlyList<ClipPart> parts,string term,CancellationToken token)
    {
        foreach(var p in parts)
        {
            token.ThrowIfCancellationRequested();
            if(Text(p)?.Contains(term,StringComparison.OrdinalIgnoreCase)==true)return true;
        }
        return false;
    }
}
