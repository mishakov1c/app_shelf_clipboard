using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Threading;

namespace ClipboardPlugin;

internal sealed class PluginSession(Application app)
{
    private const string PluginId = "mishakov1c.clipboard";
    private const string Version = "0.4.0";
    private ClipboardMonitor? monitor;
    private string? dataDirectory;
    private bool backgroundStarted;
    private readonly List<string> sessionExclusions=new();
    private DispatcherTimer? retention;
    private bool english;
    private Window? history, settings;
    private QuickHotkey? hotkey;
    private QuickWindow? quick;
    private string T(string ru, string en) => english ? en : ru;

    internal async Task RunAsync()
    {
        // Stdout is exclusively the AppShelf binary IPC channel. Do not log clipboard data.
        try
        {
            using Stream input = Console.OpenStandardInput();
            using Stream output = Console.OpenStandardOutput();
            bool greeted = false;
            long lastId = 0;
            while (true)
            {
                using JsonDocument? doc = await Protocol.ReadAsync(input).ConfigureAwait(false);
                if (doc is null) break;
                JsonElement request = doc.RootElement;
                Protocol.CheckObject(request);
                long id = request.GetProperty("id").GetInt64();
                if (id <= lastId || request.GetProperty("apiVersion").GetInt32() != 1)
                    throw new InvalidDataException("Invalid request envelope.");
                lastId = id;
                string? method = request.GetProperty("method").GetString();
                if (!greeted)
                {
                    if (method != "hello" || request.GetProperty("pluginId").GetString() != PluginId ||
                        request.GetProperty("pluginVersion").GetString() != Version)
                        throw new InvalidDataException("Invalid hello.");
                    string? path = request.GetProperty("dataDirectory").GetString();
                    if (string.IsNullOrWhiteSpace(path) || !Path.IsPathFullyQualified(path))
                        throw new InvalidDataException("Invalid data directory.");
                    dataDirectory = path;
                    english = request.GetProperty("locale").GetString()?.StartsWith("en", StringComparison.OrdinalIgnoreCase) == true;
                    await Protocol.WriteAsync(output, new { apiVersion = 1, id, ok = true,
                        pluginId = PluginId, pluginVersion = Version,
                        commands = new[] { new { id = "open", label = T("История буфера", "Clipboard history") } } }).ConfigureAwait(false);
                    greeted = true;
                    continue;
                }
                if (method == "shutdown")
                {
                    await Protocol.WriteAsync(output, new { apiVersion = 1, id, ok = true }).ConfigureAwait(false);
                    break;
                }
                if (method == "ping")
                {
                    await Protocol.WriteAsync(output, new { apiVersion = 1, id, ok = true }).ConfigureAwait(false);
                    continue;
                }
                if (method == "startBackground" && !backgroundStarted)
                {
                    await app.Dispatcher.InvokeAsync(() => {
                        monitor=new ClipboardMonitor(dataDirectory!);
                        _=monitor.InitializeAsync();
                        hotkey=new QuickHotkey(dataDirectory!,ShowQuick);
                        retention=new DispatcherTimer{Interval=TimeSpan.FromHours(1)};
                        retention.Tick+=async (_,_)=>{if(monitor?.Ready==true&&monitor.Status is "off" or "error")await monitor.MaintainAsync();};
                        retention.Start();
                    });
                    backgroundStarted = true;
                    await Protocol.WriteAsync(output, new { apiVersion = 1, id, ok = true }).ConfigureAwait(false);
                    continue;
                }
                bool openHistory = method == "invoke" && request.TryGetProperty("commandId", out var command) && command.GetString() == "open";
                if (openHistory || method == "settings")
                {
                    try
                    {
                        await app.Dispatcher.InvokeAsync(() => Show(openHistory));
                        await Protocol.WriteAsync(output, new { apiVersion = 1, id, ok = true }).ConfigureAwait(false);
                    }
                    catch (Exception)
                    {
                        await Protocol.WriteAsync(output, new { apiVersion = 1, id, ok = false,
                            error = T("Не удалось открыть окно.", "Could not open window.") }).ConfigureAwait(false);
                    }
                    continue;
                }
                await Protocol.WriteAsync(output, new { apiVersion = 1, id, ok = false,
                    error = T("Команда не поддерживается.", "Unsupported command.") }).ConfigureAwait(false);
            }
        }
        catch (Exception)
        {
            // Malformed or interrupted IPC ends this session, without writing request details to logs.
        }
        finally { _ = app.Dispatcher.BeginInvoke(new Action(() => { retention?.Stop();hotkey?.Dispose();monitor?.Dispose();app.Shutdown(); })); }
    }

