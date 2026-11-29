param([Parameter(Mandatory=$true)][string]$Rust,[Parameter(Mandatory=$true)][string]$Report,[ValidateRange(60,1800)][int]$IdleSeconds=180)
$ErrorActionPreference='Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows') { throw 'Ephemeral GitHub-hosted Windows only.' }
if ($PSVersionTable.PSEdition -ne 'Core') { throw 'PowerShell 7 is required for explicit process input encoding.' }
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
 public static uint Write(IntPtr h,string value) { return WriteBytes(h,13,Encoding.Unicode.GetBytes(value+"\0")); }
 public static uint WriteImage(IntPtr h,byte seed) {
  const int w=320, height=240;
  byte[] data=new byte[40+w*height*3];
  Array.Copy(BitConverter.GetBytes(40),0,data,0,4); Array.Copy(BitConverter.GetBytes(w),0,data,4,4);
  Array.Copy(BitConverter.GetBytes(height),0,data,8,4); data[12]=1; data[14]=24;
  Array.Copy(BitConverter.GetBytes(w*height*3),0,data,20,4);
  for(int y=0;y<height;y++)for(int x=0;x<w;x++){int p=40+(y*w+x)*3;data[p]=(byte)(x%256);data[p+1]=(byte)(y%256);data[p+2]=seed;}
  return WriteBytes(h,8,data);
 }
 public static uint WriteFiles(IntPtr h,byte seed) {
  byte[] names=Encoding.Unicode.GetBytes(@"C:\AppShelf-Lab\fixture-"+seed+"-a.txt\0"+@"C:\AppShelf-Lab\fixture-"+seed+"-b.txt\0\0");
  byte[] data=new byte[20+names.Length];data[0]=20;data[16]=1;Array.Copy(names,0,data,20,names.Length);
  return WriteBytes(h,15,data);
 }
 static uint WriteBytes(IntPtr h,uint format,byte[] bytes) {
  IntPtr mem=GlobalAlloc(2,(UIntPtr)bytes.Length); if(mem==IntPtr.Zero)throw new Exception("alloc");
  try{
   IntPtr p=GlobalLock(mem);if(p==IntPtr.Zero)throw new Exception("lock");
   try{Marshal.Copy(bytes,0,p,bytes.Length);}finally{GlobalUnlock(mem);}
   if(!OpenClipboard(h))throw new Exception("clipboard busy");
   try{if(!EmptyClipboard()||SetClipboardData(format,mem)==IntPtr.Zero)throw new Exception("write");mem=IntPtr.Zero;}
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
    # ProcessStartInfo selects UTF-8 without a preamble before the pipe opens.
    if($cmd -cnotmatch '\A[a-zA-Z0-9 -]+\z'){throw 'Invalid lab command'}
    $proc.StandardInput.WriteLine($cmd)
    $proc.StandardInput.Flush()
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
    $psi.StandardInputEncoding=[Text.UTF8Encoding]::new($false,$true)
    $psi.StandardOutputEncoding=[Text.UTF8Encoding]::new($false,$true)
    $psi.StandardErrorEncoding=[Text.UTF8Encoding]::new($false,$true)
    if($psi.StandardInputEncoding.GetPreamble().Length -ne 0){throw 'Unexpected stdin preamble'}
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
      Send $p 'ping' 'pong'
      Send $p 'count' '0'
      Record $variant 'protocol smoke' 1 'pass'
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
      $sw.Restart()
      foreach($seed in @(1,2)){
        $script:last=[SyntheticClipboard]::WriteImage($hwnd,[byte]$seed)
        WaitCount $p (12+2*$seed-1)
        $script:last=[SyntheticClipboard]::WriteFiles($hwnd,[byte]$seed)
        WaitCount $p (12+2*$seed)
      }
      Record $variant '4 actual mixed media captures' $sw.ElapsedMilliseconds 'ms'
      Send $p 'verify-media' '4'
      Record $variant 'exact image and file payloads' 4 'pass'
      Sample $p $variant 'on closed'
      Send $p 'open' 'open'
      Send $p 'page 0' '16'
      Send $p 'select 0' 'files'
      Send $p 'select 1' 'image'
      Send $p 'select 2' 'files'
      Send $p 'select 3' 'image'
      Send $p 'select 4' 'text'
      Send $p 'select 1' 'image'
      Record $variant 'mixed history selection and attached thumbnails' 6 'pass'
      Sample $p $variant 'on window'
      Send $p 'stop' 'off'
      $script:last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-STOPPED')
      Start-Sleep -Milliseconds 350
      Send $p 'count' '16'
      Send $p 'reopen' '16'
      Send $p 'verify-media' '4'
      $sw.Restart();Send $p 'seed' '5000'
      Record $variant 'seed 5000' $sw.ElapsedMilliseconds 'ms'
      Send $p 'count' '5000'
      $sw.Restart();Send $p 'search unique-marker' '1'
      Record $variant 'search one match' $sw.ElapsedMilliseconds 'ms'
      $sw.Restart();Send $p 'search no-such-fixture' '0'
      Record $variant 'search no match' $sw.ElapsedMilliseconds 'ms'
      $sw.Restart();Send $p 'search synthetic-' '4996'
      Record $variant 'search all 5000' $sw.ElapsedMilliseconds 'ms'
      Send $p 'page 0' '100'
      Send $p 'page 49' '100'
      Send $p 'select 96' 'files'
      Send $p 'select 97' 'image'
      Sample $p $variant 'off window 5000'
      for($cycle=0;$cycle -lt 20;$cycle++){
        Send $p 'close' 'closed';Send $p 'open' 'open'
        Send $p 'page 49' '100';Send $p 'select 97' 'image';Send $p 'select 96' 'files'
      }
      Record $variant 'window open close cycles' 20 'pass'
      Send $p 'close' 'closed'
      Sample $p $variant 'off closed 5000'
      Send $p 'record' 'recording'
      $p.Refresh();$cpu0=$p.TotalProcessorTime.TotalMilliseconds;$idle=[Diagnostics.Stopwatch]::StartNew()
      Start-Sleep -Seconds $IdleSeconds
      $p.Refresh()
      Record $variant 'long idle seconds' ([Math]::Round($idle.Elapsed.TotalSeconds,1)) 's'
      Record $variant 'long idle working set' ([Math]::Round($p.WorkingSet64/1MB,2)) 'MiB'
      Record $variant 'long idle private bytes' ([Math]::Round($p.PrivateMemorySize64/1MB,2)) 'MiB'
      Record $variant 'long idle CPU one core' ([Math]::Round(100*($p.TotalProcessorTime.TotalMilliseconds-$cpu0)/$idle.Elapsed.TotalMilliseconds,3)) '%'
      Send $p 'count' '5000'
      Send $p 'stop' 'off'
      Send $p 'verify-media' '4'
      Send $p 'quit' 'quit'
      if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Probe shutdown failed'}
      Record $variant 'acceptance' 1 'pass'
    }finally{
      if($p){if(-not $p.HasExited){$p.Kill();$p.WaitForExit()};$p.Dispose()}
    }
}
try {
    try { RunProbe 'rust-stage2' $Rust }
    catch { Record 'rust-stage2' 'acceptance' 0 'fail'; throw }
} finally {
    $results | ConvertTo-Json -Depth 4 | Set-Content -Encoding UTF8 (Join-Path $reportPath 'native-results.json')
    [SyntheticClipboard]::Clean($hwnd,$last)
    $writer.Dispose()
    Remove-Item Env:APPSHELF_LAB_OWNER -ErrorAction SilentlyContinue
    Remove-Item Env:APPSHELF_LAB_DB -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $root -Recurse -Force
}
