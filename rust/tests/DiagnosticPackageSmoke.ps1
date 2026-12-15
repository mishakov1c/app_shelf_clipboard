# Release-candidate IPC only. Never start recording, show history or access clipboard payloads.
param([Parameter(Mandatory=$true)][string]$Package)
$ErrorActionPreference='Stop'
Add-Type -AssemblyName System.IO.Compression.FileSystem
$packagePath=(Resolve-Path -LiteralPath $Package).Path
$root=Join-Path ([IO.Path]::GetTempPath()) ('opencode\ClipboardDiagnosticsSmoke-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root|Out-Null
function ReadExact($stream,[int]$count){
 $buffer=New-Object byte[] $count
 for($offset=0;$offset -lt $count;){
  $pending=$stream.ReadAsync($buffer,$offset,$count-$offset)
  if(-not $pending.Wait(5000)){throw 'IPC timeout'}
  $n=$pending.GetAwaiter().GetResult();if($n -eq 0){throw 'Unexpected EOF'};$offset+=$n
 }
 return ,$buffer
}
function Request($process,$message){
 $bytes=[Text.Encoding]::UTF8.GetBytes(($message|ConvertTo-Json -Compress))
 $stream=$process.StandardInput.BaseStream
 $prefix=[BitConverter]::GetBytes([uint32]$bytes.Length)
 $stream.Write($prefix,0,4);$stream.Write($bytes,0,$bytes.Length);$stream.Flush()
 $output=$process.StandardOutput.BaseStream
 $length=[BitConverter]::ToUInt32((ReadExact $output 4),0)
 if($length -eq 0 -or $length -gt 65536){throw 'Invalid frame length'}
 $reply=[Text.Encoding]::UTF8.GetString((ReadExact $output $length))|ConvertFrom-Json
 if($reply.id -ne $message.id -or $reply.apiVersion -ne 1){throw 'Invalid envelope'}
 return $reply
}
try{
 $zip=[IO.Compression.ZipFile]::OpenRead($packagePath)
 try{
  $names=@($zip.Entries|ForEach-Object FullName|Sort-Object)
  $expected=@('bin/LICENSE.txt','bin/clipboard_integrated_host.exe','bin/clipboard_integrated_ui.exe','plugin.json')|Sort-Object
  if(Compare-Object $names $expected){throw 'Unexpected package inventory'}
 }finally{$zip.Dispose()}
 [IO.Compression.ZipFile]::ExtractToDirectory($packagePath,(Join-Path $root 'package'))
 $manifest=Get-Content -Raw -Encoding UTF8 (Join-Path $root 'package/plugin.json')|ConvertFrom-Json
 if($manifest.id -ne 'mishakov1c.clipboard' -or $manifest.version -ne '0.5.11'){throw 'Unexpected candidate manifest'}
 foreach($locale in @('ru-RU','en-US')){
  $data=Join-Path $root ($locale+'/Plugins/Data/mishakov1c.clipboard')
  New-Item -ItemType Directory -Path $data|Out-Null
  $psi=New-Object Diagnostics.ProcessStartInfo
  $psi.FileName=Join-Path $root ('package/'+$manifest.entryPoint)
  $psi.UseShellExecute=$false;$psi.CreateNoWindow=$true
  $psi.RedirectStandardInput=$true;$psi.RedirectStandardOutput=$true;$psi.RedirectStandardError=$true
  $previous=[Console]::InputEncoding
  try{[Console]::InputEncoding=New-Object Text.UTF8Encoding($false);$process=[Diagnostics.Process]::Start($psi)}
  finally{[Console]::InputEncoding=$previous}
  try{
   $stderr=$process.StandardError.ReadToEndAsync()
   $hello=Request $process @{apiVersion=1;id=1;method='hello';pluginId=$manifest.id;pluginVersion=$manifest.version;locale=$locale;dataDirectory=$data}
   if(-not $hello.ok -or $hello.pluginVersion -ne $manifest.version -or $hello.commands.Count -ne 2){throw 'Candidate handshake failed'}
   if(-not (Request $process @{apiVersion=1;id=2;method='ping'}).ok){throw 'Ping failed'}
   if((Request $process @{apiVersion=1;id=3;method='labStatus'}).ok){throw 'Candidate accepted a lab command'}
   if(-not (Request $process @{apiVersion=1;id=4;method='shutdown'}).ok){throw 'Shutdown failed'}
   if(-not $process.WaitForExit(5000) -or $process.ExitCode -ne 0){throw 'Unclean exit'}
   if(-not $stderr.Wait(5000) -or $stderr.GetAwaiter().GetResult().Length -ne 0){throw 'Unexpected stderr'}
   if(@(Get-ChildItem -LiteralPath $data -Force).Count -ne 0){throw 'Passive handshake created data'}
   Write-Output "PASS $locale candidate handshake, ping, lab rejection, clean shutdown; no recording/data files"
  }finally{
   if(-not $process.HasExited){$process.Kill();$process.WaitForExit()}
   $process.Dispose()
  }
 }
}finally{
 # Only this test's uniquely named disposable directory.
 if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}
}
