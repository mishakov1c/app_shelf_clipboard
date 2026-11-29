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
    private const string Version = "0.3.0";
    private ClipboardMonitor? monitor;
    private string? dataDirectory;
    private bool backgroundStarted;
    private string exclusionText="";
    private DispatcherTimer? retention;
    private bool english;
    private Window? history, settings;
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
        finally { _ = app.Dispatcher.BeginInvoke(new Action(() => { retention?.Stop(); monitor?.Dispose(); app.Shutdown(); })); }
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
            var manager=new HistoryWindow(dataDirectory,english,()=>monitor?.Status??"off",()=>monitor?.Revision??0,()=>monitor?.Count??0,action=>{if(monitor==null)throw new InvalidOperationException();monitor.Mutate(action);});
            history=manager;manager.Closed+=(_,_)=>history=null;manager.Show();manager.Activate();return;
        }
        var window = new Window
        {
            Title = T("ClipboardPlugin — Настройки", "ClipboardPlugin — Settings"),
            Width = 540, Height = 440,
            MinWidth = 350, MinHeight = 200, Background = new SolidColorBrush(Color.FromRgb(17, 24, 39)),
            Foreground = Brushes.White, FontFamily = new FontFamily("Segoe UI"), WindowStartupLocation = WindowStartupLocation.CenterScreen
        };
        PluginAppearance.Apply(window);PluginAppearance.Remember(window,dataDirectory!,"settings");
        var panel = new StackPanel { Margin = new Thickness(24) };
        panel.Children.Add(new TextBlock { Text = window.Title, FontSize = 20, TextWrapping = TextWrapping.Wrap });
        panel.Children.Add(new TextBlock { Text = T("Разработка 0.3.0. Запись только после явного включения; история не зашифрована.",
            "Development 0.3.0. Recording requires explicit consent; history is not encrypted."),
            Margin = new Thickness(0, 18, 0, 12), TextWrapping = TextWrapping.Wrap });
        var status = new TextBlock { Margin = new Thickness(0, 0, 0, 10), TextWrapping = TextWrapping.Wrap };
        panel.Children.Add(status);
        TextBox? exclusions = null;
        Button? toggle = null;
        if (!isHistory)
        {
            panel.Children.Add(new TextBlock { Text = T("Дополнительные исключения EXE (через ;)", "Additional EXE exclusions (separate with ;)") });
            exclusions = new TextBox { Margin = new Thickness(0, 6, 0, 12), MaxLength = 2048, Text=exclusionText };
            exclusions.TextChanged+=(_,_)=>exclusionText=exclusions.Text;
            panel.Children.Add(exclusions);
            toggle = new Button { Width = 230, HorizontalAlignment = HorizontalAlignment.Left, Margin = new Thickness(0,0,0,12) };
            toggle.Click += (_, _) =>
            {
                if (monitor == null) return;
                if (monitor.Status is "starting" or "on") { monitor.Stop(); return; }
                if (monitor.Status == "stopping") return;
                var names = exclusions.Text.Split(';', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries);
                if (names.Any(n => n.Length > 260 || n.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0 || !n.EndsWith(".exe",StringComparison.OrdinalIgnoreCase)))
                {
                    MessageBox.Show(window,T("Укажите имена EXE без путей.","Enter EXE names without paths."),window.Title);
                    return;
                }
                // No persisted consent: capture is always off at process start.
                monitor.Start(names);
            };
            panel.Children.Add(toggle);
        }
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
            if(toggle!=null && exclusions!=null)
            {
                toggle.Content=state is "on" or "starting" ? T("Остановить запись","Stop recording") : T("Включить тестовую запись","Enable test recording");
                toggle.IsEnabled=available && state!="stopping";
                exclusions.IsEnabled=state is "off" or "error";
            }
        }
        var refresh=new DispatcherTimer { Interval=TimeSpan.FromMilliseconds(300) };
        refresh.Tick+=(_,_)=>Refresh();
        Refresh();refresh.Start();
        window.Closed+=(_,_)=>refresh.Stop();
        var close = new Button { Content = T("Закрыть", "Close"), Width = 110, HorizontalAlignment = HorizontalAlignment.Left };
        close.Click += (_, _) => window.Close();
        panel.Children.Add(close);
        window.Content = new ScrollViewer{Content=panel,VerticalScrollBarVisibility=ScrollBarVisibility.Auto};
        window.Closed += (_, _) => { if (isHistory) history = null; else settings = null; };
        if (isHistory) history = window; else settings = window;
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