    private void ShowQuick(IntPtr foreground)
    {
        if(dataDirectory==null)return;
        if(quick!=null){quick.Activate();return;}
        var window=new QuickWindow(dataDirectory,english,foreground,()=>Show(true));
        quick=window;window.Closed+=(_,_)=>quick=null;window.Show();window.Activate();
    }
    private void ToggleRecording()
    {
        if(monitor?.Ready!=true)return;
        if(monitor.Status is "starting" or "on"){monitor.Stop();return;}
        if(monitor.Status!="stopping")monitor.Start(sessionExclusions.ToArray());
    }
    private void Show(bool isHistory)
    {
        Window? existing = isHistory ? history : settings;
        if (existing != null)
        {
            if (existing.WindowState == WindowState.Minimized) existing.WindowState = WindowState.Normal;
            existing.Activate();
            return;
        }
        if (isHistory)
        {
            if(dataDirectory==null)return;
            var manager=new HistoryWindow(dataDirectory,english,()=>monitor?.Status??"off",()=>monitor?.Revision??0,()=>monitor?.Count??0,action=>{if(monitor==null)throw new InvalidOperationException();monitor.Mutate(action);},()=>monitor?.Ready==true,ToggleRecording,()=>Show(false));
            history=manager;manager.Closed+=(_,_)=>history=null;manager.Show();manager.Activate();return;
        }
        var window = new Window
        {
            Title = T("ClipboardPlugin — Настройки", "ClipboardPlugin — Settings"),
            Width = 620, Height = 690,
            MinWidth = 440, MinHeight = 350, Background = new SolidColorBrush(Color.FromRgb(17, 24, 39)),
            Foreground = Brushes.White, FontFamily = new FontFamily("Segoe UI"), WindowStartupLocation = WindowStartupLocation.CenterScreen
        };
        PluginAppearance.Apply(window);PluginAppearance.Remember(window,dataDirectory!,"settings");
        var panel=new StackPanel{Margin=new Thickness(22)};
        void Heading(string label)=>panel.Children.Add(new TextBlock{Text=label,FontSize=17,FontWeight=FontWeights.SemiBold,Margin=new Thickness(0,18,0,8)});
        void Note(string label)=>panel.Children.Add(new TextBlock{Text=label,Foreground=PluginAppearance.Brush("#A7B8CD"),TextWrapping=TextWrapping.Wrap,Margin=new Thickness(0,0,0,8)});
        panel.Children.Add(new TextBlock{Text=T("Настройки буфера обмена","Clipboard settings"),FontSize=23,FontWeight=FontWeights.SemiBold});
        Heading(T("Общие","General"));
        var status=new TextBlock{Margin=new Thickness(0,0,0,10),TextWrapping=TextWrapping.Wrap};panel.Children.Add(status);
        var toggle=new Button{HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(0,0,0,6)};
        toggle.Click+=(_,_)=>ToggleRecording();
        panel.Children.Add(toggle);
        Heading(T("Горячая клавиша","Hotkey"));
        var choices=new ComboBox{Width=200,HorizontalAlignment=HorizontalAlignment.Left};
        string Label(uint key)=>key==0?T("Выключена","Disabled"):"Ctrl+Shift+"+(char)key;
        foreach(uint key in QuickHotkey.Options)choices.Items.Add(Label(key));
        choices.SelectedIndex=Array.IndexOf(QuickHotkey.Options,hotkey?.Desired??0x56u);
        System.Windows.Automation.AutomationProperties.SetAutomationId(choices,"QuickHotkeyChoice");
        panel.Children.Add(choices);
        var applyHotkey=new Button{Content=T("Применить сочетание","Apply hotkey"),HorizontalAlignment=HorizontalAlignment.Left,Margin=new Thickness(0,5,0,5)};
        var hotkeyStatus=new TextBlock{TextWrapping=TextWrapping.Wrap,Foreground=PluginAppearance.Brush("#A7B8CD")};
        void RefreshHotkey()=>hotkeyStatus.Text=hotkey?.Desired==0?T("Сочетание выключено","Hotkey disabled"):hotkey?.Registered==true?T("Сочетание активно","Hotkey registered"):T("Сочетание недоступно. Выберите другое.","Hotkey unavailable. Choose another.");
        applyHotkey.Click+=(_,_)=>{
            if(hotkey==null||choices.SelectedIndex<0)return;
            if(!hotkey.Apply(QuickHotkey.Options[choices.SelectedIndex])){hotkeyStatus.Text=T("Не удалось применить сочетание; прежнее сохранено.","Could not apply hotkey; previous setting retained.");return;}
            RefreshHotkey();
        };
        panel.Children.Add(applyHotkey);panel.Children.Add(hotkeyStatus);RefreshHotkey();
        Heading(T("Хранение истории","History storage"));
        Note(T("До 5000 записей · 30 дней · 20 МиБ на запись. Закреплённые записи не удаляются по сроку хранения.",
            "Up to 5000 entries · 30 days · 20 MiB per entry. Pinned entries do not expire."));
        Note(T("Лимит базы: 248 МиБ, резерв под журнал транзакций входит в общий бюджет 512 МиБ. Изменение лимитов будет доступно позже.",
            "Database limit: 248 MiB, with rollback journal reserve within the 512 MiB budget. Editable limits will come later."));
        Heading(T("Конфиденциальность","Privacy"));
        Note(T("Разработка 0.4.0. Запись только после явного включения; история не зашифрована.",
            "Development 0.4.0. Recording requires explicit consent; history is not encrypted."));
        Note(T("Известные менеджеры паролей и системные маркеры исключаются автоматически. Не все секреты можно распознать.",
            "Known password managers and system privacy markers are excluded automatically. Not all secrets can be detected."));
        Heading(T("Исключения приложений","Application exclusions"));
        Note(T("Исключения действуют до завершения процесса плагина. Для изменения остановите запись.",
            "Exclusions remain active until the plugin process exits. Stop recording before editing."));
        var exclusionList=new ListView{Height=90,SelectionMode=SelectionMode.Single,ItemsSource=sessionExclusions.ToArray()};
        System.Windows.Automation.AutomationProperties.SetAutomationId(exclusionList,"ExclusionList");
        panel.Children.Add(exclusionList);
        var actions=new DockPanel{Margin=new Thickness(0,8,0,4)};
        var add=new Button{Content=T("Добавить","Add"),Margin=new Thickness(5,0,0,0)};
        var browse=new Button{Content="EXE…",Margin=new Thickness(5,0,0,0)};
        var remove=new Button{Content=T("Удалить","Remove"),Margin=new Thickness(5,0,0,0)};
        foreach(var button in new[]{remove,browse,add}){DockPanel.SetDock(button,Dock.Right);actions.Children.Add(button);}
        var exclusions=new TextBox{MaxLength=260,ToolTip=T("Имя приложения, например notepad.exe","Application name, e.g. notepad.exe")};
        System.Windows.Automation.AutomationProperties.SetAutomationId(exclusions,"ExclusionInput");actions.Children.Add(exclusions);
        panel.Children.Add(actions);
        bool Editable()=>monitor?.Ready==true&&monitor.Status is "off" or "error";
        void UpdateList(){exclusionList.ItemsSource=sessionExclusions.ToArray();remove.IsEnabled=Editable()&&exclusionList.SelectedItem!=null;}
        void AddName(string value)
        {
            if(!Editable())return;
            string name=value.Trim();
            if(name.Length==0||name.Length>260||name.IndexOfAny(Path.GetInvalidFileNameChars())>=0||!name.EndsWith(".exe",StringComparison.OrdinalIgnoreCase))
            {MessageBox.Show(window,T("Укажите имя EXE без пути.","Enter an EXE name without a path."),window.Title);return;}
            if(!sessionExclusions.Contains(name,StringComparer.OrdinalIgnoreCase))sessionExclusions.Add(name);
            exclusions.Clear();UpdateList();
        }
        add.Click+=(_,_)=>AddName(exclusions.Text);
        exclusions.KeyDown+=(_,e)=>{if(e.Key==System.Windows.Input.Key.Enter){AddName(exclusions.Text);e.Handled=true;}};
        browse.Click+=(_,_)=>{var dialog=new Microsoft.Win32.OpenFileDialog{Filter="EXE (*.exe)|*.exe",CheckFileExists=true};if(dialog.ShowDialog(window)==true)AddName(Path.GetFileName(dialog.FileName));};
        remove.Click+=(_,_)=>{if(Editable()&&exclusionList.SelectedItem is string name){sessionExclusions.Remove(name);UpdateList();}};
        exclusionList.SelectionChanged+=(_,_)=>remove.IsEnabled=Editable()&&exclusionList.SelectedItem!=null;
        string? lastState=null;
        long lastCount=-1;
        bool lastAvailable=false;
        void Refresh()
        {
            string state=monitor?.Status ?? "off";
            long count=monitor?.Count??0;
            bool available=monitor?.Ready==true;
            if(state==lastState&&count==lastCount&&available==lastAvailable)return;
            lastState=state;lastCount=count;lastAvailable=available;
            string label=state switch {
                "on"=>T("Запись включена","Recording on"),"starting"=>T("Запуск","Starting"),
                "stopping"=>T("Остановка","Stopping"),"error"=>T("Ошибка: запись остановлена","Error: recording stopped"),
                _=>T("Запись выключена","Recording off") };
            status.Text=available?label+" · "+T("Записей: ","Entries: ")+count:T("Загрузка истории…","Loading history…");
            toggle.Content=state is "on" or "starting" ? T("Остановить запись","Stop recording") : T("Включить тестовую запись","Enable test recording");
            toggle.IsEnabled=available && state!="stopping";
            exclusions.IsEnabled=add.IsEnabled=browse.IsEnabled=exclusionList.IsEnabled=Editable();
            remove.IsEnabled=Editable()&&exclusionList.SelectedItem!=null;
        }
        var refresh=new DispatcherTimer { Interval=TimeSpan.FromMilliseconds(300) };
        refresh.Tick+=(_,_)=>Refresh();
        Refresh();refresh.Start();
        window.Closed+=(_,_)=>refresh.Stop();
        var close = new Button { Content = T("Закрыть", "Close"), Width = 110, HorizontalAlignment = HorizontalAlignment.Left };
        close.Click += (_, _) => window.Close();
        var layout=new DockPanel();close.Margin=new Thickness(22,6,22,12);DockPanel.SetDock(close,Dock.Bottom);layout.Children.Add(close);
        layout.Children.Add(new ScrollViewer{Content=panel,VerticalScrollBarVisibility=ScrollBarVisibility.Auto});window.Content=layout;
        window.Closed += (_, _) => settings = null;
        settings = window;
        window.Show(); window.Activate();
    }
}

internal static class Program
{
    [STAThread]
    private static void Main()
    {
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        app.Startup += (_, _) => { _ = Task.Run(new PluginSession(app).RunAsync); };
        app.Run();
    }
}
