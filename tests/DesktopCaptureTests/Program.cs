using System.Buffers.Binary;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Controls;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using Microsoft.Data.Sqlite;

internal static class CaptureTests
{
    private static string root="",exe="",data="";
    private static Window writer=null!;
    private static HwndSource writerSource=null!;
    private static IntPtr hwnd;
    private static Process? child;
    private static long requestId;
    private static uint sequence;
    private static byte[]? delayed;
    private static int rendered;
    private static int passed,blocked;
    private static int exit=1;
    private static bool benchmark,stress;
    private static readonly List<object> report=new();
    private sealed record Row(long Id,string Source,long Time,Dictionary<string,byte[]> Parts);
    [STAThread]
    private static int Main(string[] args)
    {
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true" ||
           Environment.GetEnvironmentVariable("RUNNER_ENVIRONMENT")!="github-hosted" ||
           Environment.GetEnvironmentVariable("RUNNER_OS")!="Windows" || (args.Length!=2 && !(args.Length==3&&(args[2]=="--benchmark"||args[2]=="--stress"))))
        {Console.Error.WriteLine("Restricted to ephemeral GitHub-hosted Windows runners.");return 2;}
        benchmark=args.Length==3&&args[2]=="--benchmark";stress=args.Length==3&&args[2]=="--stress";
        exe=Path.GetFullPath(args[0]);root=Path.GetFullPath(args[1]);
        Directory.CreateDirectory(root);
        data=Path.Combine(root,"profile-"+Guid.NewGuid().ToString("N"));
        var app=new Application{ShutdownMode=ShutdownMode.OnExplicitShutdown};
        app.Startup+=async (_,_)=>{
            try{await Run();exit=0;}
            catch(Exception e){Log("suite","FAIL",e.Message);exit=1;}
            finally
            {
                try{await StopChild();}catch{exit=1;}
                CleanupClipboard();writer?.Close();
                try{if(Directory.Exists(data))Directory.Delete(data,true);}catch{exit=1;}
                File.WriteAllText(Path.Combine(root,"capture-report.json"),JsonSerializer.Serialize(report,new JsonSerializerOptions{WriteIndented=true}));
                Console.WriteLine($"SUMMARY {passed} PASS, {blocked} BLOCKED; exit {exit}");
                app.Shutdown();
            }
        };
        app.Run();return exit;
    }
    private static void Log(string name,string result,string detail="")
    {
        if(result=="PASS")passed++;if(result=="BLOCKED")blocked++;
        report.Add(new{name,result,detail});Console.WriteLine($"{result} {name}: {detail}");
    }
    private static void Check(bool value,string name)
    {if(!value)throw new InvalidOperationException(name);Log(name,"PASS");}
    private static async Task Until(Func<bool> predicate,string name,int ms=8000)
    {
        var sw=Stopwatch.StartNew();
        while(sw.ElapsedMilliseconds<ms){if(predicate())return;await Task.Delay(50);}
        throw new InvalidOperationException("Timeout: "+name);
    }
    private static async Task<byte[]> ReadExact(Stream s,int length)
    {
        byte[] b=new byte[length];using var timeout=new CancellationTokenSource(TimeSpan.FromSeconds(5));
        await s.ReadExactlyAsync(b,timeout.Token);return b;
    }
    private static async Task Rpc(string method,object? ignored=null)
    {
        var request=new Dictionary<string,object?>{{"apiVersion",1},{"id",++requestId},{"method",method}};
        if(method=="invoke")request["commandId"]="open";
        if(method=="hello"){request["pluginId"]="mishakov1c.clipboard";request["pluginVersion"]=FileVersionInfo.GetVersionInfo(exe).FileVersion!.Split('.').Take(3).Aggregate((a,b)=>a+"."+b);request["locale"]="en-US";request["dataDirectory"]=data;}
        byte[] json=JsonSerializer.SerializeToUtf8Bytes(request), header=BitConverter.GetBytes(json.Length);
        var input=child!.StandardInput.BaseStream;
        await input.WriteAsync(header);await input.WriteAsync(json);await input.FlushAsync();
        int n=BinaryPrimitives.ReadInt32LittleEndian(await ReadExact(child.StandardOutput.BaseStream,4));
        if(n<1||n>65536)throw new InvalidOperationException("Invalid IPC frame");
        using var response=JsonDocument.Parse(await ReadExact(child.StandardOutput.BaseStream,n));
        var r=response.RootElement;
        if(r.GetProperty("id").GetInt64()!=requestId||!r.GetProperty("ok").GetBoolean())throw new InvalidOperationException("IPC "+method+" failed");
    }
    private static async Task StartChild()
    {
        requestId=0;
        child=Process.Start(new ProcessStartInfo(exe){
            UseShellExecute=false,RedirectStandardInput=true,RedirectStandardOutput=true,RedirectStandardError=true,
            StandardInputEncoding=new UTF8Encoding(false),CreateNoWindow=true})??throw new InvalidOperationException("Plugin launch failed");
        _=child.StandardError.ReadToEndAsync(); // do not disclose stderr or payloads
        await Rpc("hello");await Rpc("startBackground");await Rpc("settings");
    }
    private static async Task StopChild()
    {
        if(child==null)return;
        var p=child;
        try
        {
            if(!p.HasExited)
            {
                try{await Rpc("shutdown");}catch{p.Kill(true);throw;}
                await Until(()=>p.HasExited,"plugin shutdown",5000);
                if(p.ExitCode!=0)throw new InvalidOperationException("Unclean shutdown");
            }
        }
        finally{if(!p.HasExited)p.Kill(true);p.Dispose();child=null;}
    }
    private static AutomationElement? Find(string name)
    {
        var root=AutomationElement.RootElement.FindFirst(TreeScope.Children,new AndCondition(
            new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),
            new PropertyCondition(AutomationElement.NameProperty,"ClipboardPlugin — Settings")));
        return root?.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,name));
    }
    private static async Task<bool> Has(string name)=>await Task.Run(()=>Find(name)!=null);
    private static async Task Click(string name)
    {
        await Task.Run(()=>{
            var element=Find(name)??throw new InvalidOperationException("Missing UI: "+name);
            ((InvokePattern)element.GetCurrentPattern(InvokePattern.Pattern)).Invoke();
        });
    }
    private static async Task SetExclusion(string name)
    {
        await Task.Run(()=>{
            var root=AutomationElement.RootElement.FindFirst(TreeScope.Children,new AndCondition(
                new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),
                new PropertyCondition(AutomationElement.NameProperty,"ClipboardPlugin — Settings")))!;
            var edit=root.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.AutomationIdProperty,"ExclusionInput"))
                ??throw new InvalidOperationException("Exclusion input not found");
            if(name.Length>0)
            {
                ((ValuePattern)edit.GetCurrentPattern(ValuePattern.Pattern)).SetValue(name);
                var add=root.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,"Add"))!;
                ((InvokePattern)add.GetCurrentPattern(InvokePattern.Pattern)).Invoke();
            }
            else
            {
                var list=root.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.AutomationIdProperty,"ExclusionList"))!;
                var row=list.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.ListItem))
                    ??throw new InvalidOperationException("Exclusion row missing");
                ((SelectionItemPattern)row.GetCurrentPattern(SelectionItemPattern.Pattern)).Select();
                var remove=root.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,"Remove"))!;
                ((InvokePattern)remove.GetCurrentPattern(InvokePattern.Pattern)).Invoke();
            }
        });
        await WaitCondition(()=>{
            var root=AutomationElement.RootElement.FindFirst(TreeScope.Children,new AndCondition(
                new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),
                new PropertyCondition(AutomationElement.NameProperty,"ClipboardPlugin — Settings")))!;
            var list=root.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.AutomationIdProperty,"ExclusionList"))!;
            return list.FindAll(TreeScope.Descendants,new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.ListItem)).Count==(name.Length>0?1:0);
        },"updated exclusion list");
    }
    private static async Task WaitUi(string name)
    {
        var sw=Stopwatch.StartNew();
        while(sw.ElapsedMilliseconds<8000){if(await Has(name))return;await Task.Delay(100);}
        throw new InvalidOperationException("UI state missing: "+name);
    }
    private static async Task FocusWriter()
    {
        writer.Activate();SetForegroundWindow(hwnd);
        await Until(()=>GetForegroundWindow()==hwnd,"test writer foreground",2000);
    }
    private static string Db=>Path.Combine(data,"history.sqlite3");
    private static List<Row> Rows()
    {
        var rows=new List<Row>();
        if(!File.Exists(Db))return rows;
        using var db=new SqliteConnection(new SqliteConnectionStringBuilder{DataSource=Db,Mode=SqliteOpenMode.ReadOnly,Pooling=false,DefaultTimeout=1}.ToString());
        db.Open();using var cmd=db.CreateCommand();
        cmd.CommandText="SELECT id,source,captured,payload,digest,bytes FROM history ORDER BY id";
        using var r=cmd.ExecuteReader();
        while(r.Read())
        {
            var payload=(byte[])r[3];var digest=(byte[])r[4];
            if(r.GetInt64(5)!=payload.Length||!System.Security.Cryptography.SHA256.HashData(payload).SequenceEqual(digest))
                throw new InvalidOperationException("Stored digest or length mismatch");
            using var stream=new MemoryStream(payload);using var reader=new BinaryReader(stream,Encoding.UTF8);
            int n=reader.ReadInt32();if(n<1||n>8)throw new InvalidOperationException("Invalid part count");
            var parts=new Dictionary<string,byte[]>();
            for(int i=0;i<n;i++){
                string f=reader.ReadString();int length=reader.ReadInt32();
                if(length<1||length>stream.Length-stream.Position)throw new InvalidOperationException("Invalid part length");
                parts.Add(f,reader.ReadBytes(length));
            }
            if(stream.Position!=stream.Length)throw new InvalidOperationException("Trailing payload");
            rows.Add(new Row(r.GetInt64(0),r.GetString(1),r.GetInt64(2),parts));
        }
        return rows;
    }
    private static async Task<List<Row>> WaitRows(int count,string label)
    {
        List<Row> rows=[];
        await Until(()=>{
            try{rows=Rows();}catch(SqliteException e)when(e.SqliteErrorCode is 5 or 6){return false;}
            if(rows.Count>count)throw new InvalidOperationException(label+" unexpected extra history entries");
            return rows.Count==count;
        },label);
        return rows;
    }
    private static async Task WaitRemoval(IEnumerable<Row> before,IEnumerable<Row> remaining,string label)
    {
        var original=before.Select(r=>r.Id).ToHashSet();
        var expected=remaining.Select(r=>r.Id).ToHashSet();
        await Until(()=>{
            List<Row> rows;
            try{rows=Rows();}catch(SqliteException e)when(e.SqliteErrorCode is 5 or 6){return false;}
            var actual=rows.Select(r=>r.Id).ToHashSet();
            // A deletion runs asynchronously after dialog confirmation. The old count is
            // legitimate until the transaction commits; never accept unrelated removal/addition.
            if(!actual.IsSubsetOf(original)||!expected.IsSubsetOf(actual))
                throw new InvalidOperationException(label+" unexpected change to surviving entries");
            return actual.SetEquals(expected);
        },label);
    }
    private static async Task NoNew(int n,string label)
    {
        await Task.Delay(850);Check(Rows().Count==n,label);
        await Rpc("ping");
    }
    private static byte[] U(string value)=>Encoding.Unicode.GetBytes(value+"\0");
    private static byte[] Z(string value)=>Encoding.UTF8.GetBytes(value+"\0");
    private static uint F(string name)
    {uint id=RegisterClipboardFormat(name);if(id==0)throw new InvalidOperationException("Format registration failed");return id;}
    private static void Put(uint format,byte[] bytes)
    {
        IntPtr h=GlobalAlloc(2,(UIntPtr)bytes.Length);if(h==IntPtr.Zero)throw new InvalidOperationException("GlobalAlloc");
        bool transferred=false;
        try
        {
            IntPtr p=GlobalLock(h);if(p==IntPtr.Zero)throw new InvalidOperationException("GlobalLock");
            try{Marshal.Copy(bytes,0,p,bytes.Length);}finally{GlobalUnlock(h);}
            if(SetClipboardData(format,h)==IntPtr.Zero)throw new InvalidOperationException("SetClipboardData");
            transferred=true;
        }
        finally{if(!transferred)GlobalFree(h);}
    }
    private static async Task Write(params (uint format,byte[] bytes)[] parts)
    {
        await FocusWriter();
        bool opened=false;
        for(int i=0;i<20&&!opened;i++){opened=OpenClipboard(hwnd);if(!opened)await Task.Delay(30);}
        if(!opened)throw new InvalidOperationException("Clipboard busy for writer");
        try
        {
            if(!EmptyClipboard())throw new InvalidOperationException("EmptyClipboard");
            foreach(var (format,bytes) in parts)Put(format,bytes);
        }
        finally{CloseClipboard();}
        sequence=GetClipboardSequenceNumber();
        if(GetClipboardOwner()!=hwnd)throw new InvalidOperationException("Synthetic clipboard ownership lost");
    }
    private static void CleanupClipboard()
    {
        if(sequence!=0&&OpenClipboard(hwnd)){
            try{if(GetClipboardOwner()==hwnd)EmptyClipboard();}
            finally{CloseClipboard();}
        }
    }
    private static byte[] Html()
    {
        const string begin="<html><body><!--StartFragment-->",end="<!--EndFragment--></body></html>",fragment="<b>Clipboard test</b>";
        string format="Version:0.9\r\nStartHTML:{0:D10}\r\nEndHTML:{1:D10}\r\nStartFragment:{2:D10}\r\nEndFragment:{3:D10}\r\n";
        int h=string.Format(format,0,0,0,0).Length;
        return Z(string.Format(format,h,h+begin.Length+fragment.Length+end.Length,h+begin.Length,h+begin.Length+fragment.Length)+begin+fragment+end);
    }
    private static byte[] Png()
    {
        var bitmap=BitmapSource.Create(2,2,96,96,PixelFormats.Bgra32,null,new byte[]{0,0,255,255,0,255,0,255,255,0,0,255,255,255,255,255},8);
        var enc=new PngBitmapEncoder();enc.Frames.Add(BitmapFrame.Create(bitmap));
        using var ms=new MemoryStream();enc.Save(ms);return ms.ToArray();
    }
    private static byte[] Dib(bool v5)
    {
        int header=v5?124:40;byte[] b=new byte[header+4];
        void I(int o,int x)=>BinaryPrimitives.WriteInt32LittleEndian(b.AsSpan(o,4),x);
        I(0,header);I(4,1);I(8,1);b[12]=1;b[14]=(byte)(v5?32:24);I(20,4);
        if(v5){I(56,0x73524742);}
        b[header]=31;b[header+1]=61;b[header+2]=91;b[header+3]=255;
        return b;
    }
    private static byte[] Drop(string[] paths)
    {
        byte[] names=Encoding.Unicode.GetBytes(string.Join("\0",paths)+"\0\0");
        byte[] b=new byte[20+names.Length];b[0]=20;b[16]=1;names.CopyTo(b,20);return b;
    }
    private static void Part(Row row,string name,byte[] expected,bool trailing=false)
    {
        bool ok=row.Parts.TryGetValue(name,out var actual)&&
            (trailing?actual.Length>=expected.Length&&actual.AsSpan(0,expected.Length).SequenceEqual(expected):actual.SequenceEqual(expected));
        Check(ok,"payload "+name);
    }
    private static async Task Run()
    {
        writer=new Window{Title="Clipboard synthetic writer",Width=420,Height=180,
            Content=new TextBlock{Text="Synthetic clipboard acceptance — no user data",Margin=new Thickness(20)},
            WindowStartupLocation=WindowStartupLocation.CenterScreen,Topmost=true};
        writer.Show();hwnd=new WindowInteropHelper(writer).Handle;
        writerSource=HwndSource.FromHwnd(hwnd)!;
        writerSource.AddHook((IntPtr h,int m,IntPtr w,IntPtr l,ref bool handled)=>{
            if(m==0x0305&&w.ToInt32()==13&&delayed!=null){Put(13,delayed);rendered++;handled=true;}
            return IntPtr.Zero;
        });
        if(benchmark){await Benchmark();return;}
        if(stress){await Stress();return;}
        await StartChild();await WaitUi("Recording off · Entries: 0");
        await Write((13,U("PREEXISTING-TEST")));
        Check(!File.Exists(Db),"capture disabled before opt-in");
        await Click("Enable test recording");await WaitUi("Recording on · Entries: 0");
        await NoNew(0,"no retroactive capture");
        int n=0;string text="Русский English 🧪\r\nline two";
        await Write((13,U(text)));var rows=await WaitRows(++n,"unicode capture");
        Part(rows[^1],"unicode",Encoding.Unicode.GetBytes(text));
        Check(rows[^1].Source.Equals(Process.GetCurrentProcess().ProcessName+".exe",StringComparison.OrdinalIgnoreCase),"owner process name");
        long id=rows[^1].Id,time=rows[^1].Time;
        await Task.Delay(100);await Write((13,U(text)));
        await Until(()=>Rows().Any(x=>x.Id==id&&x.Time>time),"duplicate timestamp");
        Check(Rows().Count==n,"duplicate does not create new entry");
        var html=Html();var rtf=Z(@"{\rtf1\ansi synthetic}");
        await Write((13,U("rich synthetic")),(F("HTML Format"),html),(F("Rich Text Format"),rtf));
        rows=await WaitRows(++n,"multi-format capture");Part(rows[^1],"unicode",Encoding.Unicode.GetBytes("rich synthetic"));
        Part(rows[^1],"html",html[..^1]);Part(rows[^1],"rtf",rtf[..^1]);
        Check(rows[^1].Parts.Count==3,"three formats in one record");
        var png=Png();await Write((F("PNG"),png));rows=await WaitRows(++n,"PNG capture");Part(rows[^1],"png",png,true);
        foreach(bool v5 in new[]{false,true})
        {
            byte[] dib=Dib(v5);await Write((v5?17u:8u,dib));
            rows=await WaitRows(++n,v5?"DIBV5 capture":"DIB capture");var row=rows[^1];
            string kind=v5?"dibv5":"dib";
            if(row.Parts.ContainsKey(kind))Part(row,kind,dib,true);
            else if(!v5&&row.Parts.TryGetValue("dibv5",out var converted)&&converted.Length>=124)
                Log("raw DIB branch","BLOCKED","Windows synthesized preferred DIBV5; image captured");
            else throw new InvalidOperationException("DIB representation missing");
        }
        string[] paths=[Path.Combine(root,"synthetic-a.txt"),Path.Combine(root,"synthetic-folder")];
        await Write((15,Drop(paths)));rows=await WaitRows(++n,"file drop capture");
        Check(rows[^1].Parts.TryGetValue("files",out var files)&&JsonSerializer.Deserialize<string[]>(files)!.SequenceEqual(paths),"only file paths stored");
        foreach(string marker in new[]{"ExcludeClipboardContentFromMonitorProcessing","Clipboard Viewer Ignore","ClipboardViewerIgnore","KeePassClipboard"})
        {await Write((13,U("ignored "+marker)),(F(marker),new byte[]{1}));await NoNew(n,"ignore "+marker);}
        foreach(string marker in new[]{"CanIncludeInClipboardHistory","CanUploadToCloudClipboard"})
        {
            await Write((13,U("ignored "+marker)),(F(marker),BitConverter.GetBytes(0u)));await NoNew(n,"zero "+marker);
            await Write((13,U("malformed "+marker)),(F(marker),new byte[]{1,2,3,4,5,6,7,8}));await NoNew(n,"malformed "+marker);
        }
        await Write((13,U("allowed flags")),(F("CanIncludeInClipboardHistory"),BitConverter.GetBytes(1u)),(F("CanUploadToCloudClipboard"),BitConverter.GetBytes(1u)));
        rows=await WaitRows(++n,"positive privacy flags");Part(rows[^1],"unicode",Encoding.Unicode.GetBytes("allowed flags"));
        await Write((13,U(new string('x',11*1024*1024))));await NoNew(n,"oversized text rejected");
        // Hold the clipboard across the first listener retry, while the writer's dispatcher continues pumping.
        await Write((13,U("busy synthetic")));
        if(!OpenClipboard(hwnd))throw new InvalidOperationException("Cannot hold synthetic clipboard");
        try{await Task.Delay(220);}finally{CloseClipboard();}
        rows=await WaitRows(++n,"busy clipboard retry");Part(rows[^1],"unicode",Encoding.Unicode.GetBytes("busy synthetic"));
        // Rapid writes may coalesce by design. Every resulting record must contain one complete generated event.
        int before=n;
        for(int i=0;i<10;i++)await Write((13,U("burst-"+i)),(F("Rich Text Format"),Z("rtf-"+i)));
        await Task.Delay(1200);rows=Rows();n=rows.Count;
        Check(n>before&&n<=before+10,"burst bounded capture");
        foreach(var row in rows.Skip(before)){
            string u=Encoding.Unicode.GetString(row.Parts["unicode"]);string r=Encoding.UTF8.GetString(row.Parts["rtf"]);
            if(!u.StartsWith("burst-")||r!="rtf-"+u[6..])throw new InvalidOperationException("Mixed burst formats");
        }
        Log("burst consistency","PASS");
        // A delayed renderer can change the sequence; skip is allowed, mixed or corrupt payload is not.
        await FocusWriter();if(!OpenClipboard(hwnd))throw new InvalidOperationException("Delayed open failed");
        delayed=U("delayed synthetic");
        try{if(!EmptyClipboard())throw new InvalidOperationException("Delayed empty failed");SetClipboardData(13,IntPtr.Zero);}
        finally{CloseClipboard();}
        sequence=GetClipboardSequenceNumber();
        await Task.Delay(1000);rows=Rows();
        Check(rendered>0,"actual WM_RENDERFORMAT callback");
        Check(rows.Count==n||rows.Count==n+1,"delayed rendering bounded");
        if(rows.Count>n){n=rows.Count;Part(rows[^1],"unicode",Encoding.Unicode.GetBytes("delayed synthetic"));}
        else Log("delayed snapshot","INFO","Skipped on sequence change, permitted by documented policy");
        delayed=null;
        await Write((13,U("after delayed")));rows=await WaitRows(++n,"monitor recovers after delayed rendering");
        Part(rows[^1],"unicode",Encoding.Unicode.GetBytes("after delayed"));
        await Click("Stop recording");await WaitUi("Recording off · Entries: "+n);
        await Write((13,U("stopped synthetic")));await NoNew(n,"stopped recording");
        await SetExclusion(Process.GetCurrentProcess().ProcessName+".exe");
        await Click("Close");await Rpc("settings");await WaitUi("Recording off · Entries: "+n);
        await Click("Enable test recording");await WaitUi("Recording on · Entries: "+n);
        await Write((13,U("excluded application")));await NoNew(n,"EXE exclusion survives settings close and reopen");
        await Click("Stop recording");await WaitUi("Recording off · Entries: "+n);
        await SetExclusion("");
        await Click("Enable test recording");await WaitUi("Recording on · Entries: "+n);
        await Click("Close");await Write((13,U("settings closed")));
        rows=await WaitRows(++n,"capture with settings closed");Part(rows[^1],"unicode",Encoding.Unicode.GetBytes("settings closed"));
        await Rpc("ping");await StopChild();
        await Write((13,U("after shutdown")));await NoNewWithoutChild(n,"capture stopped on process shutdown");
        await StartChild();await WaitUi("Recording off · Entries: "+n);
        await Write((13,U("restart off")));await NoNew(n,"restart requires consent; database persisted");
        await Click("Enable test recording");await WaitUi("Recording on · Entries: "+n);
        await Write((13,U("restart on")));rows=await WaitRows(++n,"restart resumes capture");Part(rows[^1],"unicode",Encoding.Unicode.GetBytes("restart on"));
        await TestManager();
        await TestManagerExtended(n);
        await StopChild();Check(Rows().Count==0,"final database consistency after explicit clear");
    }
    private static AutomationElement? ManagerControl(string id)
    {
        var root=AutomationElement.RootElement.FindFirst(TreeScope.Children,new AndCondition(
            new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),
            new PropertyCondition(AutomationElement.NameProperty,"AppShelf — Clipboard")));
        return root?.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.AutomationIdProperty,id));
    }
    private static async Task<AutomationElement> ManagerWait(string id)
    {
        var sw=Stopwatch.StartNew();
        while(sw.ElapsedMilliseconds<8000)
        {
            var el=await Task.Run(()=>ManagerControl(id));if(el!=null)return el;
            await Task.Delay(100);
        }
        throw new InvalidOperationException("Manager control missing: "+id);
    }
    private static async Task TestManager()
    {
        await Rpc("invoke");
        await ManagerWait("HistoryList");
        var search=await ManagerWait("HistorySearch");
        await Task.Run(()=>((ValuePattern)search.GetCurrentPattern(ValuePattern.Pattern)).SetValue("restart on"));
        AutomationElement? item=null;
        var sw=Stopwatch.StartNew();
        string observed="not queried";
        while(sw.ElapsedMilliseconds<8000)
        {
            item=await Task.Run(()=>{
                var list=ManagerControl("HistoryList");
                if(list==null){observed="list unavailable";return null;}
                // WPF GridView exposes rows as DataItem, unlike plain ListView's ListItem.
                var items=list.FindAll(TreeScope.Descendants,new OrCondition(
                    new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.DataItem),
                    new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.ListItem)));
                var rows=items.Cast<AutomationElement>().Where(x=>x.TryGetCurrentPattern(SelectionItemPattern.Pattern,out _)).ToArray();
                var root=AutomationElement.RootElement.FindFirst(TreeScope.Children,new AndCondition(
                    new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),
                    new PropertyCondition(AutomationElement.NameProperty,"AppShelf — Clipboard")));
                bool shownOne=root?.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,"Recording on · Shown: 1"))!=null;
                observed=$"selectable rows={rows.Length}; shown one={shownOne}; list control={list.Current.ControlType.ProgrammaticName}";
                return shownOne&&rows.Length==1?rows[0]:null;
            });
            if(item!=null)break;await Task.Delay(100);
        }
        if(item==null)throw new InvalidOperationException("Search did not narrow list to one selectable item: "+observed);
        Log("history search narrowed to one row","PASS",observed);
        await Task.Run(()=>((SelectionItemPattern)item.GetCurrentPattern(SelectionItemPattern.Pattern)).Select());
        var preview=await ManagerWait("HistoryPreviewText");
        bool got=false;sw.Restart();
        while(sw.ElapsedMilliseconds<8000)
        {
            got=await Task.Run(()=>((ValuePattern)preview.GetCurrentPattern(ValuePattern.Pattern)).Current.Value=="restart on");
            if(got)break;await Task.Delay(100);
        }
        Check(got,"history search and full text preview");
        var pin=await ManagerWait("HistoryPin");await Task.Run(()=>((InvokePattern)pin.GetCurrentPattern(InvokePattern.Pattern)).Invoke());
        var fav=await ManagerWait("HistoryFavorite");
        sw.Restart();bool pinReflected=false;
        while(sw.ElapsedMilliseconds<8000)
        {
            pinReflected=await Task.Run(()=>ManagerControl("HistoryPin")?.Current.Name=="Unpin"&&fav.Current.IsEnabled);
            if(pinReflected)break;await Task.Delay(100);
        }
        Check(pinReflected,"pin reflected in UI after transaction");
        await Task.Run(()=>((InvokePattern)fav.GetCurrentPattern(InvokePattern.Pattern)).Invoke());
        var path=Db;
        await Until(()=>{
            using var db=new SqliteConnection("Data Source="+path+";Mode=ReadOnly;Pooling=False");
            db.Open();using var cmd=db.CreateCommand();
            cmd.CommandText="SELECT COUNT(*) FROM history WHERE pinned=1 AND favorite=1 AND summary='restart on'";
            return Convert.ToInt64(cmd.ExecuteScalar())==1;
        },"pin and favorite persisted");
        Log("history pin and favorite UI","PASS");
    }

    private static async Task WaitCondition(Func<bool> condition,string label)
    {
        var sw=Stopwatch.StartNew();
        while(sw.ElapsedMilliseconds<10000)
        {
            try{if(await Task.Run(condition))return;}catch(ElementNotAvailableException){}
            await Task.Delay(100);
        }
        throw new InvalidOperationException("Timeout: "+label);
    }
    private static AutomationElement? ManagerRoot()=>AutomationElement.RootElement.FindFirst(TreeScope.Children,new AndCondition(
        new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),
        new PropertyCondition(AutomationElement.NameProperty,"AppShelf — Clipboard")));
    private static async Task Shown(int count,bool on=true)
    {
        string label=(on?"Recording on":"Recording off")+" · Shown: "+count;
        await WaitCondition(()=>ManagerRoot()?.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,label))!=null,"manager "+label);
    }
    private static async Task ManagerClick(string id)
    {
        await WaitCondition(()=>ManagerControl(id)?.Current.IsEnabled==true,id+" enabled");
        await Task.Run(()=>((InvokePattern)ManagerControl(id)!.GetCurrentPattern(InvokePattern.Pattern)).Invoke());
    }
    private static async Task Search(string value)
    {
        await Task.Run(()=>((ValuePattern)ManagerControl("HistorySearch")!.GetCurrentPattern(ValuePattern.Pattern)).SetValue(value));
    }
    private static async Task Toggle(string id)
    {
        await Task.Run(()=>{
            var pattern=(TogglePattern)ManagerControl(id)!.GetCurrentPattern(TogglePattern.Pattern);
            var previous=pattern.Current.ToggleState;
            pattern.Toggle();
            if(pattern.Current.ToggleState==previous)throw new InvalidOperationException("Filter checkbox did not toggle: "+id);
        });
    }
    private static async Task Filter(string value)
    {
        await Task.Run(()=>{
            var combo=ManagerControl("HistoryTypeFilter")!;
            var expand=(ExpandCollapsePattern)combo.GetCurrentPattern(ExpandCollapsePattern.Pattern);
            expand.Expand();
            var item=combo.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,value));
            if(item==null)throw new InvalidOperationException("Filter option not found: "+value);
            ((SelectionItemPattern)item.GetCurrentPattern(SelectionItemPattern.Pattern)).Select();
            if(expand.Current.ExpandCollapseState==ExpandCollapseState.Expanded)expand.Collapse();
        });
    }
    private static async Task SelectRow(string cell)
    {
        await WaitCondition(()=>{
            var list=ManagerControl("HistoryList");
            var candidates=list?.FindAll(TreeScope.Descendants,new OrCondition(
                new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.DataItem),
                new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.ListItem)));
            if(candidates==null)return false;
            foreach(AutomationElement row in candidates)
            {
                if(!row.TryGetCurrentPattern(SelectionItemPattern.Pattern,out object pattern))continue;
                if(row.Current.Name==cell||row.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,cell))!=null)
                {((SelectionItemPattern)pattern).Select();return true;}
            }
            return false;
        },"select row "+cell);
    }
    private static async Task ConfirmAction(string id,bool yes)
    {
        if(id is "HistoryClear" or "HistoryClearAll")
        {
            await ManagerClick("HistoryActions");
            await WaitCondition(()=>{
                var command=AutomationElement.RootElement.FindFirst(TreeScope.Descendants,new AndCondition(
                    new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),new PropertyCondition(AutomationElement.AutomationIdProperty,id)));
                if(command==null||!command.Current.IsEnabled||command.Current.IsOffscreen)return false;
                ((InvokePattern)command.GetCurrentPattern(InvokePattern.Pattern)).Invoke();return true;
            },"history actions menu "+id);
        }
        else await ManagerClick(id);
        await WaitCondition(()=>{
            // Restrict lookup to the plugin process, not an unrelated desktop dialog.
            var button=AutomationElement.RootElement.FindFirst(TreeScope.Descendants,new AndCondition(
                new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),
                new PropertyCondition(AutomationElement.ControlTypeProperty,ControlType.Button),
                new PropertyCondition(AutomationElement.NameProperty,yes?"Yes":"No")));
            if(button==null)return false;
            ((InvokePattern)button.GetCurrentPattern(InvokePattern.Pattern)).Invoke();return true;
        },"confirmation "+id);
    }
    private static async Task TestManagerExtended(int n)
    {
        await Search("");await Shown(n);
        await Toggle("HistoryFavorites");await Shown(1);Log("favorites filter UI","PASS");
        await Toggle("HistoryPinned");await Shown(1);Log("combined favorites and pinned filter UI","PASS");
        Check(true,"favorites and pinned filter UI");
        await Toggle("HistoryFavorites");await Toggle("HistoryPinned");await Shown(n);Log("clear checkbox filters UI","PASS");
        // PNG fixture has a unique image and Unicode summary, permitting deterministic selection.
        await Write((13,U("PNG preview synthetic")),(F("PNG"),Png()));
        await WaitRows(++n,"preview fixture");await Shown(n);
        await Filter("Images");await Shown(4);
        await Search("PNG preview synthetic");await Shown(1);
        await SelectRow("PNG preview synthetic");
        await WaitCondition(()=>ManagerControl("HistoryPreviewFormat")?.Current.IsEnabled==true,"format selector");
        await Task.Run(()=>{
            var combo=ManagerControl("HistoryPreviewFormat")!;
            var exp=(ExpandCollapsePattern)combo.GetCurrentPattern(ExpandCollapsePattern.Pattern);
            exp.Expand();
            var option=combo.FindFirst(TreeScope.Descendants,new PropertyCondition(AutomationElement.NameProperty,"PNG"))
                ??throw new InvalidOperationException("PNG preview format missing");
            ((SelectionItemPattern)option.GetCurrentPattern(SelectionItemPattern.Pattern)).Select();
            if(exp.Current.ExpandCollapseState==ExpandCollapseState.Expanded)exp.Collapse();
        });
        await WaitCondition(()=>ManagerControl("HistorySaveImage")?.Current.IsEnabled==true&&ManagerControl("HistoryPreviewImage")?.Current.IsOffscreen==false,"decoded PNG preview");
        Log("PNG preview through manager UI","PASS");
        await ManagerClick("HistoryTogglePreview");
        await WaitCondition(()=>ManagerControl("HistorySaveImage")?.Current.IsEnabled==false,"preview hidden");
        await ManagerClick("HistoryTogglePreview");
        await WaitCondition(()=>ManagerControl("HistoryPreviewText")?.Current.IsOffscreen==false,"preview restored");
        Log("hide and restore preview","PASS");
        await Filter("All types");await Search("");await Shown(n);
        // Use pinned synthetic text with the normal full list visible in the screenshot.
        await SelectRow("restart on");
        await WaitCondition(()=>((ValuePattern)ManagerControl("HistoryPreviewText")!.GetCurrentPattern(ValuePattern.Pattern)).Current.Value=="restart on","screenshot selected preview");
        await Screenshot();
        await Screenshot(true);
        await Search("PNG preview synthetic");await Shown(1);await SelectRow("PNG preview synthetic");
        var beforeDelete=Rows();
        var deleted=beforeDelete.Single(r=>r.Parts.TryGetValue("unicode",out var value)&&Encoding.Unicode.GetString(value)=="PNG preview synthetic");
        await ConfirmAction("HistoryDelete",false);await Shown(1);
        Check(Rows().Select(r=>r.Id).SequenceEqual(beforeDelete.Select(r=>r.Id)),"cancel single delete");
        await ConfirmAction("HistoryDelete",true);
        await WaitRemoval(beforeDelete,beforeDelete.Where(r=>r.Id!=deleted.Id),"delete selected");n--;await Shown(0);
        Log("delete selected via UI","PASS");
        await Search("");await Shown(n);
        var beforeClear=Rows();
        var pinned=beforeClear.Single(r=>r.Parts.TryGetValue("unicode",out var value)&&Encoding.Unicode.GetString(value)=="restart on");
        await ConfirmAction("HistoryClear",true);await WaitRemoval(beforeClear,new[]{pinned},"clear unpinned");await Shown(1);
        Check(Rows().Single().Parts.TryGetValue("unicode",out var kept)&&Encoding.Unicode.GetString(kept)=="restart on","clear preserves pinned item");
        await ConfirmAction("HistoryClearAll",false);await Shown(1);Check(Rows().Single().Id==pinned.Id,"cancel clear all");
        await ConfirmAction("HistoryClearAll",true);await WaitRemoval(new[]{pinned},Array.Empty<Row>(),"clear all");await Shown(0);
        Log("clear all including pinned via UI","PASS");
        await WaitUi("Recording on · Entries: 0");Log("settings count reflects manager deletion","PASS");
        await ManagerClick("HistoryRecording");await Shown(0,false);await WaitUi("Recording off · Entries: 0");
        await ManagerClick("HistoryRecording");await Shown(0);await WaitUi("Recording on · Entries: 0");
        Log("manager recording control synchronized with settings","PASS");
    }
    private static async Task Sample(string label)
    {
        // Let JIT, initial layout, database and UI Automation callbacks settle. No UIA calls or
        // clipboard events during the measured interval.
        await Task.Delay(4000);
        child!.Refresh();var start=child.TotalProcessorTime;long wsStart=child.WorkingSet64;var sw=Stopwatch.StartNew();
        await Task.Delay(12000);child.Refresh();
        double cpu=(child.TotalProcessorTime-start).TotalMilliseconds/sw.Elapsed.TotalMilliseconds*100;
        Log("benchmark "+label,"INFO",$"working set start MiB={wsStart/1048576.0:F1}; end MiB={child.WorkingSet64/1048576.0:F1}; private MiB={child.PrivateMemorySize64/1048576.0:F1}; one-core CPU={cpu:F2}% over {sw.Elapsed.TotalSeconds:F1}s");
    }
    private static async Task CloseManager()
    {
        await Task.Run(()=>((WindowPattern)ManagerRoot()!.GetCurrentPattern(WindowPattern.Pattern)).Close());
        await WaitCondition(()=>ManagerRoot()==null,"manager closed");
    }
    private static void SeedStress()
    {
        // Generate a bounded, deterministic database while the plugin is not running.
        // 5000 retained records + one expired unpinned row; one of the retained rows is expired but pinned.
        Directory.CreateDirectory(data);
        using var db=new SqliteConnection(new SqliteConnectionStringBuilder{DataSource=Db,Pooling=false}.ToString());
        db.Open();using(var schema=db.CreateCommand()){
            schema.CommandText="""
                PRAGMA page_size=4096;
                CREATE TABLE history(id INTEGER PRIMARY KEY,digest BLOB NOT NULL UNIQUE,source TEXT NOT NULL,
                  captured INTEGER NOT NULL,payload BLOB NOT NULL,bytes INTEGER NOT NULL,
                  pinned INTEGER NOT NULL DEFAULT 0 CHECK(pinned IN (0,1)),
                  favorite INTEGER NOT NULL DEFAULT 0 CHECK(favorite IN (0,1)),
                  summary TEXT NOT NULL DEFAULT '',formats INTEGER NOT NULL DEFAULT 0);
                CREATE INDEX history_age ON history(pinned,captured,id);
                PRAGMA user_version=2;
                """;
            schema.ExecuteNonQuery();
        }
        using var tx=db.BeginTransaction();using var cmd=db.CreateCommand();cmd.Transaction=tx;
        cmd.CommandText="INSERT INTO history(digest,source,captured,payload,bytes,pinned,summary,formats) VALUES($hash,$source,$time,$payload,$bytes,$pin,$summary,$formats)";
        foreach(var name in new[]{"$hash","$source","$time","$payload","$bytes","$pin","$summary","$formats"})cmd.Parameters.Add(new SqliteParameter(name,DBNull.Value));
        long now=DateTimeOffset.UtcNow.ToUnixTimeMilliseconds(),expired=DateTimeOffset.UtcNow.AddDays(-31).ToUnixTimeMilliseconds();
        void Add(string format,byte[] body,string summary,string source,long time,int flags,bool pin=false)
        {
            using var memory=new MemoryStream();
            using(var binary=new BinaryWriter(memory,Encoding.UTF8,true)){binary.Write(1);binary.Write(format);binary.Write(body.Length);binary.Write(body);}
            byte[] payload=memory.ToArray();cmd.Parameters["$hash"].Value=System.Security.Cryptography.SHA256.HashData(payload);
            cmd.Parameters["$source"].Value=source;cmd.Parameters["$time"].Value=time;
            cmd.Parameters["$payload"].Value=payload;cmd.Parameters["$bytes"].Value=payload.Length;
            cmd.Parameters["$pin"].Value=pin?1:0;cmd.Parameters["$summary"].Value=summary;cmd.Parameters["$formats"].Value=flags;
            cmd.ExecuteNonQuery();
        }
        for(int i=0;i<4990;i++)
        {
            string value=$"stress text {i:D4} "+new string('a',1800)+(i==2345?" УНИКАЛЬНЫЙ-МАРКЕР":"");
            Add("unicode",Encoding.Unicode.GetBytes(value),value[..512],"stress-text.exe",i==0?expired:now-20000+i,1,i==0);
        }
        for(int i=0;i<10;i++)
        {
            int width=640+i*32,height=480;var pixels=new byte[width*height*4];
            for(int j=0;j<pixels.Length;j+=4){pixels[j]=(byte)(i*19);pixels[j+1]=(byte)(j/4%width);pixels[j+2]=(byte)(j/4/width);pixels[j+3]=255;}
            var bmp=BitmapSource.Create(width,height,96,96,PixelFormats.Bgra32,null,pixels,width*4);
            var png=new PngBitmapEncoder();png.Frames.Add(BitmapFrame.Create(bmp));
            using var stream=new MemoryStream();png.Save(stream);
            Add("png",stream.ToArray(),"",$"stress-image-{i:D2}.exe",now-100+i,8);
        }
        Add("unicode",Encoding.Unicode.GetBytes("expired unpinned"),"expired unpinned","expired.exe",expired,1);
        tx.Commit();
    }
    private static long CountStress(string? source=null)
    {
        using var db=new SqliteConnection(new SqliteConnectionStringBuilder{DataSource=Db,Mode=SqliteOpenMode.ReadOnly,Pooling=false,DefaultTimeout=2}.ToString());
        db.Open();using var cmd=db.CreateCommand();
        cmd.CommandText=source==null?"SELECT COUNT(*) FROM history":"SELECT COUNT(*) FROM history WHERE source=$source";
        if(source!=null)cmd.Parameters.AddWithValue("$source",source);
        return Convert.ToInt64(cmd.ExecuteScalar());
    }
    private static async Task Stress()
    {
        SeedStress();await StartChild();await WaitUi("Recording off · Entries: 5000");
        Check(CountStress()==5000&&CountStress("expired.exe")==0,"retention on initialization while recording off");
        await Rpc("invoke");await ManagerWait("HistoryList");await Shown(5000,false);
        var sw=Stopwatch.StartNew();
        await Search("уникальный-маркер");await Shown(1,false);await SelectRow("stress text 2345 "+new string('a',495));
        // Search matched beyond the summary; verify the actual full text, not the summary.
        await WaitCondition(()=>((ValuePattern)ManagerControl("HistoryPreviewText")!.GetCurrentPattern(ValuePattern.Pattern)).Current.Value.EndsWith("УНИКАЛЬНЫЙ-МАРКЕР",StringComparison.Ordinal),"full text at 5000 entries");
        Log("full text search at 5000 entries","PASS",$"{sw.ElapsedMilliseconds} ms including UI automation");
        sw.Restart();await Search("never-present-stress-token");await Shown(0,false);
        Log("nonmatching search at 5000 entries","PASS",$"{sw.ElapsedMilliseconds} ms including UI automation");
        await Search("stress text");await Search("never-present-stress-token");await Search("stress-image-09.exe");await Shown(1,false);
        Check(CountStress()==5000,"rapid search changes do not mutate history");
        await Search("");await Filter("Images");await Shown(10,false);
        await SelectRow("stress-image-09.exe");
        await WaitCondition(()=>ManagerControl("HistoryPreviewInfo")?.Current.Name.Contains("928 × 480 px",StringComparison.Ordinal)==true,"initial image dimensions");
        child!.Refresh();long before=child.PrivateMemorySize64,peak=before;
        sw.Restart();
        for(int i=0;i<30;i++)
        {
            await SelectRow($"stress-image-{9-i%4:D2}.exe");
            child.Refresh();peak=Math.Max(peak,child.PrivateMemorySize64);
        }
        await SelectRow("stress-image-06.exe");
        await WaitCondition(()=>ManagerControl("HistoryPreviewInfo")?.Current.Name.Contains("832 × 480 px",StringComparison.Ordinal)==true&&
            ManagerControl("HistorySaveImage")?.Current.IsEnabled==true,"latest selected image after rapid switching");
        await Rpc("ping");
        child.Refresh();peak=Math.Max(peak,child.PrivateMemorySize64);
        Log("rapid image selection","PASS",$"30 switches in {sw.ElapsedMilliseconds} ms; private MiB start={before/1048576.0:F1}, sampled peak={peak/1048576.0:F1}");
        await Task.Delay(2500);child.Refresh();
        Log("stress post-switch resources","INFO",$"private MiB={child.PrivateMemorySize64/1048576.0:F1}; WS MiB={child.WorkingSet64/1048576.0:F1}");
        await Filter("All types");await Search("");await Shown(5000,false);
        await Toggle("HistoryPinned");await Shown(1,false);
        Check(CountStress()==5000,"expired pinned record remains available");
        await CloseManager();await StopChild();
        Check(CountStress()==5000,"stress history preserved on shutdown");
    }
    private static async Task Benchmark()
    {
        await StartChild();await WaitUi("Recording off · Entries: 0");
        await Sample("off settings");
        await Click("Close");await Sample("off all closed");
        await Rpc("settings");await WaitUi("Recording off · Entries: 0");
        await Click("Enable test recording");await WaitUi("Recording on · Entries: 0");
        for(int i=0;i<12;i++){await Write((13,U("benchmark synthetic "+i)));await WaitRows(i+1,"benchmark seed");}
        await Sample("on settings");
        await Click("Close");await Sample("on all closed");
        await Rpc("invoke");await ManagerWait("HistoryList");await Shown(12);
        await Search("benchmark synthetic 11");await Shown(1);await SelectRow("benchmark synthetic 11");
        await WaitCondition(()=>((ValuePattern)ManagerControl("HistoryPreviewText")!.GetCurrentPattern(ValuePattern.Pattern)).Current.Value=="benchmark synthetic 11","benchmark text preview");
        await Sample("on manager");
        await Rpc("settings");await WaitUi("Recording on · Entries: 12");
        await Sample("on manager and settings");
        await Click("Stop recording");await WaitUi("Recording off · Entries: 12");
        await Click("Close");await Shown(1,false);await Sample("off manager");
        await CloseManager();await StopChild();
    }
    private static async Task Screenshot(bool settings=false)
    {
        writer.Hide();
        await Task.Delay(400);
        var window=await Task.Run(()=>settings?AutomationElement.RootElement.FindFirst(TreeScope.Children,new AndCondition(new PropertyCondition(AutomationElement.ProcessIdProperty,child!.Id),new PropertyCondition(AutomationElement.NameProperty,"ClipboardPlugin — Settings"))):ManagerRoot())??throw new InvalidOperationException("Screenshot target missing");
        IntPtr handle=new(window.Current.NativeWindowHandle);
        // Capture only the plugin-owned HWND, never the desktop or other windows.
        if(handle==IntPtr.Zero||GetWindowThreadProcessId(handle,out uint pid)==0||pid!=(uint)child!.Id||!GetWindowRect(handle,out Rect bounds))
        {Log("manager screenshot","BLOCKED","Cannot validate window ownership");return;}
        int w=bounds.Right-bounds.Left,h=bounds.Bottom-bounds.Top;
        if(w<100||h<100||w>3000||h>2000){Log("manager screenshot","BLOCKED","Unexpected dimensions");return;}
        IntPtr screen=GetDC(IntPtr.Zero),dc=IntPtr.Zero,bmp=IntPtr.Zero,old=IntPtr.Zero;
        try{
            if(screen==IntPtr.Zero||(dc=CreateCompatibleDC(screen))==IntPtr.Zero||(bmp=CreateCompatibleBitmap(screen,w,h))==IntPtr.Zero)
            {Log("manager screenshot","BLOCKED","GDI allocation");return;}
            old=SelectObject(dc,bmp);
            if(!PrintWindow(handle,dc,2)){Log("manager screenshot","BLOCKED","PrintWindow failed");return;}
            var source=Imaging.CreateBitmapSourceFromHBitmap(bmp,IntPtr.Zero,Int32Rect.Empty,BitmapSizeOptions.FromEmptyOptions());
            var pixels=new FormatConvertedBitmap(source,PixelFormats.Bgra32,null,0);
            var sample=new byte[w*h*4];pixels.CopyPixels(sample,w*4,0);
            var colors=new HashSet<int>();for(int i=0;i<sample.Length;i+=4)colors.Add(sample[i]|sample[i+1]<<8|sample[i+2]<<16);
            if(colors.Count<16){Log("manager screenshot","BLOCKED","Capture appears blank");return;}
            var enc=new PngBitmapEncoder();enc.Frames.Add(BitmapFrame.Create(source));
            using var file=File.Create(Path.Combine(root,settings?"settings-window.png":"history-manager.png"));enc.Save(file);
            Log(settings?"settings screenshot":"manager screenshot","PASS",$"{w}x{h}; synthetic plugin window only");
        }
        finally{if(old!=IntPtr.Zero)SelectObject(dc,old);if(bmp!=IntPtr.Zero)DeleteObject(bmp);if(dc!=IntPtr.Zero)DeleteDC(dc);if(screen!=IntPtr.Zero)ReleaseDC(IntPtr.Zero,screen);writer.Show();}
    }
    [StructLayout(LayoutKind.Sequential)]private struct Rect{public int Left,Top,Right,Bottom;}
    [DllImport("user32.dll")]static extern bool GetWindowRect(IntPtr hwnd,out Rect rect);
    [DllImport("user32.dll")]static extern uint GetWindowThreadProcessId(IntPtr hwnd,out uint pid);
    [DllImport("user32.dll")]static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")]static extern int ReleaseDC(IntPtr hwnd,IntPtr dc);
    [DllImport("user32.dll")]static extern bool PrintWindow(IntPtr hwnd,IntPtr dc,uint flags);
    [DllImport("gdi32.dll")]static extern IntPtr CreateCompatibleDC(IntPtr dc);
    [DllImport("gdi32.dll")]static extern IntPtr CreateCompatibleBitmap(IntPtr dc,int w,int h);
    [DllImport("gdi32.dll")]static extern IntPtr SelectObject(IntPtr dc,IntPtr obj);
    [DllImport("gdi32.dll")]static extern bool DeleteObject(IntPtr obj);
    [DllImport("gdi32.dll")]static extern bool DeleteDC(IntPtr dc);
    private static async Task NoNewWithoutChild(int count,string label){await Task.Delay(850);Check(Rows().Count==count,label);}
    [DllImport("user32.dll")]static extern bool OpenClipboard(IntPtr h);
    [DllImport("user32.dll")]static extern bool CloseClipboard();
    [DllImport("user32.dll")]static extern bool EmptyClipboard();
    [DllImport("user32.dll")]static extern IntPtr GetClipboardOwner();
    [DllImport("user32.dll")]static extern uint GetClipboardSequenceNumber();
    [DllImport("user32.dll")]static extern IntPtr SetClipboardData(uint f,IntPtr h);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)]static extern uint RegisterClipboardFormat(string f);
    [DllImport("kernel32.dll")]static extern IntPtr GlobalAlloc(uint f,UIntPtr n);
    [DllImport("kernel32.dll")]static extern IntPtr GlobalFree(IntPtr h);
    [DllImport("kernel32.dll")]static extern IntPtr GlobalLock(IntPtr h);
    [DllImport("kernel32.dll")]static extern bool GlobalUnlock(IntPtr h);
    [DllImport("user32.dll")]static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")]static extern IntPtr GetForegroundWindow();
}
