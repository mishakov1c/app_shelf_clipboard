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
}
finally{if(Directory.Exists(folder))Directory.Delete(folder,true);}
