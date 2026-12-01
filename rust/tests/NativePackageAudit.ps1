# Read-only audit of packaged executables. Does not run them or access user data.
param(
 [Parameter(Mandatory=$true)][string]$Package,
 [string]$Dumpbin
)
$ErrorActionPreference='Stop'
if(-not $Dumpbin){
 $roots=@(${env:ProgramFiles},${env:ProgramFiles(x86)}) | Where-Object {$_} | Select-Object -Unique
 $Dumpbin=$roots | ForEach-Object {
  Get-ChildItem "$_\Microsoft Visual Studio\*\*\VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe" -ErrorAction SilentlyContinue
 } |
  Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
if(-not $Dumpbin -or -not(Test-Path -LiteralPath $Dumpbin)){throw 'dumpbin.exe is required for import inspection'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$root=Join-Path ([IO.Path]::GetTempPath()) ('opencode\ClipboardNativeAudit-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
try{
 $zip=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Package).Path)
 try{
  $expected=@('plugin.json','bin/LICENSE.txt','bin/clipboard_integrated_host.exe','bin/clipboard_integrated_ui.exe')
  if($zip.Entries.Count -ne 4 -or (Compare-Object @($zip.Entries.FullName | Sort-Object) @($expected | Sort-Object))){throw 'Unexpected package inventory'}
  $reader=New-Object IO.StreamReader($zip.GetEntry('plugin.json').Open())
  try{$manifest=$reader.ReadToEnd() | ConvertFrom-Json}finally{$reader.Dispose()}
  if($manifest.entryPoint -cne 'bin/clipboard_integrated_host.exe'){throw 'Unexpected plugin entry point'}
  foreach($name in @('clipboard_integrated_host.exe','clipboard_integrated_ui.exe')){
   $dest=Join-Path $root $name
   [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry("bin/$name"),$dest)
   $bytes=[IO.File]::ReadAllBytes($dest)
   if($bytes.Length -lt 512 -or [BitConverter]::ToUInt16($bytes,0) -ne 0x5a4d){throw 'Not a PE image'}
   $pe=[BitConverter]::ToInt32($bytes,0x3c)
   if($pe -lt 0 -or $pe+264 -gt $bytes.Length -or [BitConverter]::ToUInt32($bytes,$pe) -ne 0x4550){throw 'Invalid PE header'}
   if([BitConverter]::ToUInt16($bytes,$pe+4) -ne 0x8664 -or [BitConverter]::ToUInt16($bytes,$pe+24) -ne 0x20b){throw 'Expected native x64 PE32+'}
   # IMAGE_DIRECTORY_ENTRY_COM_DESCRIPTOR: absent in native Rust images.
   $clr=$pe+24+112+14*8
   if([BitConverter]::ToUInt64($bytes,$clr) -ne 0){throw "Managed CLR header found: $name"}
   $imports=(& $Dumpbin /nologo /imports $dest | Out-String)
   if($LASTEXITCODE -ne 0){throw 'Import inspection failed'}
   if($imports -match '(?i)mscoree|coreclr|hostfxr|hostpolicy|dotnet'){throw "Unexpected .NET runtime dependency: $name"}
   $dlls=@([regex]::Matches($imports,'(?im)^\s+([a-z0-9_.-]+\.dll)\s*$') |
    ForEach-Object {$_.Groups[1].Value.ToLowerInvariant()} | Sort-Object -Unique)
   if($dlls.Count -eq 0){throw 'Empty dependency inspection'}
   # OS DLLs / API sets and the existing native MSVC runtime; never confuse it with .NET.
   $system=Join-Path $env:WINDIR 'System32'
   foreach($dll in $dlls){
    if($dll -notmatch '^(api|ext)-ms-' -and -not(Test-Path -LiteralPath (Join-Path $system $dll))){throw "Non-system dependency: $dll"}
   }
   Write-Output "PASS $name : native x64, no CLR/.NET; imports: $($dlls -join ', ')"
  }
 }finally{$zip.Dispose()}
 Write-Output 'PASS exact four-file Rust package inventory; no legacy C# outputs'
}finally{
 # Only files created by this audit, in its unique temporary directory.
 if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}
}
