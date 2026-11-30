# Negative controls for the privacy assertions. Memory streams only; no process/clipboard.
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'ProtocolSmoke.ps1') -Exe (Join-Path $PSHOME 'powershell.exe') -HelpersOnly
function Check-Response($response, [string]$method, [bool]$Reject) {
    $inputStream = New-Object IO.MemoryStream
    $outputStream = New-Object IO.MemoryStream
    try {
        $bytes = [Text.Encoding]::UTF8.GetBytes(($response | ConvertTo-Json -Depth 8 -Compress))
        $prefix = [BitConverter]::GetBytes([uint32]$bytes.Length)
        $outputStream.Write($prefix,0,4); $outputStream.Write($bytes,0,$bytes.Length)
        $outputStream.Position = 0
        $fake = [pscustomobject]@{
            StandardInput = [pscustomobject]@{ BaseStream = $inputStream }
            StandardOutput = [pscustomobject]@{ BaseStream = $outputStream }
        }
        $rejected = $false
        try { $null = Request $fake @{apiVersion=1;id=1;method=$method} }
        catch { $rejected = $true }
        if ($rejected -ne $Reject) { throw 'IPC privacy assertion negative control failed' }
    } finally { $inputStream.Dispose(); $outputStream.Dispose() }
}
Check-Response @{apiVersion=1;id=1;ok=$true} 'ping' $false
Check-Response @{apiVersion=1;id=1;ok=$true;payload='arbitrary bytes'} 'ping' $true
Check-Response @{apiVersion=1;id=1;ok=$false;error='SYNTHETIC_HISTORY_SENTINEL'} 'ping' $true
Check-Response @{apiVersion=1;id=1;ok=$true;commands=@(@{id='open';label='Clipboard history'})} 'hello' $false
Check-Response @{apiVersion=1;id=1;ok=$true;commands=@(@{id='open';label='Clipboard history';payload='bytes'})} 'hello' $true
Check-Response @{apiVersion=1;id=1;ok=$true;commands=@(@{id='open';label='synthetic pinned'})} 'hello' $true
Write-Host 'PASS six IPC privacy assertion controls; no process or clipboard access'
