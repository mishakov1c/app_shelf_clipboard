using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Threading;

namespace ClipboardPlugin;

// First 0.4.0 increment: browse a bounded recent list. Clipboard writes/paste are
// intentionally not wired until the native writer and target validation have tests.
internal sealed class QuickWindow : Window
{
    private readonly string directory;
    private readonly bool english;
    private readonly Action openManager;
    private readonly TextBox search=new();
    private readonly ListView list=new();
    private readonly TextBlock status=new(){TextWrapping=TextWrapping.Wrap};
    private readonly DispatcherTimer debounce=new(){Interval=TimeSpan.FromMilliseconds(300)};
    private readonly SemaphoreSlim readGate=new(1,1);
    private CancellationTokenSource? work;
    private bool closed;
    internal IntPtr OriginalForeground{get;}
    private string T(string ru,string en)=>english?en:ru;
    private sealed record Row(string Key,string Label)
    {public override string ToString()=>Label;}
    internal QuickWindow(string directory,bool english,IntPtr originalForeground,Action openManager)
    {
        this.directory=directory;this.english=english;this.openManager=openManager;OriginalForeground=originalForeground;
        Title=T("Буфер обмена — Быстрый доступ","Clipboard — Quick access");
        Width=460;Height=500;MinWidth=340;MinHeight=300;Topmost=true;ShowInTaskbar=false;
        WindowStartupLocation=WindowStartupLocation.CenterScreen;
        PluginAppearance.Apply(this);
        var panel=new DockPanel{Margin=new Thickness(12)};
        var top=new StackPanel();DockPanel.SetDock(top,Dock.Top);panel.Children.Add(top);
        top.Children.Add(new TextBlock{Text=T("Буфер обмена","Clipboard"),FontSize=20,FontWeight=FontWeights.SemiBold,Margin=new Thickness(0,0,0,8)});
        top.Children.Add(new TextBlock{Text=T("Поиск в истории","Search history"),Margin=new Thickness(0,0,0,4)});
        System.Windows.Automation.AutomationProperties.SetAutomationId(search,"QuickSearch");
        search.MaxLength=256;top.Children.Add(search);
        search.TextChanged+=(_,_)=>{work?.Cancel();debounce.Stop();debounce.Start();};
        var bottom=new StackPanel{Margin=new Thickness(0,8,0,0)};DockPanel.SetDock(bottom,Dock.Bottom);panel.Children.Add(bottom);
        bottom.Children.Add(status);
        var button=new Button{Content=T("Открыть менеджер","Open manager"),Margin=new Thickness(0,6,0,0)};
        button.Click+=(_,_)=>{Close();openManager();};bottom.Children.Add(button);
        System.Windows.Automation.AutomationProperties.SetAutomationId(list,"QuickList");
        VirtualizingPanel.SetIsVirtualizing(list,true);VirtualizingPanel.SetVirtualizationMode(list,VirtualizationMode.Recycling);
        ScrollViewer.SetCanContentScroll(list,true);list.Margin=new Thickness(0,8,0,0);panel.Children.Add(list);
        Content=panel;
        PreviewKeyDown+=(_,e)=>{
            if(e.Key==Key.Escape){Close();e.Handled=true;}
            else if(search.IsKeyboardFocusWithin&&e.Key==Key.Down&&list.Items.Count>0){list.SelectedIndex=0;list.Focus();(list.ItemContainerGenerator.ContainerFromIndex(0) as ListViewItem)?.Focus();e.Handled=true;}
        };
        debounce.Tick+=async (_,_)=>{debounce.Stop();await Reload();};
        Loaded+=async (_,_)=>{search.Focus();await Reload();};
        Closed+=(_,_)=>{closed=true;debounce.Stop();work?.Cancel();list.ItemsSource=null;};
    }
    private async Task Reload()
    {
        if(closed)return;
        work?.Cancel();var cts=new CancellationTokenSource();work=cts;bool entered=false;
        string query=search.Text.Trim();
        try{
            await readGate.WaitAsync(cts.Token);entered=true;
            var rows=await Task.Run(()=>{
                if(!File.Exists(Path.Combine(directory,"history.sqlite3")))return Array.Empty<HistoryEntry>();
                using var store=new HistoryStore(directory);
                return store.List(query,0,false,false,cts.Token).Take(100).ToArray();
            },cts.Token);
            if(closed||cts.IsCancellationRequested||work!=cts)return;
            list.ItemsSource=rows.Select(r=>new Row(r.Key,(string.IsNullOrWhiteSpace(r.Summary)?T("Изображение","Image"):r.Summary)+" · "+r.Source)).ToArray();
            if(list.Items.Count>0)list.SelectedIndex=0;
            status.Text=list.Items.Count==0?T("Нет записей","No entries"):T("Показано: ","Shown: ")+list.Items.Count;
        }
        catch(OperationCanceledException){}
        catch{if(!closed&&!cts.IsCancellationRequested)status.Text=T("Не удалось прочитать историю.","Could not read history.");}
        finally{if(entered)readGate.Release();if(work==cts)work=null;cts.Dispose();}
    }
}
