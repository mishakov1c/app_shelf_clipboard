# Invoked by the hosted-only synthetic candidate harness; never an installed profile.
param([Parameter(Mandatory)][Diagnostics.Process]$Child,
      [Parameter(Mandatory)][string]$Data,[Parameter(Mandatory)][string]$OutputFolder)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or
   $env:RUNNER_OS -ne 'Windows' -or $env:APPSHELF_LAB_OWNER -ne "$PID" -or
   -not $Data.StartsWith((Join-Path $env:RUNNER_TEMP 'iced-lab-'),[StringComparison]::OrdinalIgnoreCase)){
 throw 'Requires hosted Windows and the isolated integrated harness'
}
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class SettingsViewport {
 [StructLayout(LayoutKind.Sequential)] public struct Rect {public int L,T,R,B;}
 [StructLayout(LayoutKind.Sequential)] public struct Point {public int X,Y;}
 [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
 [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h,IntPtr order,int x,int y,int w,int hgt,uint flags);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] static extern bool ClientToScreen(IntPtr h,ref Point p);
 [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
 [DllImport("user32.dll")] static extern void mouse_event(uint flags,uint dx,uint dy,int data,UIntPtr extra);
 public static void Resize(IntPtr h,int width,int height) {
  Rect outer,inner;
  if(!GetWindowRect(h,out outer)||!GetClientRect(h,out inner)||
     !SetWindowPos(h,IntPtr.Zero,28,28,width+outer.R-outer.L-inner.R,height+outer.B-outer.T-inner.B,0))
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
 public static void PointInside(IntPtr h) {
  Rect r=Bounds(h);if(!SetCursorPos(r.L+35,r.T+34))throw new Exception("Cursor");
 }
 public static void Wheel(IntPtr h) {
  PointInside(h);mouse_event(0x0800,0,0,-480,UIntPtr.Zero);
 }
}
'@
$window=[IntegratedWindow]::FindVisibleWindow([uint32]$Child.Id,'ClipboardPlugin — Настройки')
if(-not [IntegratedWindow]::Responds($window,[uint32]$Child.Id)){throw 'Missing candidate settings'}
$scale=[SettingsViewport]::GetDpiForWindow($window)/96.0
if($scale -lt 1){throw 'DPI unavailable'}
function CheckOwner {
 if([IntegratedWindow]::GetForegroundWindow() -ne $window -or -not [IntegratedWindow]::Responds($window,[uint32]$Child.Id)){
  throw 'Settings lost foreground'
 }
}
function SetViewport([int]$w,[int]$h) {
 $cw=[int]($scale*$w);$ch=[int]($scale*$h)
 [SettingsViewport]::Resize($window,$cw,$ch)
 [void][IntegratedWindow]::SetForegroundWindow($window);Start-Sleep -Milliseconds 450;CheckOwner
 $bounds=[SettingsViewport]::Bounds($window)
 if([Math]::Abs($bounds.R-$bounds.L-$cw) -gt 1 -or [Math]::Abs($bounds.B-$bounds.T-$ch) -gt 1){throw 'Unexpected client size'}
 [SettingsViewport]::PointInside($window);Start-Sleep -Milliseconds 150
}
function Frame([string]$name='') {
 CheckOwner
 $r=[SettingsViewport]::Bounds($window)
 $b=[Drawing.Bitmap]::new(($r.R-$r.L),($r.B-$r.T));$g=[Drawing.Graphics]::FromImage($b)
 try {
  $g.CopyFromScreen($r.L,$r.T,0,0,$b.Size);CheckOwner
  if($name){$b.Save((Join-Path $OutputFolder "$name.png"),[Drawing.Imaging.ImageFormat]::Png)}
  # Sample across a real gap and the center of the reserved rail, not a guessed content height.
  $bg=$b.GetPixel(2,2).ToArgb();$rail=0;$gap=0
  for($y=[int](16*$scale);$y -lt $b.Height-16*$scale;$y+=2){
   if($b.GetPixel(($b.Width-[int](8*$scale)),$y).ToArgb() -ne $bg){$rail++}
   if($b.GetPixel(($b.Width-[int](15*$scale)),$y).ToArgb() -ne $bg){$gap++}
  }
  $signature=[Text.StringBuilder]::new()
  for($y=15;$y -lt 70;$y+=3){
   for($x=16;$x -lt 280;$x+=3){[void]$signature.Append($b.GetPixel($x,$y).ToArgb())}
  }
  if($name){Write-Host "Settings $name : client $($b.Width)x$($b.Height), runner DPI scale $scale, rail samples=$rail, gutter overlaps=$gap"}
  if($gap){throw "Content overlaps the scrollbar gutter: $name"}
  return [pscustomobject]@{Rail=$rail;Top=$signature.ToString()}
 } finally {$g.Dispose();$b.Dispose()}
}
# Logical client areas fitting 1366x768 @125% and @150%; do not change the runner's desktop DPI.
foreach($fixture in @(@(810,455,'settings-125'),@(650,380,'settings-150'),@(500,408,'settings-narrow'))){
 SetViewport $fixture[0] $fixture[1]
 $before=Frame $fixture[2]
 [SettingsViewport]::Wheel($window);Start-Sleep -Milliseconds 300
 $after=Frame
 if($before.Rail -or $after.Rail -or $before.Top -cne $after.Top){throw "False scroll on $($fixture[2])"}
}
SetViewport 340 300
$small=Frame 'settings-small'
if($small.Rail -lt 20){throw 'Missing scrollbar at minimum size'}
SetViewport 650 380
[IntegratedWindow]::Chord(0x44,$false);Start-Sleep -Milliseconds 800
$top=Frame 'settings-diagnostics'
if($top.Rail -lt 20){throw 'Diagnostics did not become scrollable'}
[SettingsViewport]::Wheel($window);Start-Sleep -Milliseconds 400
$scrolled=Frame 'settings-diagnostics-wheel'
if($scrolled.Top -ceq $top.Top -or $scrolled.Rail -lt 20){throw 'Actual wheel did not scroll'}
[IntegratedWindow]::Tap(0x21);Start-Sleep -Milliseconds 350
if((Frame).Top -cne $top.Top){throw 'Page Up did not return to top'}
[IntegratedWindow]::Chord(0x44,$false);Start-Sleep -Milliseconds 350
if((Frame).Rail){throw 'Stale rail after collapse'}
# Tab must reach the editable field. Verify through the real save action, not a mocked message.
CheckOwner;[IntegratedWindow]::Tap(0x09);Start-Sleep -Milliseconds 200
foreach($key in @(0x41,0xBE,0x45,0x58,0x45)){CheckOwner;[IntegratedWindow]::Tap($key);Start-Sleep -Milliseconds 50}
[IntegratedWindow]::Chord(0x53,$false);Start-Sleep -Milliseconds 650
$policy=Get-Content (Join-Path $Data 'privacy.json') -Raw|ConvertFrom-Json
if($policy.exclusions.Count -ne 1 -or $policy.exclusions[0] -cne 'a.exe'){throw 'Tab to exclusions or Ctrl+S failed'}
[void](Frame 'settings-saved')
