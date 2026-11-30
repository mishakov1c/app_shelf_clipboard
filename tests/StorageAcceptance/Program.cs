// Storage only: never references Windows clipboard APIs. Fixtures contain synthetic data only.
using System.Diagnostics;
using System.Reflection;
using System.Security.Cryptography;
using System.Text;
using ClipboardPlugin;
using Microsoft.Data.Sqlite;

const string Sentinel = "SYNTHETIC_HISTORY_SENTINEL";
var now = DateTimeOffset.UtcNow;
int passed = 0;
void Assert(bool value, string name)
{
    if (!value) throw new InvalidOperationException(name);
    passed++;
    Console.WriteLine("PASS " + name);
}
ClipSnapshot Text(string value) => new("synthetic.exe", [new("unicode", Encoding.Unicode.GetBytes(value))]);
string Key(ClipSnapshot clip) => Convert.ToHexString(SHA256.HashData(HistoryStore.Encode(clip)));
SqliteConnection Open(string folder, bool readOnly = false)
{
    var db = new SqliteConnection(new SqliteConnectionStringBuilder {
        DataSource = Path.Combine(folder, "history.sqlite3"), Pooling = false, DefaultTimeout = 1,
        Mode = readOnly ? SqliteOpenMode.ReadOnly : SqliteOpenMode.ReadWrite
    }.ToString());
    db.Open();
    return db;
}
long Scalar(SqliteConnection db, string sql)
{
    using var cmd = db.CreateCommand(); cmd.CommandText = sql;
    return Convert.ToInt64(cmd.ExecuteScalar());
}
void Sql(SqliteConnection db, string sql)
{
    using var cmd = db.CreateCommand(); cmd.CommandText = sql; cmd.ExecuteNonQuery();
}
void Integrity(string folder)
{
    using var db = Open(folder, true); using var cmd = db.CreateCommand();
    cmd.CommandText = "PRAGMA integrity_check";
    using var rows = cmd.ExecuteReader();
    Assert(rows.Read() && rows.GetString(0) == "ok" && !rows.Read(), "integrity_check");
}
// Read-only: must not accidentally perform the migration/retention that we are verifying.
void VerifyFixture(string folder, bool seed)
{
    using var db = Open(folder, true);
    long version = Scalar(db, "PRAGMA user_version");
    Assert(seed ? version is 1 or 2 : version == 2, "fixture schema");
    using var cmd = db.CreateCommand();
    cmd.CommandText = "SELECT payload,digest,bytes,source,pinned FROM history ORDER BY id";
    using var rows = cmd.ExecuteReader();
    var names = new HashSet<string>();
    while (rows.Read())
    {
        byte[] payload = (byte[])rows[0];
        Assert(((byte[])rows[1]).SequenceEqual(SHA256.HashData(payload)) &&
            rows.GetInt64(2) == payload.Length && rows.GetString(3) == "synthetic.exe", "fixture integrity metadata");
        var parts = HistoryContent.Decode(payload);
        Assert(parts.Count == 1 && parts[0].Format == "unicode", "fixture parts");
        string value = Encoding.Unicode.GetString(parts[0].Data);
        Assert(names.Add(value) && payload.SequenceEqual(HistoryStore.Encode(Text(value))), "exact fixture payload");
        Assert(rows.GetInt64(4) == (value == "synthetic pinned" ? 1 : 0), "fixture pinned flag");
    }
    Assert(names.SetEquals(seed ? new[] { Sentinel, "synthetic pinned", "synthetic expired" } :
        new[] { Sentinel, "synthetic pinned" }), "retained fixture identities; no new capture");
    if (version == 2)
    {
        Assert(Scalar(db, "SELECT COUNT(*) FROM history WHERE favorite<>0 OR formats<>1 OR summary=''") == 0,
            "schema v2 metadata");
    }
}
if (args.Length != 0)
{
    if (args.Length != 2) throw new ArgumentException("Use --fixture|--legacy-fixture|--verify-seed|--verify-fixture DIRECTORY");
    string folder = Path.GetFullPath(args[1]);
    if (args[0] is "--verify-seed" or "--verify-fixture")
    {
        VerifyFixture(folder, args[0] == "--verify-seed"); Integrity(folder); return;
    }
    if (args[0] is not ("--fixture" or "--legacy-fixture")) throw new ArgumentException("Unknown mode");
    if (Directory.Exists(folder) || File.Exists(folder)) throw new IOException("Fixture destination must not exist");
    using (var store = new HistoryStore(folder))
    {
        Assert(store.Save(Text(Sentinel), now), "fixture sentinel");
        Assert(store.Save(Text("synthetic pinned"), now.AddDays(-31)), "fixture pinned");
        store.SetFlag(Key(Text("synthetic pinned")), true, true);
        // Insert old rows last: Save itself prunes according to the supplied event time.
        Assert(store.Save(Text("synthetic expired"), now.AddDays(-31)), "fixture expired");
    }
    if (args[0] == "--legacy-fixture")
    {
        using var db = Open(folder);
        Sql(db, """
            BEGIN;
            ALTER TABLE history RENAME TO modern;
            DROP INDEX history_age;
            CREATE TABLE history(id INTEGER PRIMARY KEY,digest BLOB NOT NULL UNIQUE,source TEXT NOT NULL,
              captured INTEGER NOT NULL,payload BLOB NOT NULL,bytes INTEGER NOT NULL,
              pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN(0,1)));
            INSERT INTO history SELECT id,digest,source,captured,payload,bytes,pinned FROM modern;
            DROP TABLE modern;
            CREATE INDEX history_age ON history(pinned,captured,id);
            PRAGMA user_version=1;
            COMMIT;
            """);
    }
    VerifyFixture(folder, true); Integrity(folder);
    Console.WriteLine("Created synthetic fixture; no clipboard access.");
    return;
}

