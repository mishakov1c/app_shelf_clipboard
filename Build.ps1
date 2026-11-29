param([switch]$FrameworkDependent, [switch]$SelfContained)
$ErrorActionPreference = 'Stop'
if ($FrameworkDependent -and $SelfContained) { throw 'Choose only one deployment mode' }
$root = $PSScriptRoot
$manifest = Get-Content -Raw (Join-Path $root 'plugin.json') | ConvertFrom-Json
$stage = Join-Path ([IO.Path]::GetTempPath()) ('ClipboardPlugin-build-' + [Guid]::NewGuid().ToString('N'))
$out = Join-Path $root 'artifacts'
try {
    $bin = Join-Path $stage 'bin'
    New-Item -ItemType Directory -Path $bin -Force | Out-Null
    # WPF self-contained output exceeds API v1's 128 MiB unpacked limit.
    $contained = if ($SelfContained) { 'true' } else { 'false' }
    & dotnet publish (Join-Path $root 'src/ClipboardPlugin.csproj') -c Release -r win-x64 --self-contained $contained -o $bin
    if ($LASTEXITCODE -ne 0) { throw 'dotnet publish failed' }
    if (-not (Test-Path (Join-Path $stage $manifest.entryPoint))) { throw 'Plugin EXE missing' }
    Copy-Item (Join-Path $root 'plugin.json') (Join-Path $stage 'plugin.json')
    Copy-Item (Join-Path $root 'LICENSE') (Join-Path $bin 'LICENSE.txt')
    $count = @(Get-ChildItem $stage -File -Recurse).Count
    $bytes = (Get-ChildItem $stage -File -Recurse | Measure-Object Length -Sum).Sum
    if ($count -gt 2048 -or $bytes -gt 128MB) { throw 'Package exceeds API v1 limits; use the framework-dependent default' }
    New-Item -ItemType Directory -Path $out -Force | Out-Null
    $zip = Join-Path $out ('ClipboardPlugin-' + $manifest.version + '.zip')
    $package = [IO.Path]::ChangeExtension($zip, '.asplugin')
    # Windows PowerShell Compress-Archive writes backslash paths rejected by API v1.
    Add-Type -AssemblyName System.IO.Compression
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [IO.Compression.ZipFile]::Open($zip, [IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($file in Get-ChildItem $stage -File -Recurse) {
            $relative = $file.FullName.Substring($stage.Length + 1).Replace('\', '/')
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $file.FullName, $relative)
        }
    } finally { $archive.Dispose() }
    if ((Get-Item $zip).Length -gt 128MB) { throw 'Archive exceeds host limit' }
    Move-Item $zip $package -Force
    Get-FileHash $package -Algorithm SHA256
} finally { if (Test-Path $stage) { Remove-Item $stage -Recurse -Force } }
