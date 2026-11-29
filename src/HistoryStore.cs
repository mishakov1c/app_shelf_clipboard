using System.IO;
using System.Security.Cryptography;
using System.Text;
using Microsoft.Data.Sqlite;

namespace ClipboardPlugin;

internal sealed record ClipPart(string Format, byte[] Data);
internal sealed record ClipSnapshot(string Source, IReadOnlyList<ClipPart> Parts);

internal sealed class HistoryStore : IDisposable
{
    internal const int MaxItem = 20 * 1024 * 1024;
    internal const int MaxCount = 5000;
    // Reserve space for SQLite rollback journal, headers and overhead within the 512 MiB budget.
    internal const long MaxPayload = 240L * 1024 * 1024;
    private readonly SqliteConnection db;
    private readonly int countLimit;
    private readonly long payloadLimit;
    private readonly TimeSpan age;
    internal HistoryStore(string directory, int countLimit = MaxCount, long payloadLimit = MaxPayload, int days = 30)
    {
        if (countLimit < 1 || countLimit > MaxCount || payloadLimit < 1 || payloadLimit > MaxPayload || days < 1)
            throw new ArgumentOutOfRangeException();
        this.countLimit = countLimit; this.payloadLimit = payloadLimit; age = TimeSpan.FromDays(days);
        Directory.CreateDirectory(directory);
        db = new SqliteConnection(new SqliteConnectionStringBuilder
        {
            DataSource = Path.Combine(directory, "history.sqlite3"), Pooling = false, DefaultTimeout = 2
        }.ToString());
        try
        {
            db.Open();
            Execute("PRAGMA journal_mode=DELETE; PRAGMA page_size=4096; PRAGMA secure_delete=ON;");
            using (var check = db.CreateCommand())
            {
                check.CommandText = "PRAGMA page_size";
                if (Convert.ToInt64(check.ExecuteScalar()) != 4096) throw new InvalidDataException("Unexpected database page size.");
                check.CommandText = "PRAGMA max_page_count=63488"; // 248 MiB, journal has reserved headroom
                if (Convert.ToInt64(check.ExecuteScalar()) > 63488) throw new InvalidDataException("Database exceeds quota.");
            }
            Upgrade();
        }
        catch { db.Dispose(); throw; }
    }
    private void Upgrade()
    {
        using (var current=db.CreateCommand())
        {
            current.CommandText="PRAGMA user_version";
            if(Convert.ToInt64(current.ExecuteScalar())==2)return;
        }
        // The schema transition and metadata backfill are atomic. Concurrent readers/writers
        // either see the old schema or the completed version, never a partial migration.
        using var tx = db.BeginTransaction();
        using var check = Command(tx, "PRAGMA user_version");
        long version = Convert.ToInt64(check.ExecuteScalar());
        if (version == 2) { tx.Commit(); return; }
        if (version is not (0 or 1)) throw new InvalidDataException("Unsupported history schema.");
        if (version == 0)
        {
            using var create = Command(tx, """
                CREATE TABLE IF NOT EXISTS history(
                  id INTEGER PRIMARY KEY, digest BLOB NOT NULL UNIQUE, source TEXT NOT NULL,
                  captured INTEGER NOT NULL, payload BLOB NOT NULL, bytes INTEGER NOT NULL,
                  pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN (0,1)),
                  favorite INTEGER NOT NULL DEFAULT 0 CHECK(favorite IN (0,1)),
                  summary TEXT NOT NULL DEFAULT '', formats INTEGER NOT NULL DEFAULT 0
                );
                CREATE INDEX IF NOT EXISTS history_age ON history(pinned,captured,id);
                """);
            create.ExecuteNonQuery();
        }
        else
        {
            using (var alter = Command(tx, """
                ALTER TABLE history ADD COLUMN favorite INTEGER NOT NULL DEFAULT 0 CHECK(favorite IN (0,1));
                ALTER TABLE history ADD COLUMN summary TEXT NOT NULL DEFAULT '';
                ALTER TABLE history ADD COLUMN formats INTEGER NOT NULL DEFAULT 0;
                """)) alter.ExecuteNonQuery();
            long last=0;
            while (true)
            {
                long id; byte[] payload;
                using (var next=Command(tx,"SELECT id,payload FROM history WHERE id>$id ORDER BY id LIMIT 1",("$id",last)))
                using (var reader=next.ExecuteReader())
                {
                    if(!reader.Read())break;
                    id=reader.GetInt64(0);payload=(byte[])reader[1];
                }
                var meta=HistoryContent.Describe(HistoryContent.Decode(payload));
                using var update=Command(tx,"UPDATE history SET summary=$summary,formats=$formats WHERE id=$id",
                    ("$summary",meta.Summary),("$formats",(int)meta.Formats),("$id",id));
                update.ExecuteNonQuery();last=id;
            }
        }
        using var set=Command(tx,"PRAGMA user_version=2");set.ExecuteNonQuery();tx.Commit();
    }
    internal IReadOnlyList<HistoryEntry> List(string query, ClipFormats filter, bool favorites, bool pinned, CancellationToken token)
    {
        var result=new List<HistoryEntry>();
        using(var cmd=db.CreateCommand())
        {
            cmd.CommandText="SELECT hex(digest),source,captured,bytes,pinned,favorite,summary,formats FROM history WHERE ($filter=0 OR (formats & $filter)<>0)"+
                " AND ($favorites=0 OR favorite=1) AND ($pinned=0 OR pinned=1) ORDER BY pinned DESC,captured DESC,id DESC";
            cmd.Parameters.AddWithValue("$filter",(int)filter);cmd.Parameters.AddWithValue("$favorites",favorites?1:0);cmd.Parameters.AddWithValue("$pinned",pinned?1:0);
            using var reader=cmd.ExecuteReader();
            while(reader.Read())
            {
                token.ThrowIfCancellationRequested();
                result.Add(new HistoryEntry(reader.GetString(0),reader.GetString(1),reader.GetInt64(2),reader.GetInt64(3),
                    reader.GetInt64(4)!=0,reader.GetInt64(5)!=0,reader.GetString(6),(ClipFormats)reader.GetInt64(7)));
            }
        }
        if(query.Length==0)return result;
        // Release the SQLite reader between large payload reads so monitoring is not blocked by a long search.
        var matched=new List<HistoryEntry>();
        foreach(var row in result)
        {
            token.ThrowIfCancellationRequested();
            if(row.Source.Contains(query,StringComparison.OrdinalIgnoreCase)||row.Summary.Contains(query,StringComparison.OrdinalIgnoreCase))
                matched.Add(row);
            else if((row.Formats&(ClipFormats.Text|ClipFormats.Html|ClipFormats.Rtf|ClipFormats.Files))!=0 &&
                Read(row.Key) is { } parts&&HistoryContent.Matches(parts,query,token))matched.Add(row);
        }
        return matched;
    }
    internal IReadOnlyList<ClipPart>? Read(string key)
    {
        using var cmd=db.CreateCommand();cmd.CommandText="SELECT payload,digest FROM history WHERE digest=$digest";
        cmd.Parameters.AddWithValue("$digest",Convert.FromHexString(key));
        using var reader=cmd.ExecuteReader();
        if(!reader.Read())return null;
        var payload=(byte[])reader[0];
        if(!SHA256.HashData(payload).SequenceEqual((byte[])reader[1]))throw new InvalidDataException("History integrity check failed.");
        return HistoryContent.Decode(payload);
    }
    internal void SetFlag(string key,bool pin,bool value)
    {
        using var tx=db.BeginTransaction();
        // Field is selected from two fixed identifiers, never user input.
        using var cmd=Command(tx,"UPDATE history SET "+(pin?"pinned":"favorite")+"=$value WHERE digest=$digest",
            ("$value",value?1:0),("$digest",Convert.FromHexString(key)));
        cmd.ExecuteNonQuery();tx.Commit();
    }
    internal void Delete(string key)
    {
        using var tx=db.BeginTransaction();using var cmd=Command(tx,"DELETE FROM history WHERE digest=$digest",("$digest",Convert.FromHexString(key)));
        cmd.ExecuteNonQuery();tx.Commit();
    }
    internal void Clear(bool includePinned)
    {
        using var tx=db.BeginTransaction();using var cmd=Command(tx,includePinned?"DELETE FROM history":"DELETE FROM history WHERE pinned=0");
        cmd.ExecuteNonQuery();tx.Commit();
    }
    private void Execute(string sql)
    {
        using var cmd = db.CreateCommand(); cmd.CommandText = sql; cmd.ExecuteNonQuery();
    }
    internal static byte[] Encode(ClipSnapshot clip)
    {
        if (clip.Parts.Count is < 1 or > 8 || clip.Source.Length > 260) throw new InvalidDataException("Invalid snapshot.");
        long total = sizeof(int);
        var seen = new HashSet<string>(StringComparer.Ordinal);
        foreach (var part in clip.Parts)
        {
            if (!seen.Add(part.Format) || !Allowed(part.Format) || part.Data.Length == 0)
                throw new InvalidDataException("Invalid format.");
            // BinaryWriter string length prefix <= 5 bytes.
            total += 5 + Encoding.UTF8.GetByteCount(part.Format) + sizeof(int) + (long)part.Data.Length;
            if (total > MaxItem) throw new InvalidDataException("Clipboard item exceeds quota.");
        }
        using var memory = new MemoryStream((int)total);
        using var writer = new BinaryWriter(memory, Encoding.UTF8, true);
        writer.Write(clip.Parts.Count);
        foreach (var part in clip.Parts.OrderBy(p => p.Format, StringComparer.Ordinal))
        {
            writer.Write(part.Format); writer.Write(part.Data.Length); writer.Write(part.Data);
        }
        writer.Flush();
        return memory.ToArray();
    }
    private static bool Allowed(string f) => f is "unicode" or "html" or "rtf" or "png" or "dib" or "dibv5" or "files";
    private SqliteCommand Command(SqliteTransaction tx, string sql, params (string, object)[] args)
    {
        var cmd = db.CreateCommand(); cmd.Transaction = tx; cmd.CommandText = sql;
        foreach (var (name,value) in args) cmd.Parameters.AddWithValue(name,value);
        return cmd;
    }
    private void Prune(SqliteTransaction tx, long now)
    {
        using var cmd = Command(tx, "DELETE FROM history WHERE pinned=0 AND captured < $cutoff",
            ("$cutoff", now - (long)age.TotalMilliseconds));
        cmd.ExecuteNonQuery();
    }
    internal void Maintain(DateTimeOffset now)
    {
        using var tx = db.BeginTransaction();
        Prune(tx, now.ToUnixTimeMilliseconds()); tx.Commit();
    }
    internal bool Save(ClipSnapshot clip, DateTimeOffset time, CancellationToken cancellation = default)
    {
        cancellation.ThrowIfCancellationRequested();
        byte[] payload = Encode(clip), hash = SHA256.HashData(payload);
        if (payload.LongLength > payloadLimit) return false;
        long now = time.ToUnixTimeMilliseconds();
        using var tx = db.BeginTransaction();
        Prune(tx, now);
        using (var duplicate = Command(tx, "UPDATE history SET captured=$time,source=$source WHERE digest=$digest",
            ("$time",now),("$source",clip.Source),("$digest",hash)))
        {
            if (duplicate.ExecuteNonQuery() > 0)
            {
                cancellation.ThrowIfCancellationRequested(); tx.Commit(); return true;
            }
        }
        long count, size;
        using (var totals = Command(tx, "SELECT COUNT(*),COALESCE(SUM(bytes),0) FROM history"))
        using (var reader = totals.ExecuteReader())
        {
            reader.Read(); count=reader.GetInt64(0); size=reader.GetInt64(1);
        }
        while (count >= countLimit || size + payload.LongLength > payloadLimit)
        {
            long id, bytes;
            using (var oldest = Command(tx, "SELECT id,bytes FROM history WHERE pinned=0 ORDER BY captured,id LIMIT 1"))
            using (var reader = oldest.ExecuteReader())
            {
                if (!reader.Read()) return false; // rollback, preserve pinned entries
                id=reader.GetInt64(0); bytes=reader.GetInt64(1);
            }
            using var remove = Command(tx,"DELETE FROM history WHERE id=$id",("$id",id));
            remove.ExecuteNonQuery(); count--; size-=bytes;
        }
        var meta=HistoryContent.Describe(clip.Parts);
        using (var insert = Command(tx, "INSERT INTO history(digest,source,captured,payload,bytes,summary,formats) VALUES($digest,$source,$time,$payload,$bytes,$summary,$formats)",
            ("$digest",hash),("$source",clip.Source),("$time",now),("$payload",payload),("$bytes",payload.Length),("$summary",meta.Summary),("$formats",(int)meta.Formats)))
            insert.ExecuteNonQuery();
        cancellation.ThrowIfCancellationRequested(); tx.Commit(); return true;
    }
    internal long Count()
    {
        using var cmd = db.CreateCommand(); cmd.CommandText = "SELECT COUNT(*) FROM history";
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    public void Dispose() => db.Dispose();
}
