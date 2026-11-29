param([Parameter(Mandatory=$true)][string]$Rust,[Parameter(Mandatory=$true)][string]$Aot,[Parameter(Mandatory=$true)][string]$Report)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') { throw 'Ephemeral GitHub-hosted Windows only.' }
if ([Threading.Thread]::CurrentThread.ApartmentState -ne 'STA') { throw 'Run in STA.' }
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class SyntheticClipboard {
 [DllImport("user32.dll")] static extern bool OpenClipboard(IntPtr h);
 [DllImport("user32.dll")] static extern bool EmptyClipboard();
 [DllImport("user32.dll")] static extern bool CloseClipboard();
 [DllImport("user32.dll")] static extern IntPtr SetClipboardData(uint f,IntPtr h);
 [DllImport("user32.dll")] static extern uint GetClipboardSequenceNumber();
 [DllImport("user32.dll")] static extern IntPtr GetClipboardOwner();
 [DllImport("kernel32.dll")] static extern IntPtr GlobalAlloc(uint flags,UIntPtr bytes);
 [DllImport("kernel32.dll")] static extern IntPtr GlobalLock(IntPtr h);
 [DllImport("kernel32.dll")] static extern bool GlobalUnlock(IntPtr h);
 [DllImport("kernel32.dll")] static extern IntPtr GlobalFree(IntPtr h);
 public static uint Write(IntPtr h,string value) {
  byte[] bytes=Encoding.Unicode.GetBytes(value+"\0");
  IntPtr mem=GlobalAlloc(2,(UIntPtr)bytes.Length); if(mem==IntPtr.Zero)throw new Exception("alloc");
  try{
   IntPtr p=GlobalLock(mem);if(p==IntPtr.Zero)throw new Exception("lock");
   try{Marshal.Copy(bytes,0,p,bytes.Length);}finally{GlobalUnlock(mem);}
   if(!OpenClipboard(h))throw new Exception("clipboard busy");
   try{if(!EmptyClipboard()||SetClipboardData(13,mem)==IntPtr.Zero)throw new Exception("write");mem=IntPtr.Zero;}
   finally{CloseClipboard();}
   return GetClipboardSequenceNumber();
  }finally{if(mem!=IntPtr.Zero)GlobalFree(mem);}
 }
 public static void Clean(IntPtr h,uint seq) {
  if(seq==0||GetClipboardOwner()!=h||GetClipboardSequenceNumber()!=seq||!OpenClipboard(h))return;
  try{if(GetClipboardOwner()==h&&GetClipboardSequenceNumber()==seq)EmptyClipboard();}finally{CloseClipboard();}
 }
}
'@
$reportPath=[IO.Path]::GetFullPath($Report)
New-Item -ItemType Directory -Path $reportPath -Force | Out-Null
$root=Join-Path $env:RUNNER_TEMP ('native-lab-'+[Guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $root | Out-Null
$writer=New-Object Windows.Forms.Form
$writer.Text='Synthetic native benchmark writer'
$hwnd=$writer.Handle
$last=[uint32]0
$results=New-Object 'System.Collections.Generic.List[object]'
$env:APPSHELF_LAB_OWNER="$PID"
function Receive($proc) {
    $read=$proc.StandardOutput.ReadLineAsync()
    if(-not $read.Wait(20000)){throw 'Probe response timeout'}
    $line=$read.Result
    if($null -eq $line -or -not $line.StartsWith('OK ')){throw "Probe failed: $line"}
    return $line.Substring(3)
}
function WriteCommand($proc,[string]$cmd) {
    # Bypass the StreamWriter encoding/preamble of Windows PowerShell.
    if($cmd -cnotmatch '^[a-zA-Z0-9 -]+
    if($actual -cne $expected){throw "Command $cmd returned $actual (expected $expected)"}
}
function Record($variant,$metric,$value,$unit) {
    $entry=[pscustomobject]@{variant=$variant;metric=$metric;value=$value;unit=$unit}
    $results.Add($entry)
    Write-Host "$variant | $metric | $value $unit"
}
function Sample($proc,$variant,$state) {
    Start-Sleep -Seconds 4
    $proc.Refresh();$cpu0=$proc.TotalProcessorTime.TotalMilliseconds
    $sw=[Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 12
    $proc.Refresh()
    Record $variant "$state working set" ([Math]::Round($proc.WorkingSet64/1MB,2)) 'MiB'
    Record $variant "$state private bytes" ([Math]::Round($proc.PrivateMemorySize64/1MB,2)) 'MiB'
    Record $variant "$state CPU one core" ([Math]::Round(100*($proc.TotalProcessorTime.TotalMilliseconds-$cpu0)/$sw.Elapsed.TotalMilliseconds,3)) '%'
}
function WaitCount($proc,[int]$n) {
    $sw=[Diagnostics.Stopwatch]::StartNew()
    do {
      WriteCommand $proc 'count'
      if((Receive $proc) -ceq "$n"){return}
      Start-Sleep -Milliseconds 50
    }while($sw.ElapsedMilliseconds -lt 8000)
    throw "Capture did not reach $n"
}
function RunProbe($variant,$exe) {
    $exe=[IO.Path]::GetFullPath($exe)
    $env:APPSHELF_LAB_DB=Join-Path $root "$variant.sqlite"
    $psi=New-Object Diagnostics.ProcessStartInfo
    $psi.FileName=$exe;$psi.UseShellExecute=$false;$psi.CreateNoWindow=$true
    $psi.RedirectStandardInput=$true;$psi.RedirectStandardOutput=$true;$psi.RedirectStandardError=$true
    $p=$null
    try{
      $script:last=[SyntheticClipboard]::Write($hwnd,"APPSHELF-LAB-PREEXISTING")
      $sw=[Diagnostics.Stopwatch]::StartNew()
      $p=[Diagnostics.Process]::Start($psi)
      $stderr=$p.StandardError.ReadToEndAsync()
      if((Receive $p) -cne 'ready'){throw 'Probe startup'}
      Record $variant 'startup to ready' $sw.ElapsedMilliseconds 'ms'
      Record $variant 'EXE size' ([Math]::Round((Get-Item $exe).Length/1MB,3)) 'MiB'
      Send $p 'ping' 'pong'
      Send $p 'count' '0'
      if(Test-Path $env:APPSHELF_LAB_DB){throw 'Database created before opt-in'}
      Sample $p $variant 'off closed'
      Send $p 'record' 'recording'
      Start-Sleep -Milliseconds 350
      Send $p 'count' '0'
      $sw.Restart()
      for($i=1;$i -le 12;$i++){
        $script:last=[SyntheticClipboard]::Write($hwnd,"APPSHELF-LAB-$i")
        WaitCount $p $i
      }
      Record $variant '12 actual clipboard captures' $sw.ElapsedMilliseconds 'ms'
      Sample $p $variant 'on closed'
      Send $p 'open' 'open'
      Sample $p $variant 'on window'
      Send $p 'stop' 'off'
      $script:last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-STOPPED')
      Start-Sleep -Milliseconds 350
      Send $p 'count' '12'
      $sw.Restart();Send $p 'seed' '5000'
      Record $variant 'seed 5000' $sw.ElapsedMilliseconds 'ms'
      Send $p 'count' '5000'
      $sw.Restart();Send $p 'search unique-marker' '1'
      Record $variant 'search one match' $sw.ElapsedMilliseconds 'ms'
      $sw.Restart();Send $p 'search no-such-fixture' '0'
      Record $variant 'search no match' $sw.ElapsedMilliseconds 'ms'
      $sw.Restart();Send $p 'search synthetic-' '5000'
      Record $variant 'search all 5000' $sw.ElapsedMilliseconds 'ms'
      Sample $p $variant 'off window 5000'
      Send $p 'close' 'closed'
      Sample $p $variant 'off closed 5000'
      Send $p 'quit' 'quit'
      if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Probe shutdown failed'}
      Record $variant 'acceptance' 1 'pass'
    }finally{
      if($p){if(-not $p.HasExited){$p.Kill();$p.WaitForExit()};$p.Dispose()}
    }
}
try {
    $failed=$false
    foreach($variant in @('rust','native-aot')){
      try{
        $exe=if($variant -eq 'rust'){$Rust}else{$Aot}
        RunProbe $variant $exe
      }catch{
        $failed=$true
        Record $variant 'acceptance' 0 'fail'
        Write-Warning "$variant failed: $_"
      }
    }
    if($failed){throw 'One or more native probes failed.'}
} finally {
    $results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 (Join-Path $reportPath 'native-results.json')
    [SyntheticClipboard]::Clean($hwnd,$last)
    $writer.Dispose()
    Remove-Item Env:APPSHELF_LAB_OWNER -ErrorAction SilentlyContinue
    Remove-Item Env:APPSHELF_LAB_DB -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $root -Recurse -Force
}
){throw 'Invalid lab command'}
    $bytes=[Text.Encoding]::ASCII.GetBytes($cmd + [char]10)
    $proc.StandardInput.BaseStream.Write($bytes,0,$bytes.Length)
    $proc.StandardInput.BaseStream.Flush()
}
function Send($proc,[string]$cmd,[string]$expected) {
    WriteCommand $proc $cmd
    try{$actual=Receive $proc}catch{throw "Command '$cmd' failed: $_"}
    if($actual -cne $expected){throw "Command $cmd returned $actual (expected $expected)"}
}
function Record($variant,$metric,$value,$unit) {
    $entry=[pscustomobject]@{variant=$variant;metric=$metric;value=$value;unit=$unit}
    $results.Add($entry)
    Write-Host "$variant | $metric | $value $unit"
}
function Sample($proc,$variant,$state) {
    Start-Sleep -Seconds 4
    $proc.Refresh();$cpu0=$proc.TotalProcessorTime.TotalMilliseconds
    $sw=[Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds 12
    $proc.Refresh()
    Record $variant "$state working set" ([Math]::Round($proc.WorkingSet64/1MB,2)) 'MiB'
    Record $variant "$state private bytes" ([Math]::Round($proc.PrivateMemorySize64/1MB,2)) 'MiB'
    Record $variant "$state CPU one core" ([Math]::Round(100*($proc.TotalProcessorTime.TotalMilliseconds-$cpu0)/$sw.Elapsed.TotalMilliseconds,3)) '%'
}
function WaitCount($proc,[int]$n) {
    $sw=[Diagnostics.Stopwatch]::StartNew()
    do {
      $proc.StandardInput.WriteLine('count');$proc.StandardInput.Flush()
      if((Receive $proc) -ceq "$n"){return}
      Start-Sleep -Milliseconds 50
    }while($sw.ElapsedMilliseconds -lt 8000)
    throw "Capture did not reach $n"
}
function RunProbe($variant,$exe) {
    $exe=[IO.Path]::GetFullPath($exe)
    $env:APPSHELF_LAB_DB=Join-Path $root "$variant.sqlite"
    $psi=New-Object Diagnostics.ProcessStartInfo
    $psi.FileName=$exe;$psi.UseShellExecute=$false;$psi.CreateNoWindow=$true
    $psi.RedirectStandardInput=$true;$psi.RedirectStandardOutput=$true;$psi.RedirectStandardError=$true
    $p=$null
    try{
      $script:last=[SyntheticClipboard]::Write($hwnd,"APPSHELF-LAB-PREEXISTING")
      $sw=[Diagnostics.Stopwatch]::StartNew()
      $p=[Diagnostics.Process]::Start($psi)
      $stderr=$p.StandardError.ReadToEndAsync()
      if((Receive $p) -cne 'ready'){throw 'Probe startup'}
      Record $variant 'startup to ready' $sw.ElapsedMilliseconds 'ms'
      Record $variant 'EXE size' ([Math]::Round((Get-Item $exe).Length/1MB,3)) 'MiB'
      Send $p 'ping' 'pong'
      Send $p 'count' '0'
      if(Test-Path $env:APPSHELF_LAB_DB){throw 'Database created before opt-in'}
      Sample $p $variant 'off closed'
      Send $p 'record' 'recording'
      Start-Sleep -Milliseconds 350
      Send $p 'count' '0'
      $sw.Restart()
      for($i=1;$i -le 12;$i++){
        $script:last=[SyntheticClipboard]::Write($hwnd,"APPSHELF-LAB-$i")
        WaitCount $p $i
      }
      Record $variant '12 actual clipboard captures' $sw.ElapsedMilliseconds 'ms'
      Sample $p $variant 'on closed'
      Send $p 'open' 'open'
      Sample $p $variant 'on window'
      Send $p 'stop' 'off'
      $script:last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-STOPPED')
      Start-Sleep -Milliseconds 350
      Send $p 'count' '12'
      $sw.Restart();Send $p 'seed' '5000'
      Record $variant 'seed 5000' $sw.ElapsedMilliseconds 'ms'
      Send $p 'count' '5000'
      $sw.Restart();Send $p 'search unique-marker' '1'
      Record $variant 'search one match' $sw.ElapsedMilliseconds 'ms'
      $sw.Restart();Send $p 'search no-such-fixture' '0'
      Record $variant 'search no match' $sw.ElapsedMilliseconds 'ms'
      $sw.Restart();Send $p 'search synthetic-' '5000'
      Record $variant 'search all 5000' $sw.ElapsedMilliseconds 'ms'
      Sample $p $variant 'off window 5000'
      Send $p 'close' 'closed'
      Sample $p $variant 'off closed 5000'
      Send $p 'quit' 'quit'
      if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Probe shutdown failed'}
      Record $variant 'acceptance' 1 'pass'
    }finally{
      if($p){if(-not $p.HasExited){$p.Kill();$p.WaitForExit()};$p.Dispose()}
    }
}
try {
    RunProbe 'rust' $Rust
    RunProbe 'native-aot' $Aot
} finally {
    $results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 (Join-Path $reportPath 'native-results.json')
    [SyntheticClipboard]::Clean($hwnd,$last)
    $writer.Dispose()
    Remove-Item Env:APPSHELF_LAB_OWNER -ErrorAction SilentlyContinue
    Remove-Item Env:APPSHELF_LAB_DB -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $root -Recurse -Force
}
