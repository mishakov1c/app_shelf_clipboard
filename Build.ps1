param()
$ErrorActionPreference='Stop'
$root=$PSScriptRoot
$manifest=Get-Content -Raw (Join-Path $root 'plugin.json')|ConvertFrom-Json
if($manifest.id -cne 'mishakov1c.clipboard' -or $manifest.update.provider -cne 'github' -or $manifest.update.repository -cne 'mishakov1c/app_shelf_clipboard'){throw 'Invalid canonical manifest'}
$target=Join-Path $root 'rust/target/production'
if(-not(Test-Path (Join-Path $root 'rust/Cargo.lock'))){throw 'Cargo.lock missing; use the checked-in dependency lockfile'}
cargo +stable build --manifest-path (Join-Path $root 'rust/Cargo.toml') --release --locked --features candidate,ui --bins --target-dir $target
if($LASTEXITCODE -ne 0){throw 'Rust build failed'}
$out=Join-Path $root 'artifacts'
New-Item -ItemType Directory -Force $out|Out-Null
$dest=Join-Path $out ('ClipboardPlugin-'+$manifest.version+'.asplugin')
$temp=Join-Path $out ([Guid]::NewGuid().ToString('N')+'.zip')
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
try{
 $archive=[IO.Compression.ZipFile]::Open($temp,[IO.Compression.ZipArchiveMode]::Create)
 try{
  [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,(Join-Path $root 'plugin.json'),'plugin.json')
  foreach($name in @('clipboard_integrated_host.exe','clipboard_integrated_ui.exe')){
   [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,(Join-Path $target "release/$name"),"bin/$name")
  }
  [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,(Join-Path $root 'LICENSE'),'bin/LICENSE.txt')
 }finally{$archive.Dispose()}
 if((Get-Item $temp).Length -gt 128MB){throw 'Package exceeds API v1 limit'}
 Move-Item -LiteralPath $temp -Destination $dest -Force
 Get-FileHash -Algorithm SHA256 $dest
}finally{if(Test-Path -LiteralPath $temp){Remove-Item -LiteralPath $temp -Force}}
