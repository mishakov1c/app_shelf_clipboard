using System.IO;
using System.Text;
using ClipboardPlugin;
using Microsoft.Data.Sqlite;
var folder=Path.Combine(Path.GetTempPath(),"ClipboardStore-"+Guid.NewGuid().ToString("N"));
void Assert(bool value,string name){if(!value)throw new Exception(name);Console.WriteLine("PASS "+name);}
ClipSnapshot Clip(string value)=>new("test.exe",[new("unicode",Encoding.Unicode.GetBytes(value))]);
var now=DateTimeOffset.UtcNow;
try
{
    using(var store=new HistoryStore(folder,3,1024,30))
    {
        Assert(store.Save(Clip("one"),now),"insert");
        Assert(store.Save(Clip("one"),now.AddSeconds(1)) && store.Count()==1,"deduplicate");
        var multi=new ClipSnapshot("test.exe",[new("html",Encoding.UTF8.GetBytes("<b>test</b>")),new("unicode",Encoding.Unicode.GetBytes("test"))]);
        var reverse=new ClipSnapshot("test.exe",multi.Parts.Reverse().ToArray());
        Assert(store.Save(multi,now.AddSeconds(2)) && store.Save(reverse,now.AddSeconds(3)) && store.Count()==2,"multiple formats and canonical deduplication");
        Assert(store.Save(Clip("three"),now.AddSeconds(4)) && store.Save(Clip("four"),now.AddSeconds(5)) && store.Count()==3,"count limit");
        Assert(!store.Save(Clip(new string('x',1024)),now) && store.Count()==3,"payload quota");
        using var cts=new CancellationTokenSource();cts.Cancel();
        try{store.Save(Clip("cancel"),now,cts.Token);throw new Exception("cancellation ignored");}catch(OperationCanceledException){}
        Assert(store.Count()==3,"cancelled snapshot not stored");
    }
    using(var store=new HistoryStore(folder,3,1024,30))
    {
        Assert(store.Count()==3,"persist and reopen");
        store.Maintain(now.AddDays(31));Assert(store.Count()==0,"expiry");
    }
    using(var store=new HistoryStore(folder,1,1024,30))
    {
        store.Save(Clip("pinned"),now);
        using(var db=new SqliteConnection("Data Source="+Path.Combine(folder,"history.sqlite3")+";Pooling=False"))
        {db.Open();using var cmd=db.CreateCommand();cmd.CommandText="UPDATE history SET pinned=1";cmd.ExecuteNonQuery();}
        Assert(!store.Save(Clip("other"),now) && store.Count()==1,"pinned entries not silently evicted");
        store.Maintain(now.AddDays(31));Assert(store.Count()==1,"pinned entry survives expiration");
    }
    try{HistoryStore.Encode(new("test.exe",[new("unicode",new byte[HistoryStore.MaxItem])]));throw new Exception("size guard failed");}catch(InvalidDataException){Console.WriteLine("PASS item size guard");}
    Assert(!NativeClipboard.AllowsHistory(true,null,null) && !NativeClipboard.AllowsHistory(false,false,true) && !NativeClipboard.AllowsHistory(false,true,false) && NativeClipboard.AllowsHistory(false,null,null),"privacy marker decisions");
    // Recreate the exact v1 table and migrate its existing data, including a pinned entry.
    string old=Path.Combine(folder,"old");Directory.CreateDirectory(old);
    var legacy=Clip("legacy "+new string('a',600)+" дальний поиск");
    byte[] legacyBytes=HistoryStore.Encode(legacy);
    using(var db=new SqliteConnection("Data Source="+Path.Combine(old,"history.sqlite3")+";Pooling=False"))
    {
        db.Open();using var cmd=db.CreateCommand();cmd.CommandText="""
            CREATE TABLE history(id INTEGER PRIMARY KEY,digest BLOB NOT NULL UNIQUE,source TEXT NOT NULL,
                captured INTEGER NOT NULL,payload BLOB NOT NULL,bytes INTEGER NOT NULL,pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN(0,1)));
            CREATE INDEX history_age ON history(pinned,captured,id);
            PRAGMA user_version=1;
            INSERT INTO history(digest,source,captured,payload,bytes,pinned) VALUES($digest,'legacy.exe',$time,$payload,$bytes,1);
            """;
        cmd.Parameters.AddWithValue("$digest",System.Security.Cryptography.SHA256.HashData(legacyBytes));
        cmd.Parameters.AddWithValue("$time",now.ToUnixTimeMilliseconds());cmd.Parameters.AddWithValue("$payload",legacyBytes);
        cmd.Parameters.AddWithValue("$bytes",legacyBytes.Length);cmd.ExecuteNonQuery();
    }
    using(var store=new HistoryStore(old))
    {
        var migrated=store.List("",0,false,false,default).Single();
        Assert(migrated.Pinned&&!migrated.Favorite&&migrated.Formats==ClipFormats.Text&&migrated.Summary.Length==512,"atomic v1 metadata migration");
        Assert(HistoryStore.Encode(new ClipSnapshot("",store.Read(migrated.Key)!)).SequenceEqual(legacyBytes),"migration preserves original payload");
        Assert(store.List("ДАЛЬНИЙ ПОИСК",0,false,false,default).Single().Key==migrated.Key,"full text Unicode case-insensitive search beyond summary");
        Assert(store.List("LEGACY.EXE",0,false,false,default).Count==1,"source search");
        store.SetFlag(migrated.Key,false,true);
        Assert(store.List("",0,true,true,default).Count==1,"favorite and pinned filters");
        store.Save(Clip("https://example.invalid/"),now.AddMinutes(1));
        Assert(store.List("",ClipFormats.Link,false,false,default).Count==1,"link category");
        Assert(store.List("",ClipFormats.Image,false,false,default).Count==0,"format filter");
        store.Save(new("test.exe",[new("html",Encoding.UTF8.GetBytes("<script>never executed</script>")),new("unicode",Encoding.Unicode.GetBytes("safe"))]),now);
        Assert(store.List("never executed",ClipFormats.Html,false,false,default).Count==1,"secondary text format search");
        store.Clear(false);Assert(store.Count()==1&&store.List("",0,true,true,default).Count==1,"clear retains pinned favorite");
        store.SetFlag(migrated.Key,true,false);store.Delete(migrated.Key);
        Assert(store.Count()==0&&store.Read(migrated.Key)==null,"delete by content identity");
        store.Save(Clip("new record"),now);store.Delete(migrated.Key);
        Assert(store.Count()==1,"stale key cannot delete unrelated entry");
        store.Clear(true);Assert(store.Count()==0,"clear all");
    }
    try{HistoryContent.Decode(new byte[]{1,0,0,0,127});throw new Exception("bad payload accepted");}
    catch(InvalidDataException){Console.WriteLine("PASS bounded decode rejects malformed length");}

}
finally{if(Directory.Exists(folder))Directory.Delete(folder,true);}
