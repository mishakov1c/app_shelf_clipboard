using System.IO;
using System.Runtime.InteropServices;
using System.Windows.Interop;

namespace ClipboardPlugin;

// Owned by the WPF dispatcher. Register only one active shortcut, without a keyboard hook.
internal sealed class QuickHotkey : IDisposable
{
    internal static readonly uint[] Options=[0,0x56,0x42,0x4A,0x48];
    private const uint Modifiers=0x4000|0x0002|0x0004; // NOREPEAT | CONTROL | SHIFT
    private readonly HwndSource source;
    private readonly string path;
    private readonly Action<IntPtr> open;
    private int activeId;
    private uint desired=0x56;
    private bool registered,disposed;
    internal uint Desired=>desired;
    internal bool Registered=>registered;
    internal QuickHotkey(string directory,Action<IntPtr> open)
    {
        this.open=open;path=Path.Combine(directory,"quick-hotkey.txt");
        try{if(File.Exists(path)&&new FileInfo(path).Length<=16&&uint.TryParse(File.ReadAllText(path),out uint key)&&Options.Contains(key))desired=key;}catch{}
        source=new HwndSource(new HwndSourceParameters("ClipboardPlugin quick hotkey"){ParentWindow=new IntPtr(-3),WindowStyle=0,Width=0,Height=0});
        source.AddHook(Hook);
        activeId=0x41;
        registered=desired!=0&&RegisterHotKey(source.Handle,activeId,Modifiers,desired);
    }
    internal bool Apply(uint key)
    {
        if(disposed||!Options.Contains(key))return false;
        if(key==desired&&(registered||key==0))return true;
        int next=activeId==0x41?0x42:0x41;
        bool nextRegistered=key!=0;
        if(nextRegistered&&!RegisterHotKey(source.Handle,next,Modifiers,key))return false;
        // Persist only explicitly chosen settings. Failed writes retain the previous shortcut.
        try{
            Directory.CreateDirectory(Path.GetDirectoryName(path)!);
            File.WriteAllText(path+".tmp",key.ToString(System.Globalization.CultureInfo.InvariantCulture));
            File.Move(path+".tmp",path,true);
        }catch{
            if(nextRegistered)UnregisterHotKey(source.Handle,next);
            try{File.Delete(path+".tmp");}catch{}
            return false;
        }
        if(registered)UnregisterHotKey(source.Handle,activeId);
        desired=key;registered=nextRegistered;activeId=next;return true;
    }
    private IntPtr Hook(IntPtr hwnd,int message,IntPtr w,IntPtr l,ref bool handled)
    {
        if(message==0x0312&&registered&&w.ToInt32()==activeId)
        {
            handled=true;
            // Snapshot foreground before opening our window. The future paste action must
            // validate this target again and never infer a destination after focus changes.
            try{open(GetForegroundWindow());}catch{}
        }
        return IntPtr.Zero;
    }
    public void Dispose()
    {
        if(disposed)return;disposed=true;
        if(registered)UnregisterHotKey(source.Handle,activeId);
        registered=false;source.Dispose();
    }
    [DllImport("user32.dll",SetLastError=true)][return:MarshalAs(UnmanagedType.Bool)]
    private static extern bool RegisterHotKey(IntPtr hwnd,int id,uint modifiers,uint key);
    [DllImport("user32.dll")][return:MarshalAs(UnmanagedType.Bool)]
    private static extern bool UnregisterHotKey(IntPtr hwnd,int id);
    [DllImport("user32.dll")]private static extern IntPtr GetForegroundWindow();
}
