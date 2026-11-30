# Recording OFF only; no keyboard synthesis or Windows clipboard calls.
param([Parameter(Mandatory=$true)][string]$Exe, [ValidateRange(5,300)][int]$Seconds = 15, [switch]$OpenSettings)
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ProtocolSmoke.ps1') -Exe $Exe -Utf8ParentInput -HelpersOnly
. (Join-Path $PSScriptRoot 'AcceptanceHelpers.ps1')
$data = Join-Path $env:LOCALAPPDATA ('Temp\opencode\ClipboardIdle-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $data | Out-Null
[IO.File]::WriteAllText((Join-Path $data 'quick-hotkey.txt'), '0')
$p = Start-Plugin
try {
    $stderr = $p.StandardError.ReadToEndAsync()
    $version = (Get-Content -Raw (Join-Path $PSScriptRoot '..\plugin.json') | ConvertFrom-Json).version
    $hello = Request $p @{apiVersion=1;id=1;method='hello';pluginId='mishakov1c.clipboard';pluginVersion=$version;locale='en-US';dataDirectory=$data}
    if (-not $hello.ok) { throw 'Hello failed' }
    if (-not (Request $p @{apiVersion=1;id=2;method='startBackground'}).ok) { throw 'Lifecycle failed' }
    $id = 2
    if ($OpenSettings) {
        $id++
        if (-not (Request $p @{apiVersion=1;id=$id;method='settings'}).ok) { throw 'Settings failed' }
    }
    # Separate startup/JIT from the diagnostic sampling interval.
    Start-Sleep -Seconds 4
    $p.Refresh()
    $cpu = $p.TotalProcessorTime.TotalSeconds
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $maxPrivate = 0L; $maxWorking = 0L; $maxPing = 0.0; $pingCount = 0
    do {
        if ($p.WaitForExit(1000)) { throw 'Unexpected exit' }
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $id++
        if (-not (Request $p @{apiVersion=1;id=$id;method='ping'}).ok) { throw 'Ping failed' }
        $pingCount++
        $maxPing = [Math]::Max($maxPing, $timer.Elapsed.TotalMilliseconds)
        $p.Refresh()
        $maxPrivate = [Math]::Max($maxPrivate, $p.PrivateMemorySize64)
        $maxWorking = [Math]::Max($maxWorking, $p.WorkingSet64)
    } while ($clock.Elapsed.TotalSeconds -lt $Seconds)
    $elapsed = $clock.Elapsed.TotalSeconds
    $cpuDelta = $p.TotalProcessorTime.TotalSeconds - $cpu
    [pscustomobject]@{
        Recording='off'; Window=$(if ($OpenSettings) {'settings'} else {'closed'})
        SampleSeconds=[Math]::Round($elapsed,3); WarmupSeconds=4
        CpuSeconds=[Math]::Round($cpuDelta,6)
        CpuPercentOneLogicalCore=[Math]::Round(100*$cpuDelta/$elapsed,4)
        CpuPercentMachine=[Math]::Round(100*$cpuDelta/$elapsed/[Environment]::ProcessorCount,4)
        LogicalProcessors=[Environment]::ProcessorCount
        MaxPrivateBytes=$maxPrivate; MaxWorkingSetBytes=$maxWorking
        MaxPingMilliseconds=[Math]::Round($maxPing,3); PingCount=$pingCount
    } | ConvertTo-Json
    $id++
    if (-not (Request $p @{apiVersion=1;id=$id;method='shutdown'}).ok -or -not $p.WaitForExit(5000)) { throw 'Shutdown failed' }
    if ($p.ExitCode -ne 0) { throw 'Unclean shutdown' }
    Assert-AcceptanceFiles $data -Settings:$OpenSettings
    if ($stderr.GetAwaiter().GetResult().Length -ne 0) { throw 'Unexpected stderr output (content suppressed)' }
} finally {
    if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }
    $p.Dispose()
    Remove-Item -LiteralPath $data -Recurse -Force
}
