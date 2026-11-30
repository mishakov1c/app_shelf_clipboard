param([Parameter(Mandatory=$true)][string]$Exe, [switch]$Utf8ParentInput,
    [string]$SeedDatabase, [switch]$HelpersOnly)
$ErrorActionPreference = 'Stop'
$exePath = (Resolve-Path $Exe).Path
function Read-Exact($stream, [int]$count) {
    $buffer = New-Object byte[] $count
    $offset = 0
    while ($offset -lt $count) {
        $pending = $stream.ReadAsync($buffer, $offset, $count - $offset)
        if (-not $pending.Wait(5000)) { throw 'IPC response timeout' }
        $read = $pending.GetAwaiter().GetResult()
        if ($read -eq 0) { throw 'Unexpected EOF' }
        $offset += $read
    }
    return ,$buffer
}
function Request($process, $request) {
    $bytes = [Text.Encoding]::UTF8.GetBytes(($request | ConvertTo-Json -Compress))
    $stream = $process.StandardInput.BaseStream
    $prefix = [BitConverter]::GetBytes([uint32]$bytes.Length)
    $stream.Write($prefix,0,4); $stream.Write($bytes,0,$bytes.Length); $stream.Flush()
    $output = $process.StandardOutput.BaseStream
    $len = [BitConverter]::ToUInt32((Read-Exact $output 4),0)
    if ($len -lt 1 -or $len -gt 65536) { throw 'Invalid response length' }
    $response = [Text.Encoding]::UTF8.GetString((Read-Exact $output $len)) | ConvertFrom-Json
    if ($response.id -ne $request.id -or $response.apiVersion -ne 1) { throw 'Response envelope mismatch' }
    $allowed = if ($request.method -eq 'hello') { @('apiVersion','id','ok','pluginId','pluginVersion','commands','error') } else { @('apiVersion','id','ok','error') }
    foreach ($property in $response.PSObject.Properties.Name) {
        if ($property -notin $allowed) { throw 'Unexpected IPC result field (value suppressed)' }
    }
    if ($request.method -eq 'hello') {
        foreach ($command in $response.commands) {
            foreach ($property in $command.PSObject.Properties.Name) {
                if ($property -notin @('id','label')) { throw 'Unexpected IPC command field (value suppressed)' }
            }
        }
    }
    if (($response | ConvertTo-Json -Depth 8) -match 'SYNTHETIC_HISTORY_SENTINEL|synthetic pinned|synthetic expired') {
        throw 'History leaked over IPC (content suppressed)'
    }
    return $response
}
function Start-Plugin {
    $psi = New-Object Diagnostics.ProcessStartInfo
    $psi.FileName = $exePath; $psi.UseShellExecute = $false
    $psi.RedirectStandardInput = $true; $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true; $psi.CreateNoWindow = $true
    $originalEncoding = [Console]::InputEncoding
    try {
        if ($Utf8ParentInput) { [Console]::InputEncoding = New-Object Text.UTF8Encoding($true) }
        $parentEncoding = [Console]::InputEncoding
        try {
            [Console]::InputEncoding = New-Object Text.UTF8Encoding($false)
            $p = [Diagnostics.Process]::Start($psi)
        } finally { [Console]::InputEncoding = $parentEncoding }
    } finally { [Console]::InputEncoding = $originalEncoding }
    return $p
}
if ($HelpersOnly) { return }
. (Join-Path $PSScriptRoot 'AcceptanceHelpers.ps1')
if ($SeedDatabase) { Test-HistoryFixture (Split-Path (Resolve-Path $SeedDatabase).Path -Parent) -Seed }
foreach ($locale in @('ru-RU','en-US')) {
    $data = Join-Path $env:LOCALAPPDATA ('Temp\opencode\ClipboardProtocol-' + [Guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory $data | Out-Null
    # Disable global shortcuts in this disposable profile; never synthesize keys or clipboard events.
    [IO.File]::WriteAllText((Join-Path $data 'quick-hotkey.txt'), '0')
    if ($SeedDatabase) { Copy-Item -LiteralPath $SeedDatabase -Destination (Join-Path $data 'history.sqlite3') }
    for ($restart = 0; $restart -lt 2; $restart++) {
    $p = Start-Plugin
    try {
        $stderr = $p.StandardError.ReadToEndAsync()
        $hello = Request $p @{apiVersion=1;id=1;method='hello';pluginId='mishakov1c.clipboard';pluginVersion='0.4.0';locale=$locale;dataDirectory=$data}
        if (-not $hello.ok -or $hello.pluginId -ne 'mishakov1c.clipboard' -or $hello.pluginVersion -ne '0.4.0' -or $hello.commands[0].id -ne 'open') { throw 'Hello failed' }
        if ($locale -eq 'en-US' -and $hello.commands[0].label -ne 'Clipboard history') { throw 'English locale missing' }
        $russianLabel = -join ([char[]]@(0x418,0x441,0x442,0x43e,0x440,0x438,0x44f,0x20,0x431,0x443,0x444,0x435,0x440,0x430))
        if ($locale -eq 'ru-RU' -and $hello.commands[0].label -ne $russianLabel) { throw 'Russian locale missing' }
        if (-not (Request $p @{apiVersion=1;id=2;method='ping'}).ok) { throw 'Ping failed' }
        if (-not (Request $p @{apiVersion=1;id=3;method='startBackground'}).ok) { throw 'Background lifecycle failed' }
        if ((Request $p @{apiVersion=1;id=4;method='startBackground'}).ok) { throw 'Duplicate background start accepted' }
        if (-not (Request $p @{apiVersion=1;id=5;method='shutdown'}).ok) { throw 'Shutdown failed' }
        if (-not $p.WaitForExit(5000)) { throw 'Plugin failed to exit' }
        if ($p.ExitCode -ne 0) { throw 'Plugin shutdown was not clean' }
        if ($stderr.GetAwaiter().GetResult().Length -ne 0) { throw 'Unexpected stderr output (content suppressed)' }
        Assert-AcceptanceFiles $data -History:([bool]$SeedDatabase)
        if ($SeedDatabase) { Test-HistoryFixture $data }
        Write-Host "PASS $locale handshake, ping, background lifecycle (capture off), shutdown"
    } finally { if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }; $p.Dispose() }
    }
    # Delete only this script's generated profile, after both restarts.
    Remove-Item -LiteralPath $data -Recurse -Force
}

# No clipboard access: malformed frames/envelopes and host EOF must end the session.
foreach ($case in @('eof','zero','oversized','truncated','version','id','duplicate','before-hello')) {
    $p = Start-Plugin
    try {
        $stderr = $p.StandardError.ReadToEndAsync()
        $stream = $p.StandardInput.BaseStream
        $json = switch ($case) {
            'version' { '{"apiVersion":2,"id":1,"method":"hello"}' }
            'id' { '{"apiVersion":1,"id":0,"method":"hello"}' }
            'duplicate' { '{"apiVersion":1,"id":1,"id":2,"method":"hello"}' }
            'before-hello' { '{"apiVersion":1,"id":1,"method":"ping"}' }
            default { $null }
        }
        if ($json) {
            $bytes = [Text.Encoding]::UTF8.GetBytes($json)
            $prefix = [BitConverter]::GetBytes([uint32]$bytes.Length)
            $stream.Write($prefix,0,4); $stream.Write($bytes,0,$bytes.Length)
        } elseif ($case -ne 'eof') {
            $length = switch ($case) { 'zero' { 0 }; 'oversized' { 65537 }; 'truncated' { 100 } }
            $prefix = [BitConverter]::GetBytes([uint32]$length)
            $stream.Write($prefix,0,4)
        }
        $stream.Flush()
        $p.StandardInput.Close()
        if (-not $p.WaitForExit(5000)) { throw "Session did not end: $case" }
        if ($p.StandardOutput.BaseStream.ReadByte() -ne -1) { throw "Unexpected protocol output: $case" }
        if ($stderr.GetAwaiter().GetResult().Length -ne 0) { throw "Unexpected stderr: $case (content suppressed)" }
        Write-Host "PASS session termination: $case"
    } finally { if (-not $p.HasExited) { $p.Kill(); $p.WaitForExit() }; $p.Dispose() }
}
