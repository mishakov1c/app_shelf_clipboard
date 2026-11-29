// Synthetic Windows-only benchmark. Not an AppShelf plugin; no release package.
using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using System.Text;

internal static class Probe
{
    const uint Command=0x8001, ClipboardUpdate=0x031d;
    [StructLayout(LayoutKind.Sequential)] struct Point{public int X,Y;}
    [StructLayout(LayoutKind.Sequential)] struct Msg{public nint Hwnd;public uint Message;public nuint WParam;public nint LParam;public uint Time;public Point Pt;public uint Private;}
    [UnmanagedFunctionPointer(CallingConvention.Winapi)] delegate nint WndProc(nint h,uint m,nuint w,nint l);
    [StructLayout(LayoutKind.Sequential,CharSet=CharSet.Unicode)] struct WndClass
    {public uint Style;public nint Proc;public int Cls,Wnd;public nint Instance,Icon,Cursor,Background,Menu;[MarshalAs(UnmanagedType.LPWStr)]public string Name;}
    static readonly WndProc WindowProc=Window;
    static nint Window(nint h,uint m,nuint w,nint l){if(m==0x10){ShowWindow(h,0);return 0;}return DefWindowProcW(h,m,w,l);}
    [DllImport("user32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern ushort RegisterClassW(ref WndClass c);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern nint CreateWindowExW(uint ex,string cls,string title,uint style,int x,int y,int w,int h,nint parent,nint menu,nint instance,nint param);
    [DllImport("user32.dll")] static extern nint DefWindowProcW(nint h,uint m,nuint w,nint l);
    [DllImport("user32.dll")] static extern int ShowWindow(nint h,int n);
    [DllImport("user32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern int SetWindowTextW(nint h,string text);
    [DllImport("user32.dll")] static extern int DestroyWindow(nint h);
    [DllImport("user32.dll")] static extern int GetMessageW(out Msg m,nint h,uint min,uint max);
    [DllImport("user32.dll")] static extern int TranslateMessage(ref Msg m);
    [DllImport("user32.dll")] static extern nint DispatchMessageW(ref Msg m);
    [DllImport("user32.dll")] static extern int PostMessageW(nint h,uint m,nuint w,nint l);
    [DllImport("user32.dll")] static extern int AddClipboardFormatListener(nint h);
    [DllImport("user32.dll")] static extern int RemoveClipboardFormatListener(nint h);
    [DllImport("user32.dll")] static extern nint GetClipboardOwner();
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(nint h,out uint pid);
    [DllImport("user32.dll")] static extern int OpenClipboard(nint h);
    [DllImport("user32.dll")] static extern int CloseClipboard();
    [DllImport("user32.dll")] static extern nint GetClipboardData(uint f);
    [DllImport("kernel32.dll",CharSet=CharSet.Unicode,ExactSpelling=true)] static extern nint GetModuleHandleW(string? s);
    [DllImport("kernel32.dll")] static extern nint GlobalLock(nint h);
    [DllImport("kernel32.dll")] static extern int GlobalUnlock(nint h);
    [DllImport("kernel32.dll")] static extern nuint GlobalSize(nint h);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_open([MarshalAs(UnmanagedType.LPUTF8Str)]string filename,out nint db);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_close(nint db);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_exec(nint db,[MarshalAs(UnmanagedType.LPUTF8Str)]string sql,nint callback,nint arg,nint error);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_prepare_v2(nint db,[MarshalAs(UnmanagedType.LPUTF8Str)]string sql,int len,out nint stmt,nint tail);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_step(nint s);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_finalize(nint s);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern int sqlite3_column_int(nint s,int i);
    [DllImport("winsqlite3.dll",CallingConvention=CallingConvention.Cdecl)] static extern nint sqlite3_column_text(nint s,int i);
    sealed class Store:IDisposable
    {
        nint db;
        public Store(string path){if(sqlite3_open(path,out db)!=0){Dispose();throw new Exception("open");}try{Exec("PRAGMA journal_mode=DELETE; PRAGMA secure_delete=ON; CREATE TABLE IF NOT EXISTS history(id INTEGER PRIMARY KEY, content TEXT NOT NULL UNIQUE);");}catch{Dispose();throw;}}
        public void Exec(string sql){if(sqlite3_exec(db,sql,0,0,0)!=0)throw new Exception("exec");}
        nint Prepare(string sql){if(sqlite3_prepare_v2(db,sql,-1,out nint s,0)!=0)throw new Exception("prepare");return s;}
        public (int,string) Query(string sql){nint s=Prepare(sql);try{int n=0,rc;var text=new StringBuilder();while((rc=sqlite3_step(s))==100){if(++n<=20)text.Append(Marshal.PtrToStringUTF8(sqlite3_column_text(s,0))).Append("\r\n");}if(rc!=101)throw new Exception("step");return(n,text.ToString());}finally{sqlite3_finalize(s);}}
        public int Count(){nint s=Prepare("SELECT COUNT(*) FROM history");try{if(sqlite3_step(s)!=100)throw new Exception("count");return sqlite3_column_int(s,0);}finally{sqlite3_finalize(s);}}
        public void Add(string v)=>Exec("INSERT OR IGNORE INTO history(content) VALUES('"+v.Replace("'","''")+"')");
        public void Seed(){Exec("BEGIN; DELETE FROM history;");try{for(int i=0;i<5000;i++)Add($"synthetic-{i:0000} "+new string('a',1800)+(i==2345?" unique-marker":""));Exec("COMMIT");}catch{Exec("ROLLBACK");throw;}}
        public void Dispose(){if(db!=0){sqlite3_close(db);db=0;}}
    }
    static bool Safe(string s)=>s.All(c=>char.IsAsciiLetterOrDigit(c)||c=='-'||c==' ');
    static void Capture(nint h,uint owner,Store s)
    {
        GetWindowThreadProcessId(GetClipboardOwner(),out uint pid);
        if(pid!=owner||OpenClipboard(h)==0)return;
        try{GetWindowThreadProcessId(GetClipboardOwner(),out pid);if(pid!=owner)return;nint mem=GetClipboardData(13);if(mem==0)return;nuint n=GlobalSize(mem)/2;if(n==0||n>8192)return;
            nint p=GlobalLock(mem);if(p==0)return;
            try{int len=0;while(len<(int)n&&Marshal.ReadInt16(p,len*2)!=0)len++;if(len==(int)n)return;
                string? value=Marshal.PtrToStringUni(p,len);
                if(value!=null&&value.StartsWith("APPSHELF-LAB-",StringComparison.Ordinal)&&value.Length<=4096&&Safe(value))s.Add(value);
            }finally{GlobalUnlock(mem);}
        }finally{CloseClipboard();}
    }
    static void Emit(string s){Console.WriteLine(s);Console.Out.Flush();}
    [STAThread] static int Main()
    {
        if(Environment.GetEnvironmentVariable("GITHUB_ACTIONS")!="true"||Environment.GetEnvironmentVariable("RUNNER_ENVIRONMENT")!="github-hosted"||Environment.GetEnvironmentVariable("RUNNER_OS")!="Windows")return 2;
        uint owner=uint.Parse(Environment.GetEnvironmentVariable("APPSHELF_LAB_OWNER")!);
        string path=Environment.GetEnvironmentVariable("APPSHELF_LAB_DB")!;
        nint instance=GetModuleHandleW(null);const string cls="AppShelfNativeLab";
        var wc=new WndClass{Proc=Marshal.GetFunctionPointerForDelegate(WindowProc),Instance=instance,Background=6,Name=cls};
        if(RegisterClassW(ref wc)==0)return 3;
        nint h=CreateWindowExW(0,cls,"Clipboard native lab",0x00cf0000,100,100,620,440,0,0,instance,0);
        if(h==0)return 3;
        nint edit=CreateWindowExW(0x200,"EDIT","",0x50300844,10,10,570,355,h,0,instance,0);
        if(edit==0)return 3;
        var queue=new ConcurrentQueue<string>();
        new Thread(()=>{string? line;while((line=Console.ReadLine())!=null){queue.Enqueue(line);if(PostMessageW(h,Command,0,0)==0)return;}queue.Enqueue("quit");PostMessageW(h,Command,0,0);}){IsBackground=true}.Start();
        Store? store=null;bool recording=false;
        Emit("OK ready");
        try{
            while(GetMessageW(out Msg msg,0,0,0)>0)
            {
                if(msg.Message==ClipboardUpdate&&recording&&store!=null){try{Capture(h,owner,store);}catch{}}
                if(msg.Message!=Command){TranslateMessage(ref msg);DispatchMessageW(ref msg);continue;}
                if(!queue.TryDequeue(out string? cmd))continue;
                if(cmd=="quit"){Emit("OK quit");break;}
                try{
                    string result;
                    switch(cmd){
                        case "ping":result="pong";break;
                        case "record":store??=new Store(path);if(!recording){if(AddClipboardFormatListener(h)==0)throw new Exception("listener");recording=true;}result="recording";break;
                        case "stop":if(recording){RemoveClipboardFormatListener(h);recording=false;}result="off";break;
                        case "count":result=(store?.Count()??0).ToString();break;
                        case "seed":if(recording)throw new Exception("stop first");store??=new Store(path);store.Seed();result="5000";break;
                        case "open":if(store!=null){var (_,rows)=store.Query("SELECT content FROM history ORDER BY id DESC LIMIT 20");SetWindowTextW(edit,rows);}ShowWindow(h,5);result="open";break;
                        case "close":ShowWindow(h,0);result="closed";break;
                        default:if(!cmd.StartsWith("search ",StringComparison.Ordinal)){Emit($"ERR command len={cmd.Length} utf8={Convert.ToHexString(Encoding.UTF8.GetBytes(cmd[..Math.Min(cmd.Length,32)]))}");continue;}if(!Safe(cmd[7..])||store==null)throw new Exception("command");var (n,text)=store.Query("SELECT content FROM history WHERE instr(content,'"+cmd[7..]+"')>0 ORDER BY id DESC");SetWindowTextW(edit,text);result=n.ToString();break;
                    }
                    Emit("OK "+result);
                }catch(Exception){Emit("ERR operation");}
            }
        }finally{if(recording)RemoveClipboardFormatListener(h);store?.Dispose();DestroyWindow(h);}
        return 0;
    }
}
