param([Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$Report)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows'){throw 'Hosted Windows only'}
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class LabWindow {
 [StructLayout(LayoutKind.Sequential)] public struct Rect{public int L,T,R,B;}
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int n);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint x,uint y,int data,UIntPtr extra);
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
'@
[void][LabWindow]::SetProcessDPIAware()
$Exe=(Resolve-Path -LiteralPath $Exe).Path
New-Item -ItemType Directory -Force -Path $Report|Out-Null
$Report=(Resolve-Path -LiteralPath $Report).Path
$results=[Collections.Generic.List[object]]::new()
function Record($case,$metric,$value,$unit){$results.Add([pscustomobject]@{case=$case;metric=$metric;value=$value;unit=$unit});Write-Host "$case | $metric | $value $unit"}
function Sample($p,$case,$state,[int]$seconds){
 $p.Refresh();$start=$p.TotalProcessorTime.TotalMilliseconds;$sw=[Diagnostics.Stopwatch]::StartNew()
 Start-Sleep -Seconds $seconds
 $p.Refresh();if($p.HasExited){throw 'UI exited during measurement'}
 Record $case "$state working set" ([Math]::Round($p.WorkingSet64/1MB,2)) 'MiB'
 Record $case "$state private bytes" ([Math]::Round($p.PrivateMemorySize64/1MB,2)) 'MiB'
 Record $case "$state CPU one core" ([Math]::Round(100*($p.TotalProcessorTime.TotalMilliseconds-$start)/$sw.Elapsed.TotalMilliseconds,3)) '%'
}
function Screenshot($p,$name){
 $p.Refresh();$h=$p.MainWindowHandle
 [void][LabWindow]::ShowWindow($h,9);[void][LabWindow]::SetForegroundWindow($h)
 Start-Sleep -Milliseconds 500
 if([LabWindow]::GetForegroundWindow() -ne $h){throw 'Cannot verify foreground window; screenshot blocked'}
 $r=New-Object LabWindow+Rect
 if(-not [LabWindow]::GetWindowRect($h,[ref]$r)){throw 'Window rectangle unavailable'}
 $w=$r.R-$r.L;$height=$r.B-$r.T
 if($w -lt 300 -or $height -lt 200){throw 'Invalid screenshot rectangle'}
 $bitmap=[Drawing.Bitmap]::new($w,$height);$g=[Drawing.Graphics]::FromImage($bitmap)
 try{$g.CopyFromScreen($r.L,$r.T,0,0,$bitmap.Size);$bitmap.Save((Join-Path $Report "$name.png"),[Drawing.Imaging.ImageFormat]::Png)}
 finally{$g.Dispose();$bitmap.Dispose()}
 return $r
}
function RunCase($case,[string[]]$arguments){
 $p=$null;$err=$null;$out=$null
 try{
  $psi=[Diagnostics.ProcessStartInfo]::new($Exe);$psi.UseShellExecute=$false;$psi.CreateNoWindow=$true
  foreach($a in $arguments){$psi.ArgumentList.Add($a)}
  $psi.RedirectStandardError=$true;$psi.RedirectStandardOutput=$true
  $psi.Environment['RUST_BACKTRACE']='1'
  $sw=[Diagnostics.Stopwatch]::StartNew();$p=[Diagnostics.Process]::Start($psi)
  $err=$p.StandardError.ReadToEndAsync();$out=$p.StandardOutput.ReadToEndAsync()
  do{$p.Refresh();if($p.HasExited){throw "UI startup failed ($($p.ExitCode)): $($err.GetAwaiter().GetResult())"};if($p.MainWindowHandle -ne 0 -and [LabWindow]::IsWindowVisible($p.MainWindowHandle)){break};Start-Sleep -Milliseconds 25}while($sw.ElapsedMilliseconds -lt 20000)
  if($p.MainWindowHandle -eq 0 -or -not [LabWindow]::IsWindowVisible($p.MainWindowHandle)){throw 'Visible window timeout'}
  Record $case 'startup to visible window' $sw.ElapsedMilliseconds 'ms'
  Start-Sleep -Seconds 3
  Sample $p $case 'idle' 12
  $r=Screenshot $p $case
  if($case -eq 'dark'){
   [void][LabWindow]::SetCursorPos(($r.L+180),($r.T+300))
   $p.Refresh();$cpu=$p.TotalProcessorTime.TotalMilliseconds;$scroll=[Diagnostics.Stopwatch]::StartNew()
   for($i=0;$i -lt 30;$i++){[LabWindow]::mouse_event(0x800,0,0,-120,[UIntPtr]::Zero);Start-Sleep -Milliseconds 20}
   Start-Sleep -Milliseconds 500;$p.Refresh()
   Record $case 'scroll input sequence duration' $scroll.ElapsedMilliseconds 'ms'
   Record $case 'scroll input CPU time' ([Math]::Round($p.TotalProcessorTime.TotalMilliseconds-$cpu,2)) 'ms'
   [void](Screenshot $p 'dark-scrolled')
   $changed=(Get-FileHash (Join-Path $Report 'dark.png')).Hash -ne (Get-FileHash (Join-Path $Report 'dark-scrolled.png')).Hash
   Record $case 'screenshot changed after scroll' ([int]$changed) 'bool'
   try{
    $gpu=@(Get-CimInstance -ClassName Win32_PerfFormattedData_GPUPerformanceCounters_GPUEngine -ErrorAction Stop|Where-Object{$_.Name -match ('^pid_'+$p.Id+'_')})
    if($gpu.Count){Record $case 'post-scroll max GPU engine utilization' (($gpu|Measure-Object UtilizationPercentage -Maximum).Maximum) '%'}
    else{Record $case 'GPU counters' 'unavailable' 'status'}
   }catch{Record $case 'GPU counters' 'unavailable' 'status'}
   Sample $p $case 'post-scroll idle' 12
  }
  $close=[Diagnostics.Stopwatch]::StartNew()
  if(-not $p.CloseMainWindow()){throw 'CloseMainWindow failed'}
  if(-not $p.WaitForExit(5000)){throw 'UI process did not terminate'}
  if($p.ExitCode -ne 0){throw "Unexpected exit $($p.ExitCode)"}
  Record $case 'close to exit' $close.ElapsedMilliseconds 'ms'
  Record $case 'acceptance' 1 'pass'
 }finally{
  if($p){
   if(-not $p.HasExited){$p.Kill();$p.WaitForExit()}
   if($err){$diagnostics=$err.GetAwaiter().GetResult();Set-Content -Encoding utf8 (Join-Path $Report "$case.stderr.txt") $diagnostics; if($diagnostics){Write-Host "UI stderr ($case): $diagnostics"}}
   if($out){$stdout=$out.GetAwaiter().GetResult();Set-Content -Encoding utf8 (Join-Path $Report "$case.stdout.txt") $stdout}
   Write-Host "UI exit ($case): $($p.ExitCode)";$p.Dispose()
  }
 }
}
try{
 Record 'binary' 'EXE size' ([Math]::Round((Get-Item -LiteralPath $Exe).Length/1MB,3)) 'MiB'
 RunCase 'dark' @()
 RunCase 'light' @('--light')
 RunCase 'filtered' @('--query','marker')
}finally{$results|ConvertTo-Json -Depth 4|Set-Content -Encoding utf8 (Join-Path $Report 'results.json')}
