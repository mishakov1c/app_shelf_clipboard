using System.IO;
using System.Text.Json;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;

namespace ClipboardPlugin;

internal sealed class PluginSession(Application app)
{
    private const string PluginId = "mishakov1c.clipboard";
    private const string Version = "0.1.0";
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
        finally { app.Dispatcher.BeginInvoke(new Action(() => app.Shutdown())); }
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
        var window = new Window
        {
            Title = isHistory ? T("AppShelf — Буфер обмена", "AppShelf — Clipboard") : T("ClipboardPlugin — Настройки", "ClipboardPlugin — Settings"),
            Width = isHistory ? 680 : 440, Height = isHistory ? 460 : 280,
            MinWidth = 350, MinHeight = 200, Background = new SolidColorBrush(Color.FromRgb(17, 24, 39)),
            Foreground = Brushes.White, FontFamily = new FontFamily("Segoe UI"), WindowStartupLocation = WindowStartupLocation.CenterScreen
        };
        var panel = new StackPanel { Margin = new Thickness(24) };
        panel.Children.Add(new TextBlock { Text = window.Title, FontSize = 20, TextWrapping = TextWrapping.Wrap });
        panel.Children.Add(new TextBlock { Text = T("Каркас разработки 0.1.0. История, мониторинг и PIN-защита ещё не реализованы.",
            "Development scaffold 0.1.0. History, clipboard capture and PIN protection are not implemented yet."),
            Margin = new Thickness(0, 18, 0, 18), TextWrapping = TextWrapping.Wrap });
        var close = new Button { Content = T("Закрыть", "Close"), Width = 110, HorizontalAlignment = HorizontalAlignment.Left };
        close.Click += (_, _) => window.Close();
        panel.Children.Add(close);
        window.Content = panel;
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
