using System.Windows.Interop;
using System.Windows.Threading;

namespace ClipboardPlugin;

// Dedicated background STA: native delayed rendering and database work never block the WPF/IPC dispatcher.
internal sealed class ClipboardMonitor(string directory) : IDisposable
{
    private readonly object gate=new(), storageGate=new();
    private int maintenanceRunning;
    private volatile bool initialized;
    internal bool Ready=>initialized;
    internal async Task InitializeAsync()
    {
        await MaintainAsync();initialized=true;
    }
    internal async Task MaintainAsync()
    {
        if(Interlocked.Exchange(ref maintenanceRunning,1)!=0)return;
        try{await Task.Run(()=>{
            lock(storageGate){
                if(!System.IO.File.Exists(System.IO.Path.Combine(directory,"history.sqlite3")))return;
                using var store=new HistoryStore(directory);store.Maintain(DateTimeOffset.UtcNow);Publish(store);
            }
        });}
        catch{if(status=="off")status="error";}
        finally{Interlocked.Exchange(ref maintenanceRunning,0);}
    }
    private void Publish(HistoryStore store)
    {Interlocked.Exchange(ref count,store.Count());Interlocked.Increment(ref revision);}
    internal void Mutate(Action<HistoryStore> action)
    {
        lock(storageGate){
            if(!System.IO.File.Exists(System.IO.Path.Combine(directory,"history.sqlite3")))return;
            using var store=new HistoryStore(directory);action(store);Publish(store);
        }
    }
    private CancellationTokenSource? stop;
    private Dispatcher? worker;
    private volatile string status="off";
    private long count,revision;
    internal long Revision => Interlocked.Read(ref revision);
    internal string Status => status;
    internal long Count => Interlocked.Read(ref count);
    internal bool Start(IEnumerable<string> extra)
    {
        lock(gate)
        {
            if(stop!=null||!initialized) return false;
            var exclusions=new HashSet<string>(extra,StringComparer.OrdinalIgnoreCase)
            { "KeePass.exe","KeePassXC.exe","1Password.exe","Bitwarden.exe","ClipboardPlugin.exe" };
            stop=new CancellationTokenSource();
            var token=stop.Token;
            status="starting";
            var thread=new Thread(()=>Run(token,exclusions)){IsBackground=true,Name="Clipboard monitor STA"};
            thread.SetApartmentState(ApartmentState.STA);
            thread.Start(); return true;
        }
    }
    internal void Stop()
    {
        lock(gate)
        {
            if(stop==null) return;
            status="stopping"; stop.Cancel();
            worker?.BeginInvokeShutdown(DispatcherPriority.Send);
        }
    }
    private void Run(CancellationToken token, HashSet<string> excluded)
    {
        Dispatcher dispatcher=Dispatcher.CurrentDispatcher;
        HwndSource? source=null; HistoryStore? store=null; DispatcherTimer? retry=null, maintenance=null;
        uint last=0,pending=0; int attempts=0; bool registered=false, failed=false;
        void Fault() { failed=true; status="error"; dispatcher.BeginInvokeShutdown(DispatcherPriority.Send); }
        void Capture()
        {
            if(token.IsCancellationRequested) return;
            try
            {
                if(NativeClipboard.GetClipboardSequenceNumber()!=pending) return;
                if(!NativeClipboard.TryRead(source!.Handle,pending,excluded,out var clip))
                {
                    if(++attempts<5) retry!.Start(); return;
                }
                if(clip!=null && !token.IsCancellationRequested)
                {
                    lock(storageGate){
                        token.ThrowIfCancellationRequested();
                        if(!store!.Save(clip,DateTimeOffset.UtcNow,token)) { Fault(); return; }
                        Publish(store);
                    }
                }
            }
            catch(OperationCanceledException) { }
            catch { Fault(); }
        }
        IntPtr Hook(IntPtr hwnd,int message,IntPtr w,IntPtr l,ref bool handled)
        {
            if(message==NativeClipboard.UpdateMessage && !token.IsCancellationRequested)
            {
                uint sequence=NativeClipboard.GetClipboardSequenceNumber();
                if(sequence!=last && sequence!=0)
                {
                    last=pending=sequence; attempts=0;
                    retry?.Stop(); retry?.Start(); // debounce, do not read within the notification callback
                }
            }
            return IntPtr.Zero;
        }
        try
        {
            lock(gate) worker=dispatcher;
            token.ThrowIfCancellationRequested();
            lock(storageGate){
                store=new HistoryStore(directory);store.Maintain(DateTimeOffset.UtcNow);Publish(store);
            }
            retry=new DispatcherTimer(DispatcherPriority.Background,dispatcher){Interval=TimeSpan.FromMilliseconds(100)};
            retry.Tick+=(_,_)=>{retry.Stop();Capture();};
            maintenance=new DispatcherTimer(DispatcherPriority.Background,dispatcher){Interval=TimeSpan.FromHours(1)};
            maintenance.Tick+=(_,_)=>{try { if(!token.IsCancellationRequested){lock(storageGate){store.Maintain(DateTimeOffset.UtcNow);Publish(store);}} } catch { Fault(); }};
            source=new HwndSource(new HwndSourceParameters("ClipboardPlugin listener"){ParentWindow=new IntPtr(-3),WindowStyle=0,Width=0,Height=0});
            source.AddHook(Hook);
            if(!NativeClipboard.AddClipboardFormatListener(source.Handle)) throw new InvalidOperationException();
            registered=true;
            // Never capture contents already present at activation.
            last=NativeClipboard.GetClipboardSequenceNumber();
            if(!token.IsCancellationRequested) { status="on"; maintenance.Start(); Dispatcher.Run(); }
        }
        catch(OperationCanceledException) {}
        catch { failed=true; }
        finally
        {
            retry?.Stop();maintenance?.Stop();
            if(registered && source!=null) NativeClipboard.RemoveClipboardFormatListener(source.Handle);
            source?.Dispose();store?.Dispose();
            lock(gate){worker=null;stop?.Dispose();stop=null;status=failed?"error":"off";}
        }
    }
    public void Dispose()=>Stop();
}
