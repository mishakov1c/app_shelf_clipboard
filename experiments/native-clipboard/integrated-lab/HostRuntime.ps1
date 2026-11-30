# Windows PowerShell 5.1 -STA; only disposable profiles, no clipboard access.
param([Parameter(Mandatory=$true)][string]$HostSourceDirectory,[Parameter(Mandatory=$true)][string]$Package)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') { throw 'Hosted Windows only.' }
if ($PSVersionTable.PSEdition -eq 'Core' -or [Threading.Thread]::CurrentThread.ApartmentState -ne 'STA') {
    throw 'Use Windows PowerShell 5.1 -STA.'
}
$root = Split-Path $PSScriptRoot -Parent
$temp = Join-Path $env:LOCALAPPDATA ('Temp\opencode\ClipboardHost-' + [guid]::NewGuid().ToString('N'))
[void][IO.Directory]::CreateDirectory($temp)
$provider = New-Object Microsoft.CSharp.CSharpCodeProvider
try {
    $package = (Resolve-Path -LiteralPath $Package).Path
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
    const string Id = "mishakov1c.clipboard.icedlab", Version = "0.0.1";
    delegate bool WindowCallback(IntPtr hwnd, IntPtr state);
    [DllImport("user32.dll")] static extern bool EnumWindows(WindowCallback callback, IntPtr state);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int count);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr hwnd, int mode);
    [DllImport("user32.dll")] static extern bool IsIconic(IntPtr hwnd);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
    static void Assert(bool value, string message) { if (!value) throw new Exception(message); }
    static bool IsUiChild(int child, int parent)
    {
        try {
            using (var p = Process.GetProcessById(child)) {
                if (p.ProcessName != "clipboard_integrated_ui") return false;
            }
            using (var q = new System.Management.ManagementObjectSearcher("SELECT ParentProcessId FROM Win32_Process WHERE ProcessId=" + child))
            using (var rows = q.Get()) {
                foreach (System.Management.ManagementObject row in rows) { using (row) { return Convert.ToInt32(row["ParentProcessId"]) == parent; } }
            }
        } catch (ArgumentException) {}
        return false;
    }
    static int[] Children(int pid)
    {
        var ids = new List<int>(); foreach (var p in Process.GetProcessesByName("clipboard_integrated_ui")) { using(p) { int id = p.Id; if (IsUiChild(id, pid)) ids.Add(id); } } return ids.ToArray();
    }
    static IntPtr Window(int pid, string title)
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hwnd, IntPtr state) {
            uint owner; GetWindowThreadProcessId(hwnd, out owner);
            if (IsWindowVisible(hwnd) && IsUiChild((int)owner, pid)) {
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
    public static void Run(string folder, string package)
    {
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
            int pid = 0; int[] finalChildren = new int[0];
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
                string history = en ? "AppShelf — Clipboard (0)" : "AppShelf — Буфер обмена (0)";
                string settings = en ? "ClipboardPlugin — Settings" : "ClipboardPlugin — Настройки";
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
                Wait(delegate { return Window(pid, history) != IntPtr.Zero && Window(pid, settings) != IntPtr.Zero; }, "Windows not opened");
                var h = Window(pid, history); var s = Window(pid, settings);
                Assert(Children(pid).Length == 2, "Expected exactly two UI child processes");
                ShowWindow(h, 6);
                Wait(delegate { return IsIconic(h); }, "History window did not minimize");
                Console.WriteLine("PASS " + locale + ": actual history minimized");
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                Wait(delegate { return Window(pid, history) == h && !IsIconic(h); }, "Reinvoke did not restore existing window");
                Console.WriteLine("PASS " + locale + ": same history window restored");
                runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
                Assert(Window(pid, settings) == s, "Settings window duplicated");
                PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero);
                PostMessage(s, 0x10, IntPtr.Zero, IntPtr.Zero);
                Wait(delegate { return Window(pid, history) == IntPtr.Zero && Window(pid, settings) == IntPtr.Zero; }, "Windows not closed");
                Wait(delegate { return Children(pid).Length == 0; }, "UI children did not exit");
                Assert(runtime.State(Id).Status == "running", "Window close stopped session");
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
                Wait(delegate { return Window(pid, history) != IntPtr.Zero && Window(pid, settings) != IntPtr.Zero; }, "Reopen failed");
                runtime.CheckHealthAsync().GetAwaiter().GetResult();
                int[] children = Children(pid);
                runtime.SetEnabledAsync(Id, false).GetAwaiter().GetResult();
                Exited(pid); foreach (int child in children) Exited(child);
                Assert(!store.List()[0].Enabled && runtime.State(Id).Status == "idle", "Disable state");
                runtime.SetEnabledAsync(Id, true).GetAwaiter().GetResult();
                runtime.InvokeAsync(Id, Version, "open").GetAwaiter().GetResult();
                pid = runtime.State(Id).ProcessId;
                Wait(delegate { return Window(pid, history) != IntPtr.Zero; }, "Final reopen failed");
                finalChildren = Children(pid); Assert(finalChildren.Length == 1, "Final child missing");
            }
            // Same disposal path used by the host at shutdown.
            Exited(pid); foreach (int child in finalChildren) Exited(child);
            string data = store.GetDataDirectory(Id);
            Assert(!Directory.Exists(data) || Directory.GetFiles(data, "*", SearchOption.AllDirectories).Length == 0,
                "Experimental probe wrote data");
            store.Remove(Id);
            Assert(store.List().Count == 0, "Uninstall failed");
            Console.WriteLine("PASS " + locale + ": trust, install disabled, enable, real child windows, restore/reopen, ping, disable, host runtime shutdown, uninstall");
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
    foreach ($ref in @('System.dll','System.Core.dll','System.Management.dll','System.Runtime.Serialization.dll','System.Xml.dll','System.IO.Compression.dll',
        "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\UIAutomationClient.dll",
        "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\UIAutomationTypes.dll",
        "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\WindowsBase.dll")) {
        [void]$parameters.ReferencedAssemblies.Add($ref)
    }
    $result = $provider.CompileAssemblyFromSource($parameters,[string[]]$sources)
    if ($result.Errors.Count) { throw ($result.Errors | Out-String) }
    $result.CompiledAssembly.GetType('ClipboardHostTests').GetMethod('Run').Invoke($null,[object[]]@([string]$temp,[string]$package))
} finally {
    $provider.Dispose()
    if (Test-Path -LiteralPath $temp) { Remove-Item -LiteralPath $temp -Recurse -Force }
}
