using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text.Json;

namespace ClipboardPlugin;

internal static class NativeClipboard
{
    internal const int UpdateMessage = 0x031D;
    [DllImport("user32.dll", SetLastError=true)] [return: MarshalAs(UnmanagedType.Bool)]
    internal static extern bool AddClipboardFormatListener(IntPtr hwnd);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)]
    internal static extern bool RemoveClipboardFormatListener(IntPtr hwnd);
    [DllImport("user32.dll")] internal static extern uint GetClipboardSequenceNumber();
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool OpenClipboard(IntPtr hwnd);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool CloseClipboard();
    [DllImport("user32.dll")] private static extern IntPtr GetClipboardOwner();
    [DllImport("user32.dll")] private static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] private static extern uint RegisterClipboardFormat(string name);
    [DllImport("user32.dll")] [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool IsClipboardFormatAvailable(uint format);
    [DllImport("user32.dll")] private static extern IntPtr GetClipboardData(uint format);
    [DllImport("kernel32.dll")] private static extern UIntPtr GlobalSize(IntPtr handle);
    [DllImport("kernel32.dll")] private static extern IntPtr GlobalLock(IntPtr handle);
    [DllImport("kernel32.dll")] [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GlobalUnlock(IntPtr handle);
    [DllImport("shell32.dll", CharSet=CharSet.Unicode)] private static extern uint DragQueryFile(IntPtr drop, uint index, System.Text.StringBuilder? buffer, uint length);

    private static readonly string[] IgnoreMarkers = ["ExcludeClipboardContentFromMonitorProcessing", "Clipboard Viewer Ignore", "ClipboardViewerIgnore", "KeePassClipboard"];
    internal static bool AllowsHistory(bool ignore, bool? include, bool? upload) => !ignore && include != false && upload != false;
    private static uint Registered(string name)
    {
        uint id=RegisterClipboardFormat(name);
        if (id==0) throw new InvalidOperationException("Clipboard format registration failed.");
        return id;
    }
    private static bool? Marker(string name)
    {
        uint format=Registered(name);
        if (!IsClipboardFormatAvailable(format)) return null;
        var bytes=Read(format, 4, trim:0);
        return bytes.Length==4 && BitConverter.ToUInt32(bytes,0)==1; // malformed/zero => skip
    }
    private static string? ProcessName(IntPtr hwnd)
    {
        if (hwnd==IntPtr.Zero || GetWindowThreadProcessId(hwnd,out uint pid)==0 || pid==0) return null;
        try { using var p=Process.GetProcessById((int)pid); return p.ProcessName+".exe"; }
        catch { return null; }
    }
    private static byte[] Read(uint format, int remaining, int trim)
    {
        IntPtr h=GetClipboardData(format);
        if (h==IntPtr.Zero) throw new InvalidDataException("Unavailable clipboard format.");
        ulong size=GlobalSize(h).ToUInt64();
        if (size==0 || size>(ulong)remaining) throw new InvalidDataException("Clipboard format exceeds limit.");
        IntPtr p=GlobalLock(h);
        if (p==IntPtr.Zero) throw new InvalidDataException("Cannot lock clipboard data.");
        try
        {
            int length=(int)size;
            if(trim==2)
            {
                int n=0;
                while(n+1<length && Marshal.ReadInt16(p,n)!=0) n+=2;
                if(n+1>=length) throw new InvalidDataException("Unterminated Unicode text.");
                length=n;
            }
            else if(trim==1)
            {
                int n=0; while(n<length && Marshal.ReadByte(p,n)!=0) n++;
                length=n;
            }
            var bytes=new byte[length]; Marshal.Copy(p,bytes,0,length); return bytes;
        }
        finally { GlobalUnlock(h); }
    }
    private static byte[] Paths(int remaining)
    {
        IntPtr h=GetClipboardData(15);
        if (h==IntPtr.Zero || GlobalSize(h).ToUInt64()>(ulong)remaining) throw new InvalidDataException("Invalid file drop.");
        uint count=DragQueryFile(h,uint.MaxValue,null,0);
        if(count==0 || count>1024) throw new InvalidDataException("File count out of bounds.");
        var paths=new List<string>(); long estimate=2;
        for(uint i=0;i<count;i++)
        {
            uint n=DragQueryFile(h,i,null,0);
            if(n==0 || n>32767) throw new InvalidDataException("Invalid path.");
            estimate+=6L*n+3; // conservative JSON escaping bound
            if(estimate>remaining) throw new InvalidDataException("File list exceeds limit.");
            var b=new System.Text.StringBuilder((int)n+1);
            if(DragQueryFile(h,i,b,n+1)!=n) throw new InvalidDataException("File path changed.");
            paths.Add(b.ToString());
        }
        return JsonSerializer.SerializeToUtf8Bytes(paths);
    }
    // Returns false only for a temporarily busy clipboard; all policy/format skips are terminal.
    internal static bool TryRead(IntPtr hwnd, uint expected, IReadOnlySet<string> excluded, out ClipSnapshot? snapshot)
    {
        snapshot=null;
        if(!OpenClipboard(hwnd)) return false;
        try
        {
            if(GetClipboardSequenceNumber()!=expected) return true;
            string? owner=ProcessName(GetClipboardOwner()), foreground=ProcessName(GetForegroundWindow());
            if(owner is null || excluded.Contains(owner) || (foreground is not null && excluded.Contains(foreground))) return true;
            if(IgnoreMarkers.Any(m=>IsClipboardFormatAvailable(Registered(m)))) return true;
            if(!AllowsHistory(false,Marker("CanIncludeInClipboardHistory"),Marker("CanUploadToCloudClipboard"))) return true;
            var parts=new List<ClipPart>(); int remaining=HistoryStore.MaxItem-1024;
            void Add(uint id,string format,int trim=0)
            {
                if(!IsClipboardFormatAvailable(id)) return;
                byte[] data=Read(id,remaining,trim);
                if(data.Length==0) return;
                remaining-=data.Length; parts.Add(new ClipPart(format,data));
            }
            Add(13,"unicode",2);
            Add(Registered("HTML Format"),"html",1);
            Add(Registered("Rich Text Format"),"rtf",1);
            uint png=Registered("PNG");
            if(IsClipboardFormatAvailable(png)) Add(png,"png");
            else if(IsClipboardFormatAvailable(17)) Add(17,"dibv5");
            else Add(8,"dib");
            if(IsClipboardFormatAvailable(15))
            {
                byte[] data=Paths(remaining); remaining-=data.Length; parts.Add(new ClipPart("files",data));
            }
            // Delayed rendering may change the sequence. Drop ambiguous snapshots, never mix events.
            if(parts.Count>0 && GetClipboardSequenceNumber()==expected)
                snapshot=new ClipSnapshot(owner,parts);
            return true;
        }
        catch(InvalidDataException) { return true; }
        finally { CloseClipboard(); }
    }
}
