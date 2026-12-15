# Real Iced client coordinates on disposable Windows runners only. Never change
# desktop DPI, attach to installed plugins, or include other windows in images.
param([Parameter(Mandatory)][Diagnostics.Process]$Child,
      [Parameter(Mandatory)][string]$Data,[Parameter(Mandatory)][string]$OutputFolder,
      [Parameter(Mandatory)][ValidateSet('mixed','protected','ru','long','review')]$Case)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
   $env:RUNNER_OS -ne 'Windows' -or $env:APPSHELF_LAB_OWNER -ne "$PID" -or
   -not $Data.StartsWith((Join-Path $env:RUNNER_TEMP 'iced-lab-'),[StringComparison]::OrdinalIgnoreCase)){
 throw 'Requires hosted Windows and the isolated integrated harness'
}
if(-not ('HistoryViewport' -as [type])){
 Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class HistoryViewport {
 [StructLayout(LayoutKind.Sequential)] public struct Rect {public int L,T,R,B;}
 [StructLayout(LayoutKind.Sequential)] public struct Point {public int X,Y;}
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
 [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr order,int x,int y,int w,int hgt,uint flags);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
 [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
 [DllImport("user32.dll")] static extern void mouse_event(uint flags,uint dx,uint dy,int data,UIntPtr extra);
 public static void Press(IntPtr h,int x,int y){
  Rect r=Bounds(h);Point p;
  if(!GetCursorPos(out p)||p.X!=r.L+x||p.Y!=r.T+y||WindowFromPoint(p)!=h)
   throw new Exception("Cursor not over manager action");
  mouse_event(2,0,0,0,UIntPtr.Zero);
 }
 public static void Release(){mouse_event(4,0,0,0,UIntPtr.Zero);}
 [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
 public static void Resize(IntPtr h,int width,int height) {
  Rect outer,inner;
  if(!GetWindowRect(h,out outer)||!GetClientRect(h,out inner)||
     !SetWindowPos(h,IntPtr.Zero,12,8,width+outer.R-outer.L-inner.R,height+outer.B-outer.T-inner.B,0))
    throw new Exception("Client resize failed");
 }
 public static Rect Bounds(IntPtr h) {
  Rect r;Point p=new Point();
  if(!GetClientRect(h,out r)||!ClientToScreen(h,ref p))throw new Exception("No client");
  r.L=p.X;r.T=p.Y;r.R+=r.L;r.B+=r.T;
  foreach(int x in new[]{r.L+12,(r.L+r.R)/2,r.R-12})
   foreach(int y in new[]{r.T+12,(r.T+r.B)/2,r.B-12})
    if(WindowFromPoint(new Point{X=x,Y=y})!=h)throw new Exception("Client obscured");
  return r;
 }
 public static void PointAt(IntPtr h,int x,int y) {
  Rect r=Bounds(h);
  var p=new Point{X=r.L+x,Y=r.T+y};
  if(WindowFromPoint(p)!=h||!SetCursorPos(p.X,p.Y)||WindowFromPoint(p)!=h)throw new Exception("Not our window");
 }
}
'@
}
$Child.Refresh();$window=$Child.MainWindowHandle
if($Child.ProcessName -ne 'clipboard_integrated_ui' -or -not [IntegratedWindow]::Responds($window,[uint32]$Child.Id)){
 throw 'Missing synthetic manager'
}
$scale=[HistoryViewport]::GetDpiForWindow($window)/96.0
if($scale -lt 1){throw 'DPI unavailable'}
function CheckHistory {
 if([IntegratedWindow]::GetForegroundWindow() -ne $window -or -not [IntegratedWindow]::Responds($window,[uint32]$Child.Id)){
  throw 'Manager lost foreground'
 }
}
function FitHistory([int]$w,[int]$h) {
 [void][IntegratedWindow]::ShowWindow($window,9)
 $cw=[int]($scale*$w);$ch=[int]($scale*$h)
 [HistoryViewport]::Resize($window,$cw,$ch)
 [void][IntegratedWindow]::SetForegroundWindow($window);Start-Sleep -Milliseconds 550;CheckHistory
 $r=[HistoryViewport]::Bounds($window)
 if([Math]::Abs($r.R-$r.L-$cw) -gt 1 -or [Math]::Abs($r.B-$r.T-$ch) -gt 1){throw 'Unexpected manager client size'}
}
function ClickHistory([int]$x,[int]$y,[string]$label) {
 # Let the runner process hover and press separately. Guard both the
 # foreground process and the actual cursor position before native input.
 CheckHistory
 $px=[int]($x*$scale);$py=[int]($y*$scale)
 [HistoryViewport]::PointAt($window,($px-4),($py-2))
 Start-Sleep -Milliseconds 120
 [HistoryViewport]::PointAt($window,$px,$py)
 CaptureHistory "$label-hover" 0 -KeepPointer
 CheckHistory
 [HistoryViewport]::Press($window,$px,$py)
 try {CaptureHistory "$label-pressed" 0 -KeepPointer}
 finally {[HistoryViewport]::Release()}
 Start-Sleep -Milliseconds 350
}
function CaptureHistory([string]$name,[int]$minRows,[switch]$KeepPointer) {
 CheckHistory
 $r=[HistoryViewport]::Bounds($window)
 if(-not $KeepPointer){[HistoryViewport]::PointAt($window,($r.R-$r.L-34),($r.B-$r.T-48))}
 Start-Sleep -Milliseconds 300;CheckHistory
 $b=[Drawing.Bitmap]::new(($r.R-$r.L),($r.B-$r.T));$g=[Drawing.Graphics]::FromImage($b)
 try {
  $g.CopyFromScreen($r.L,$r.T,0,0,$b.Size);CheckHistory
  $b.Save((Join-Path $OutputFolder "history-$name.png"),[Drawing.Imaging.ImageFormat]::Png)
  # Count actual contiguous row fills in the left inset. Do not infer density from requested size.
  $x=[int](19*$scale);$start=-1;$rows=@()
  for($y=0;$y -lt $b.Height;$y++){
   $pixel=$b.GetPixel($x,$y)
   $active=($pixel.R -eq 30 -and $pixel.G -eq 42 -and $pixel.B -eq 60)
   $selected=($pixel.R -eq 42 -and $pixel.G -eq 65 -and $pixel.B -eq 102)
   if($active -or $selected){if($start -lt 0){$start=$y};continue}
   if($start -ge 0){
    if(($y-$start)/$scale -ge 41){$rows+=$start}
    $start=-1
   }
  }
  Write-Host "CB010 $name : client $($b.Width)x$($b.Height), runner DPI scale $scale, row fills=$($rows.Count)"
  if($KeepPointer){return} # Input diagnostics only; settled frames are asserted below.
  if($rows.Count -lt $minRows){throw "Compact manager lost visible entries: $name"}
  if($name -eq 'age-menu'){
   $button=$b.GetPixel([int](22*$scale),[int](63*$scale))
   if($button.R -ne 36 -or $button.G -ne 49 -or $button.B -ne 69){throw 'Missing age action in history menu'}
  }
  if($name -eq 'age-review' -and $rows.Count){throw 'History list still visible under age review'}
  for($i=1;$i -lt $rows.Count;$i++){
   $stride=($rows[$i]-$rows[$i-1])/$scale
   if([Math]::Abs($stride-46) -gt 2){throw "Unexpected manager stride $stride : $name"}
  }
 } finally {$g.Dispose();$b.Dispose()}
}
if($Case -eq 'protected'){FitHistory 640 380;CaptureHistory 'protected' 3;return}
if($Case -eq 'ru'){FitHistory 810 425;CaptureHistory 'ru' 4;FitHistory 640 380;CaptureHistory 'ru-narrow' 4;return}
if($Case -eq 'long'){FitHistory 900 500;CaptureHistory 'long' 8;return}
# Logical client budgets on a 1366x768 laptop at 125% and 150%. This is
# not a system-wide DPI change. Keep a real maximized-window case too.
if($Case -eq 'mixed'){FitHistory 900 500;CaptureHistory '125' 8}
FitHistory 810 425
if($Case -eq 'mixed'){CaptureHistory '150' 7}
if($Case -eq 'mixed'){
 FitHistory 640 380;CaptureHistory 'narrow' 5
 [void][IntegratedWindow]::ShowWindow($window,3);Start-Sleep -Milliseconds 650
 if(-not [HistoryViewport]::IsZoomed($window)){throw 'Maximize was not applied'}
 CaptureHistory 'maximized' 5
 FitHistory 810 425;CaptureHistory 'restored' 7
 return
}
# Open History actions > Clean up by age on all-fresh generated data,
# independently of minimizing and restoring the resource-test manager.
ClickHistory 785 23 'more'
CaptureHistory 'age-menu' 5
ClickHistory 55 65 'cleanup'
CaptureHistory 'age-review' 0
CheckHistory;[IntegratedWindow]::Tap(0x1B);Start-Sleep -Milliseconds 450
CaptureHistory 'age-cancelled' 7
