# Windows PowerShell 5.1 -STA; only disposable profiles, no clipboard access.
param([Parameter(Mandatory=$true)][string]$HostSourceDirectory,[Parameter(Mandatory=$true)][string]$Package,[switch]$Candidate)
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
    // One bounded process snapshot per poll; do not invoke WMI for every desktop window.
    [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)]
    struct ProcessEntry {
        public uint Size, Usage, ProcessId;
        public UIntPtr DefaultHeap;
        public uint ModuleId, Threads, ParentProcessId;
        public int Priority;
        public uint Flags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst=260)] public string Exe;
    }
    [DllImport("kernel32.dll", SetLastError=true)] static extern IntPtr CreateToolhelp32Snapshot(uint flags, uint pid);
    [DllImport("kernel32.dll", EntryPoint="Process32FirstW", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool Process32First(IntPtr snapshot, ref ProcessEntry entry);
    [DllImport("kernel32.dll", EntryPoint="Process32NextW", CharSet=CharSet.Unicode, SetLastError=true)] static extern bool Process32Next(IntPtr snapshot, ref ProcessEntry entry);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
    [DllImport("user32.dll", SetLastError=true)] static extern IntPtr SendMessageTimeout(IntPtr hwnd, uint message, IntPtr w, IntPtr l, uint flags, uint timeout, out UIntPtr result);
    static int[] Children(int pid)
    {
        var ids = new List<int>();
        var snapshot = CreateToolhelp32Snapshot(2, 0);
        if (snapshot == new IntPtr(-1)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
        try {
            var entry = new ProcessEntry(); entry.Size = (uint)Marshal.SizeOf(typeof(ProcessEntry));
            if (!Process32First(snapshot, ref entry)) throw new System.ComponentModel.Win32Exception(Marshal.GetLastWin32Error());
            do {
                if (entry.ParentProcessId == (uint)pid && String.Equals(entry.Exe, "clipboard_integrated_ui.exe", StringComparison.OrdinalIgnoreCase))
                    ids.Add((int)entry.ProcessId);
            } while (Process32Next(snapshot, ref entry));
        } finally { CloseHandle(snapshot); }
        return ids.ToArray();
    }
    static IntPtr Window(int pid, string title)
    {
        var children = new HashSet<int>(Children(pid));
        IntPtr found = IntPtr.Zero;
        EnumWindows(delegate(IntPtr hwnd, IntPtr state) {
            uint owner; GetWindowThreadProcessId(hwnd, out owner);
            if (children.Contains((int)owner) && IsWindowVisible(hwnd)) {
                var text = new StringBuilder(512); GetWindowText(hwnd, text, text.Capacity);
                if (text.ToString() == title) { found = hwnd; return false; }
            }
            return true;
        }, IntPtr.Zero);
        return found;
    }
    static bool Responsive(IntPtr hwnd)
    {
        UIntPtr result;
        return hwnd != IntPtr.Zero && SendMessageTimeout(hwnd, 0, IntPtr.Zero, IntPtr.Zero, 3, 250, out result) != IntPtr.Zero;
    }
    static string Describe(int pid)
    {
        var children = new HashSet<int>(Children(pid));
        var windows = new List<string>();
        EnumWindows(delegate(IntPtr hwnd, IntPtr state) {
            uint owner; GetWindowThreadProcessId(hwnd, out owner);
            if (children.Contains((int)owner)) {
                var title = new StringBuilder(512); GetWindowText(hwnd, title, title.Capacity);
                windows.Add("pid=" + owner + " hwnd=" + hwnd + " visible=" + IsWindowVisible(hwnd) + " iconic=" + IsIconic(hwnd) + " title=" + title);
            }
            return true;
        }, IntPtr.Zero);
        return "host=" + pid + " children=" + String.Join(",", children.Select(i => i.ToString()).ToArray()) + " windows=[" + String.Join("; ", windows.ToArray()) + "]";
    }
    static void Wait(Func<bool> condition, string message, int timeout = 5000)
    {
        var clock = Stopwatch.StartNew();
        while (!condition()) { if (clock.ElapsedMilliseconds > timeout) throw new Exception(message); Thread.Sleep(25); }
    }
    static IntPtr Ready(int pid, string title)
    {
        var clock = Stopwatch.StartNew(); IntPtr h = IntPtr.Zero;
        while (clock.ElapsedMilliseconds < 15000) {
            h = Window(pid, title);
            if (Responsive(h)) {
                Console.WriteLine("UI ready: " + title + " elapsed=" + clock.ElapsedMilliseconds + " ms " + Describe(pid));
                return h;
            }
            Thread.Sleep(25);
        }
        throw new Exception("Window readiness timeout: " + title + " " + Describe(pid));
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
    static void Open(PluginRuntime runtime, int pid, string locale, string command)
    {
        Console.WriteLine("CASE " + locale + " invoke " + command + " host=" + pid);
        try {
            if (command == "settings") runtime.OpenSettingsAsync(Id, Version).GetAwaiter().GetResult();
            else runtime.InvokeAsync(Id, Version, command).GetAwaiter().GetResult();
        } catch (Exception e) {
            throw new Exception("Invoke " + locale + " " + command + " failed: " + Describe(pid), e);
        }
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
                manifest.Capabilities.Length == 5 && manifest.BackupFiles == null, "Unexpected manifest");
            if (manifest.Id == "mishakov1c.clipboard")
                Assert(manifest.Update != null && manifest.Update.Provider == "github" &&
                    manifest.Update.Repository == "mishakov1c/app_shelf_clipboard", "Missing canonical update source");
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
                Assert(pid > 0 && commands.Length == 2 && commands[0].Id == "open" && commands[1].Id == "quick" &&
                    commands[0].Label == (en ? "Clipboard history" : "История буфера"), "Host handshake/locale");
                string history = en ? "AppShelf — Clipboard (0)" : "AppShelf — Буфер обмена (0)";
                string settings = en ? "ClipboardPlugin — Settings" : "ClipboardPlugin — Настройки";
                Open(runtime, runtime.State(Id).ProcessId, locale, "open");
                var h = Ready(pid, history);
                Open(runtime, runtime.State(Id).ProcessId, locale, "settings");
                var s = Ready(pid, settings);
                Assert(Window(pid, history) == h, "History disappeared opening settings");
                Assert(Children(pid).Length == 2, "Expected exactly two UI child processes");
                string quick = en ? "Clipboard — Quick access" : "Буфер обмена — Быстрый доступ";
                Open(runtime, runtime.State(Id).ProcessId, locale, "quick");
                var q = Ready(pid, quick);
                Assert(Children(pid).Length == 3, "Expected quick window child");
                Open(runtime, runtime.State(Id).ProcessId, locale, "quick");
                Assert(Window(pid, quick) == q, "Quick window duplicated");
                Assert(PostMessage(q, 0x10, IntPtr.Zero, IntPtr.Zero), "Quick close post failed");
                Wait(delegate { return Children(pid).Length == 2 && Window(pid, quick) == IntPtr.Zero; }, "Quick child did not exit");
                Console.WriteLine("PASS " + locale + ": quick command, reuse, close");
                ShowWindow(h, 6);
                Wait(delegate { return IsIconic(h); }, "History window did not minimize");
                Console.WriteLine("PASS " + locale + ": actual history minimized");
                Open(runtime, runtime.State(Id).ProcessId, locale, "open");
                Wait(delegate { return Window(pid, history) == h && !IsIconic(h); }, "Reinvoke did not restore existing window");
                Console.WriteLine("PASS " + locale + ": same history window restored");
                Open(runtime, runtime.State(Id).ProcessId, locale, "settings");
                Assert(Window(pid, settings) == s, "Settings window duplicated");
                PostMessage(h, 0x10, IntPtr.Zero, IntPtr.Zero);
                PostMessage(s, 0x10, IntPtr.Zero, IntPtr.Zero);
                Wait(delegate { return Window(pid, history) == IntPtr.Zero && Window(pid, settings) == IntPtr.Zero; }, "Windows not closed");
                Wait(delegate { return Children(pid).Length == 0; }, "UI children did not exit");
                Assert(runtime.State(Id).Status == "running", "Window close stopped session");
                Open(runtime, runtime.State(Id).ProcessId, locale, "open");
                Open(runtime, runtime.State(Id).ProcessId, locale, "settings");
                Ready(pid, history); Ready(pid, settings);
                Assert(Children(pid).Length == 2, "Reopen child count");
                runtime.CheckHealthAsync().GetAwaiter().GetResult();
                int[] children = Children(pid);
                runtime.SetEnabledAsync(Id, false).GetAwaiter().GetResult();
                Exited(pid); foreach (int child in children) Exited(child);
                Assert(!store.List()[0].Enabled && runtime.State(Id).Status == "idle", "Disable state");
                runtime.SetEnabledAsync(Id, true).GetAwaiter().GetResult();
                Open(runtime, runtime.State(Id).ProcessId, locale, "open");
                pid = runtime.State(Id).ProcessId;
                Ready(pid, history);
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
    if($Candidate){$harness=$harness.Replace('const string Id = "mishakov1c.clipboard.icedlab", Version = "0.0.1";', 'const string Id = "mishakov1c.clipboard", Version = "0.5.10";')}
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