string root = Path.Combine(Path.GetTempPath(), "opencode", "ClipboardStorageAcceptance-" + Guid.NewGuid().ToString("N"));
Directory.CreateDirectory(root);
void Preserved(string folder, HistoryStore store, ClipSnapshot original)
{
    Assert(store.Count() == 1 && HistoryStore.Encode(new("", store.Read(Key(original))!))
        .SequenceEqual(HistoryStore.Encode(original)), "existing payload preserved after failure");
    using (var db = Open(folder, true))
    using (var cmd = db.CreateCommand())
    {
        cmd.CommandText = "SELECT source,captured,pinned,favorite FROM history";
        using var rows = cmd.ExecuteReader();
        Assert(rows.Read() && rows.GetString(0) == original.Source &&
            rows.GetInt64(1) == now.ToUnixTimeMilliseconds() && rows.GetInt64(2) == 0 && rows.GetInt64(3) == 0,
            "existing source/time/flags preserved after failure");
    }
    Integrity(folder);
}
void ExpectSqlite(Action action, int[] codes, string label)
{
    try { action(); }
    catch (SqliteException error) when (codes.Contains(error.SqliteErrorCode)) { Assert(true, label); return; }
    throw new InvalidOperationException("Expected SQLite failure: " + label);
}
try
{
    string counts = Path.Combine(root, "count");
    using (var store = new HistoryStore(counts))
    {
        for (int i = 0; i < 5001; i++)
            if (!store.Save(Text("count-" + i), now.AddMilliseconds(i))) throw new Exception("count insert");
        Assert(store.Count() == 5000 && store.Read(Key(Text("count-0"))) == null &&
            store.Read(Key(Text("count-1"))) != null && store.Read(Key(Text("count-5000"))) != null,
            "5001 sequential Save calls evict exactly the oldest");
        using var db = Open(counts, true);
        Assert(Scalar(db, "SELECT MIN(captured) FROM history") == now.AddMilliseconds(1).ToUnixTimeMilliseconds(),
            "oldest retained timestamp");
    }
    Integrity(counts);
    string age = Path.Combine(root, "age");
    using (var store = new HistoryStore(age))
    {
        store.Save(Text("boundary"), now);
        store.Save(Text("old pinned"), now.AddDays(-1));
        store.SetFlag(Key(Text("old pinned")), true, true);
        store.Maintain(now.AddDays(30));
        Assert(store.Count() == 2, "exact 30-day boundary retained");
        store.Maintain(now.AddDays(30).AddMilliseconds(1));
        Assert(store.Count() == 1 && store.Read(Key(Text("old pinned"))) != null,
            "one millisecond beyond boundary expires only unpinned");
    }
    string pin = Path.Combine(root, "pinned");
    using (var store = new HistoryStore(pin, 2, 200))
    {
        store.Save(Text("pinned"), now); store.SetFlag(Key(Text("pinned")), true, true);
        store.Save(Text("unpinned"), now.AddSeconds(1));
        Assert(store.Save(Text("replacement"), now.AddSeconds(2)) && store.Read(Key(Text("unpinned"))) == null &&
            store.Read(Key(Text("pinned"))) != null, "count overflow evicts unpinned first");
        store.SetFlag(Key(Text("replacement")), true, true);
        Assert(!store.Save(Text("no room"), now.AddSeconds(3)) && store.Count() == 2 &&
            store.Read(Key(Text("replacement"))) != null && store.Read(Key(Text("pinned"))) != null,
            "all pinned count overflow preserves both payloads");
    }
    string quota = Path.Combine(root, "quota");
    long peak = 0;
    using (var store = new HistoryStore(quota))
    {
        using var sampling = new CancellationTokenSource();
        var sampler = Task.Run(() => {
            while (!sampling.IsCancellationRequested)
            {
                try { InterlockedMax(ref peak, Directory.GetFiles(quota).Sum(f => new FileInfo(f).Length)); }
                catch (IOException) { } // rollback journal may disappear between enumeration and stat
                Thread.Sleep(2);
            }
        });
        try
        {
            for (int i = 0; i < 242; i++)
            {
                byte[] blob = new byte[1024 * 1024]; BitConverter.GetBytes(i).CopyTo(blob, 0);
                Assert(store.Save(new("synthetic.exe", [new("png", blob)]), now.AddSeconds(i)), "quota Save " + i);
            }
        }
        finally { sampling.Cancel(); sampler.GetAwaiter().GetResult(); }
        using var db = Open(quota);
        long expected = HistoryStore.MaxPayload / HistoryStore.Encode(new("synthetic.exe", [new("png", new byte[1024 * 1024])])).Length;
        Assert(Scalar(db, "SELECT SUM(bytes) FROM history") <= HistoryStore.MaxPayload && store.Count() == expected,
            "actual 240-MiB logical quota includes serialization");
        Assert(new FileInfo(Path.Combine(quota, "history.sqlite3")).Length <= 248L * 1024 * 1024 &&
            peak > 0 && peak <= 512L * 1024 * 1024, "observed physical DB/journal budget");
        Console.WriteLine($"METRIC peak_database_and_journal_bytes={peak}");
        Sql(db, "UPDATE history SET pinned=1");
        var keys = store.List("", 0, false, false, default).Select(r => r.Key).Order().ToArray();
        Assert(!store.Save(new("synthetic.exe", [new("png", new byte[2 * 1024 * 1024])]), now) &&
            keys.SequenceEqual(store.List("", 0, false, false, default).Select(r => r.Key).Order()),
            "all pinned payload overflow retains exact identities");
        foreach (string key in keys) Assert(store.Read(key) != null, "pinned payload digest valid");
    }
    Integrity(quota);
    string errors = Path.Combine(root, "errors");
    using (var store = new HistoryStore(errors))
    {
        var original = Text("must survive");
        store.Save(original, now);
        using (var db = Open(errors))
        using (var locked = db.BeginTransaction())
        {
            var timer = Stopwatch.StartNew();
            ExpectSqlite(() => store.Save(Text("locked"), now), [5, 6], "busy/locked DB");
            Assert(timer.Elapsed < TimeSpan.FromSeconds(10), "bounded lock failure");
        }
        Preserved(errors, store, original);
        // Test-only reflection: use the actual private connection to set its connection-local quota.
        var connection = (SqliteConnection)typeof(HistoryStore).GetField("db", BindingFlags.NonPublic | BindingFlags.Instance)!.GetValue(store)!;
        long limit = Scalar(connection, "PRAGMA max_page_count");
        Assert(limit * Scalar(connection, "PRAGMA page_size") == 248L * 1024 * 1024, "configured physical DB cap");
        Sql(connection, "PRAGMA max_page_count=" + (Scalar(connection, "PRAGMA page_count") + 2));
        ExpectSqlite(() => store.Save(new("synthetic.exe", [new("png", new byte[1024 * 1024])]), now), [13], "injected SQLITE_FULL");
        Preserved(errors, store, original);
        Sql(connection, "PRAGMA max_page_count=" + limit);
        Sql(connection, "CREATE TRIGGER deny_write BEFORE INSERT ON history BEGIN SELECT RAISE(ABORT,'synthetic failure'); END");
        ExpectSqlite(() => store.Save(Text("write error"), now), [19], "injected write abort");
        Preserved(errors, store, original);
        Sql(connection, "DROP TRIGGER deny_write");
        Assert(store.Save(Text("recovered"), now) && store.Count() == 2, "same connection recovers after failures");
    }
    Integrity(errors);
    using (var reopened = new HistoryStore(errors))
        Assert(reopened.Count() == 2 && reopened.Read(Key(Text("must survive"))) != null, "reopen after injected failures");
    string rollback = Path.Combine(root, "rollback");
    using (var store = new HistoryStore(rollback, 1))
    {
        var original = Text("rollback survivor"); store.Save(original, now);
        using (var db = Open(rollback))
            Sql(db, "CREATE TRIGGER deny_write BEFORE INSERT ON history BEGIN SELECT RAISE(ABORT,'synthetic failure'); END");
        ExpectSqlite(() => store.Save(Text("eviction failure"), now.AddSeconds(1)), [19], "write abort after count eviction");
        Preserved(rollback, store, original);
        ExpectSqlite(() => store.Save(Text("prune failure"), now.AddDays(31)), [19], "write abort after age pruning");
        Preserved(rollback, store, original);
    }
    Console.WriteLine($"PASS storage acceptance: {passed} assertions; native capture NOT tested");
}
finally { Directory.Delete(root, true); }

static void InterlockedMax(ref long target, long value)
{
    long previous;
    do { previous = Interlocked.Read(ref target); if (value <= previous) return; }
    while (Interlocked.CompareExchange(ref target, value, previous) != previous);
}
