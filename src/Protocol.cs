using System.Buffers.Binary;
using System.IO;
using System.Text.Json;

namespace ClipboardPlugin;

internal static class Protocol
{
    internal const int MaxFrame = 65536;
    internal static async Task<JsonDocument?> ReadAsync(Stream input)
    {
        var header = new byte[4];
        int first = await input.ReadAsync(header.AsMemory(0, 1)).ConfigureAwait(false);
        if (first == 0) return null;
        await input.ReadExactlyAsync(header.AsMemory(1)).ConfigureAwait(false);
        uint length = BinaryPrimitives.ReadUInt32LittleEndian(header);
        if (length is 0 or > MaxFrame) throw new InvalidDataException("Invalid frame length.");
        var bytes = new byte[(int)length];
        await input.ReadExactlyAsync(bytes).ConfigureAwait(false);
        return JsonDocument.Parse(bytes, new JsonDocumentOptions { MaxDepth = 24 });
    }

    internal static async Task WriteAsync(Stream output, object response)
    {
        byte[] bytes = JsonSerializer.SerializeToUtf8Bytes(response);
        if (bytes.Length is 0 or > MaxFrame) throw new InvalidDataException("Invalid response length.");
        var header = new byte[4];
        BinaryPrimitives.WriteUInt32LittleEndian(header, (uint)bytes.Length);
        await output.WriteAsync(header).ConfigureAwait(false);
        await output.WriteAsync(bytes).ConfigureAwait(false);
        await output.FlushAsync().ConfigureAwait(false);
    }

    internal static void CheckObject(JsonElement root)
    {
        if (root.ValueKind != JsonValueKind.Object) throw new InvalidDataException("Expected JSON object.");
        var seen = new HashSet<string>(StringComparer.Ordinal);
        foreach (var property in root.EnumerateObject())
            if (!seen.Add(property.Name)) throw new InvalidDataException("Duplicate JSON property.");
    }
}
