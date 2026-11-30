# Windows PowerShell 5.1 -STA; only disposable profiles, no clipboard access.
param([Parameter(Mandatory=$true)][string]$HostSourceDirectory, [string]$SeedDatabase)
$ErrorActionPreference = 'Stop'
if ($PSVersionTable.PSEdition -eq 'Core' -or [Threading.Thread]::CurrentThread.ApartmentState -ne 'STA') {
    throw 'Use Windows PowerShell 5.1 -STA.'
}
$root = Split-Path $PSScriptRoot -Parent
. (Join-Path $PSScriptRoot 'AcceptanceHelpers.ps1')
if ($SeedDatabase) { Test-HistoryFixture (Split-Path (Resolve-Path $SeedDatabase).Path -Parent) -Seed }
$dotnet = (Get-Command dotnet -ErrorAction Stop).Source
$temp = Join-Path $env:LOCALAPPDATA ('Temp\opencode\ClipboardHost-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($temp)
$provider = New-Object Microsoft.CSharp.CSharpCodeProvider
try {
    $package = Join-Path $root 'artifacts\ClipboardPlugin-0.4.0.asplugin'
    $harness = @'
using System;
using System.Collections.Generic;
using System.Linq;
using System.Diagnostics;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Automation;
using AppShelf;

public static class ClipboardHostTests
{
    const string Id = "mishakov1c.clipboard", Version = "0.4.0";
    static string verifier, dotnet;
    static void VerifyHistory(string directory)
    {
        var info = new ProcessStartInfo(dotnet, "\"" + verifier + "\" --verify-fixture \"" + directory + "\"");
        info.UseShellExecute = false; info.CreateNoWindow = true;
        info.RedirectStandardOutput = true; info.RedirectStandardError = true;
        using (var process = Process.Start(info))
        {
            var stdout = process.StandardOutput.ReadToEndAsync();
            var stderr = process.StandardError.ReadToEndAsync();
            if (!process.WaitForExit(15000)) { process.Kill(); throw new Exception("Fixture verifier timed out"); }
            Assert(process.ExitCode == 0, "Fixture payload/schema/retention verification failed (output suppressed)");
            stdout.GetAwaiter().GetResult(); stderr.GetAwaiter().GetResult();
        }
    }
    static void CheckBackup(PluginPackageStore store)
    {
        Assert(!store.BackupDataEnabled(Id), "Implicit backup consent");
        byte[] backup = store.CaptureBackup();
        Assert(backup != null && backup.Length < 4096, "Missing/oversized inventory-only backup");
        using (var input = new MemoryStream(backup))
        {
            var document = (PluginBackupDocument)new System.Runtime.Serialization.Json.DataContractJsonSerializer(
                typeof(PluginBackupDocument)).ReadObject(input);
            Assert(document.Plugins.Count == 1 && !document.Plugins[0].DataIncluded &&
                document.Plugins[0].Files.Count == 0, "Backup contains plugin data without consent");
        }
    }
    delegate bool WindowCallback(IntPtr hwnd, IntPtr state);
    [DllImport("user32.dll")] static extern bool EnumWindows(WindowCallback callback, IntPtr state);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int count);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int mode);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    static void Assert(bool value, string message) { if (!value) throw new Exception(message); }
    static IntPtr Window(int pid, string title)
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hwnd, IntPtr state) {
            uint owner; GetWindowThreadProcessId(hwnd, out owner);
            if (owner == pid) {
                var text = new StringBuilder(512); GetWindowText(hwnd, text, text.Capacity);
                if (text.ToString() == title) found = hwnd;
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    static void Wait(Func<bool> condition, string message)
    {
        var clock = Stopwatch.StartNew();
        while (!condition()) { if (clock.ElapsedMilliseconds > 5000) throw new Exception(message); Thread.Sleep(25); }
    }
    static void Exited(int pid)
    {
        try { using (var child = Process.GetProcessById(pid)) Assert(child.WaitForExit(5000), "Orphan plugin process"); }
        catch (ArgumentException) {}
    }
    static void CheckContent(IntPtr hwnd, string close, string body)
    {
        var window = AutomationElement.FromHandle(hwnd);
        Assert(window.FindFirst(TreeScope.Descendants, new PropertyCondition(AutomationElement.NameProperty, body)) != null,
            "Missing localized development notice");
        Assert(window.FindFirst(TreeScope.Descendants, new PropertyCondition(AutomationElement.NameProperty, close)) != null,
            "Missing localized close button");
    }
    public static void Run(string folder, string package, string seedDatabase, string verifierPath, string dotnetPath)
    {
        verifier = verifierPath; dotnet = dotnetPath;
        foreach (string locale in new[] { "ru-RU", "en-US" })
        {
            bool en = locale == "en-US";
            string profile = Path.Combine(folder, locale);
            var store = new PluginPackageStore(profile);
            // Declined trust must not install or execute code.
            store.Install(package, delegate { return false; });
            Assert(store.List().Count == 0, "Declined package was installed");
            store.Install(package, delegate { return true; });
            Assert(store.List().Count == 1 && !store.List()[0].Enabled, "Package not installed disabled");
            Assert(!store.BackupDataEnabled(Id), "Implicit backup consent");
            var manifest = store.ReadInstalled(Id);
            Assert(manifest.ApiVersion == 1 && manifest.Version == Version &&
                manifest.Capabilities.Length == 4 && manifest.BackupFiles == null, "Unexpected manifest");
            string data = store.GetDataDirectory(Id);
            Directory.CreateDirectory(data);
            File.WriteAllText(Path.Combine(data, "quick-hotkey.txt"), "0");
            bool seeded = !String.IsNullOrEmpty(seedDatabase);
            if (seeded) File.Copy(seedDatabase, Path.Combine(data, "history.sqlite3"));
            CheckBackup(store);
            int pid = 0;
            using (var runtime = new PluginRuntime(store, 5000, locale))
            {
                bool rejected = false;
                try { runtime.GetCommandsAsync(Id, Version).GetAwaiter().GetResult(); }
                catch { rejected = true; }
                Assert(rejected && runtime.State(Id).ProcessId == 0, "Disabled package started");
                runtime.SetEnabledAsync(Id, true).GetAwaiter().GetResult();
                Assert(runtime.State(Id).ProcessId > 0, "Background lifecycle did not start");
                var commands = runtime.GetCommandsAsync(Id, Version).GetAwaiter().GetResult();
                pid = runtime.State(Id).ProcessId;
                Assert(pid > 0 && commands.Length == 1 && commands[0].Id == "open" &&
                    commands[0].Label == (en ? "Clipboard history" : "История буфера"), "Host handshake/locale");
                string history = en ? "AppShelf — Clipboard" : "AppShelf — Буфер обмена";
                string settings = en ? "ClipboardPlugin — Settings" : "ClipboardPlugin — Настройки";
                string body = en ? "Development 0.4.0. Recording requires explicit consent; history is not encrypted."
                    : "Разработка 0.4.0. Запись только после явного включения; история не зашифрована.";
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
                Wait(delegate { return Window(pid, history) != IntPtr.Zero && Window(pid, settings) != IntPtr.Zero; }, "Windows not opened");
                var h = Window(pid, history); var s = Window(pid, settings);
                CheckContent(h, en ? "Close" : "Закрыть", body);
                CheckContent(s, en ? "Close" : "Закрыть", body);
                string off = (en ? "Recording off · Entries: " : "Запись выключена · Записей: ") + (seeded ? "2" : "0");
                Wait(delegate { return AutomationElement.FromHandle(s).FindFirst(TreeScope.Descendants,
                    new PropertyCondition(AutomationElement.NameProperty, off)) != null; }, "Recording not off on startup");
                ShowWindow(h, 6);
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                Assert(Window(pid, history) == h && !IsIconic(h), "Reinvoke did not restore existing window");
                runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
                Assert(Window(pid, settings) == s, "Settings window duplicated");
                PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero);
                PostMessage(s, 0x10, IntPtr.Zero, IntPtr.Zero);
                Wait(delegate { return Window(pid, history) == IntPtr.Zero && Window(pid, settings) == IntPtr.Zero; }, "Windows not closed");
                Assert(runtime.State(Id).Status == "running", "Window close stopped session");
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
                Wait(delegate { return Window(pid, history) != IntPtr.Zero && Window(pid, settings) != IntPtr.Zero; }, "Reopen failed");
                runtime.CheckHealthAsync().GetAwaiter().GetResult();
                runtime.SetEnabledAsync(Id, false).GetAwaiter().GetResult();
                Exited(pid);
                if (seeded) VerifyHistory(data);
                CheckBackup(store);
                Assert(!store.List()[0].Enabled && runtime.State(Id).Status == "idle", "Disable state");
                runtime.SetEnabledAsync(Id, true).GetAwaiter().GetResult();
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                pid = runtime.State(Id).ProcessId;
                runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
                Wait(delegate {
                    var window = Window(pid, settings);
                    return window != IntPtr.Zero && AutomationElement.FromHandle(window).FindFirst(TreeScope.Descendants,
                        new PropertyCondition(AutomationElement.NameProperty, off)) != null;
                }, "Recording not off after restart");
            }
            // Same disposal path used by the host at shutdown.
            Exited(pid);
            if (seeded) VerifyHistory(data);
            CheckBackup(store);
            // Closing a window now saves normal bounds; that is not recording history.
            // Permit only the two exact root placement files and validate their entire schema.
            string[] placementFiles = new[] { Path.Combine(data, "history.window.json"), Path.Combine(data, "settings.window.json") };
            foreach (string file in Directory.GetFiles(data, "*", SearchOption.AllDirectories))
                Assert(placementFiles.Contains(file, StringComparer.OrdinalIgnoreCase) ||
                    file == Path.Combine(data, "quick-hotkey.txt") ||
                    (seeded && file == Path.Combine(data, "history.sqlite3")), "Unexpected data file without explicit consent");
            Assert(File.ReadAllText(Path.Combine(data, "quick-hotkey.txt")) == "0", "Disabled shortcut setting changed");
            foreach (string file in placementFiles)
            {
                Assert(File.Exists(file) && new FileInfo(file).Length < 4096, "Missing or oversized window placement");
                var serializer = new System.Runtime.Serialization.Json.DataContractJsonSerializer(
                    typeof(Dictionary<string, double>),
                    new System.Runtime.Serialization.Json.DataContractJsonSerializerSettings { UseSimpleDictionaryFormat = true });
                using (var stream = File.OpenRead(file))
                {
                    var bounds = (Dictionary<string, double>)serializer.ReadObject(stream);
                    Assert(bounds.Count == 4 && new[] { "X", "Y", "Width", "Height" }.All(bounds.ContainsKey) &&
                        bounds.Values.All(x => !double.IsNaN(x) && !double.IsInfinity(x)) &&
                        bounds["Width"] > 0 && bounds["Height"] > 0, "Invalid placement metadata");
                }
            }
            store.Remove(Id);
            Assert(store.List().Count == 0, "Uninstall failed");
            Console.WriteLine("PASS " + locale + ": trust, install disabled, enable, real windows/content, restore/reopen, ping, disable, host runtime shutdown, uninstall");
        }
    }
}
'@
    $sources = @(
        [IO.File]::ReadAllText((Join-Path $HostSourceDirectory 'PluginProtocol.cs')),
        [IO.File]::ReadAllText((Join-Path $HostSourceDirectory 'PluginPackages.cs')),
        [IO.File]::ReadAllText((Join-Path $HostSourceDirectory 'PluginRuntime.cs')),
        $harness)
    $parameters = New-Object CodeDom.Compiler.CompilerParameters
    $parameters.GenerateInMemory = $true
    $parameters.TreatWarningsAsErrors = $true
    foreach ($ref in @('System.dll','System.Core.dll','System.Runtime.Serialization.dll','System.Xml.dll','System.IO.Compression.dll',
        "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\UIAutomationClient.dll",
        "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\UIAutomationTypes.dll",
        "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\WindowsBase.dll")) {
        [void]$parameters.ReferencedAssemblies.Add($ref)
    }
    $result = $provider.CompileAssemblyFromSource($parameters,[string[]]$sources)
    if ($result.Errors.Count) { throw ($result.Errors | Out-String) }
    $result.CompiledAssembly.GetType('ClipboardHostTests').GetMethod('Run').Invoke($null,
        [object[]]@([string]$temp,[string]$package,[string]$SeedDatabase,[string]$storageVerifier,[string]$dotnet))
} finally {
    $provider.Dispose()
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Recurse -Force }
}
