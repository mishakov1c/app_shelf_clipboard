# Synthetic fixture verification is read-only and does not instantiate a monitor.
$storageVerifier = Join-Path $PSScriptRoot 'StorageAcceptance\bin\Release\net8.0\StorageAcceptance.dll'
function Test-HistoryFixture([string]$Directory, [switch]$Seed) {
    if (-not (Test-Path -LiteralPath $storageVerifier)) { throw 'Build tests/StorageAcceptance in Release first.' }
    $mode = if ($Seed) { '--verify-seed' } else { '--verify-fixture' }
    & dotnet $storageVerifier $mode $Directory
    if ($LASTEXITCODE -ne 0) { throw 'Synthetic history verification failed' }
}
function Assert-AcceptanceFiles([string]$Directory, [switch]$History, [switch]$Settings) {
    $allowed = @('quick-hotkey.txt')
    if ($History) { $allowed += 'history.sqlite3' }
    if ($Settings) { $allowed += 'settings.window.json' }
    foreach ($file in Get-ChildItem -LiteralPath $Directory -File -Recurse) {
        if ($file.DirectoryName -ne $Directory -or $file.Name -notin $allowed) { throw 'Unexpected profile file (path suppressed)' }
    }
    if ([IO.File]::ReadAllText((Join-Path $Directory 'quick-hotkey.txt')) -ne '0') { throw 'Disabled shortcut setting changed' }
    if ($Settings) {
        $path = Join-Path $Directory 'settings.window.json'
        if (-not (Test-Path $path) -or (Get-Item $path).Length -ge 4096) { throw 'Missing/oversized placement file' }
        $bounds = Get-Content -Raw $path | ConvertFrom-Json
        $names = @($bounds.PSObject.Properties.Name)
        if ($names.Count -ne 4 -or @('X','Y','Width','Height' | Where-Object { $_ -notin $names }).Count -ne 0) { throw 'Invalid placement schema' }
        foreach ($name in $names) {
            $value = [double]$bounds.$name
            if ([double]::IsNaN($value) -or [double]::IsInfinity($value)) { throw 'Nonfinite placement' }
        }
        if ($bounds.Width -le 0 -or $bounds.Height -le 0) { throw 'Invalid placement dimensions' }
    }
}
