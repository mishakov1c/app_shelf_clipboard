param([Parameter(Mandatory=$true)][string]$Exe,[Parameter(Mandatory=$true)][string]$Report,[switch]$FormatsOnly,[switch]$GeneralOnly,[switch]$QuickOnly,[switch]$RestoreOnly,[switch]$ManagerOnly,[switch]$PrivacyOnly,[switch]$CandidateOnly)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows' -or $PSVersionTable.PSEdition -ne 'Core' -or [Threading.Thread]::CurrentThread.ApartmentState -ne 'STA'){throw 'Hosted Windows pwsh STA only'}
Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Text;
public static class SyntheticClipboard {
 [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern uint RegisterClipboardFormat(string name);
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
 static byte[] Image(byte seed) {
  const int w=320, height=240;
  byte[] data=new byte[40+w*height*3];
  Array.Copy(BitConverter.GetBytes(40),0,data,0,4); Array.Copy(BitConverter.GetBytes(w),0,data,4,4);
  Array.Copy(BitConverter.GetBytes(height),0,data,8,4); data[12]=1; data[14]=24;
  Array.Copy(BitConverter.GetBytes(w*height*3),0,data,20,4);
  for(int y=0;y<height;y++)for(int x=0;x<w;x++){int p=40+(y*w+x)*3;data[p]=(byte)(x%256);data[p+1]=(byte)(y%256);data[p+2]=seed;}
  return data;
 }
 public static uint WriteImage(IntPtr h,byte seed) {return WriteBytes(h,8,Image(seed));}
 static byte[] Files(byte seed) {
  byte[] names=Encoding.Unicode.GetBytes(@"C:\AppShelf-Lab\fixture-"+seed+"-a.txt\0"+@"C:\AppShelf-Lab\fixture-"+seed+"-b.txt\0\0");
  byte[] data=new byte[20+names.Length];data[0]=20;data[16]=1;Array.Copy(names,0,data,20,names.Length);
  return data;
 }
 public static uint WriteFiles(IntPtr h,byte seed) {return WriteBytes(h,15,Files(seed));}
 static uint Format(string name){uint f=RegisterClipboardFormat(name);if(f==0)throw new Exception("format registration");return f;}
 static byte[] Utf8(string s){return Encoding.UTF8.GetBytes(s+"\0");}
 static byte[] Unicode(string s){return Encoding.Unicode.GetBytes(s+"\0");}
 static byte[] Png(){return Convert.FromHexString("89504E470D0A1A0A0000000D4948445200000001000000010804000000B51C0C020000000B4944415478DA6364F80F00010501012718E3660000000049454E44AE426082");}
 static byte[] V5(){
  byte[] data=new byte[140];
  Action<int,uint> put=(offset,v)=>Array.Copy(BitConverter.GetBytes(v),0,data,offset,4);
  put(0,124);put(4,2);put(8,2);data[12]=1;data[14]=32;put(16,3);put(20,16);
  put(40,0x00ff0000);put(44,0x0000ff00);put(48,0x000000ff);put(52,0xff000000);put(56,0x73524742);put(108,4);
  Array.Copy(new byte[]{0,0,255,255,0,255,0,255,255,0,0,255,255,255,255,255},0,data,124,16);return data;
 }
 public static uint WriteFormat(IntPtr h,string kind){
  var html=Utf8("<html><body><!--StartFragment--><b>APPSHELF-LAB-HTML</b><!--EndFragment--></body></html>");
  var rtf=Utf8(@"{\rtf1\ansi APPSHELF-LAB-RTF}");
  switch(kind){
   case "unicode":return WriteBytes(h,13,Unicode("APPSHELF-LAB-\u042e\u043d\u0438\u043a\u043e\u0434-\U0001F642"));
   case "html":return WriteBytes(h,Format("HTML Format"),html);
   case "rtf":return WriteBytes(h,Format("Rich Text Format"),rtf);
   case "png":return WriteBytes(h,Format("PNG"),Png());
   case "dib":return WriteImage(h,1);
   case "dibv5":return WriteBytes(h,17,V5());
   case "files":return WriteFiles(h,1);
   case "mixed":return WriteMany(h,new uint[]{13,Format("HTML Format"),Format("Rich Text Format"),Format("PNG"),15},new byte[][]{Unicode("APPSHELF-LAB-MIXED"),html,rtf,Png(),Files(2)});
   case "general":return WriteMany(h,new uint[]{13,Format("HTML Format"),Format("Rich Text Format"),15},new byte[][]{Unicode("\u0421\u0442\u0440\u043e\u043a\u0430 \u211642 \U0001F980"),Utf8("<b>arbitrary test</b>"),Utf8(@"{\rtf1 arbitrary test}"),Files(1)});
   case "unknown":return WriteBytes(h,Format("HTML Format"),Utf8("NOT-A-LAB-FIXTURE"));
   case "private":return WriteMany(h,new uint[]{13,Format("ExcludeClipboardContentFromMonitorProcessing")},new byte[][]{Unicode("APPSHELF-LAB-PRIVATE"),new byte[]{1,0,0,0}});
   case "deny":return WriteMany(h,new uint[]{13,Format("CanIncludeInClipboardHistory")},new byte[][]{Unicode("APPSHELF-LAB-DENIED"),new byte[]{0,0,0,0}});
   case "malformed":return WriteMany(h,new uint[]{13,Format("CanUploadToCloudClipboard")},new byte[][]{Unicode("APPSHELF-LAB-MALFORMED"),new byte[]{2,0,0,0}});
   default:throw new Exception("unknown fixture");
  }
 }
 static uint WriteBytes(IntPtr h,uint format,byte[] bytes){return WriteMany(h,new uint[]{format},new byte[][]{bytes});}
 static uint WriteMany(IntPtr h,uint[] formats,byte[][] blobs){
  if(formats.Length!=blobs.Length||formats.Length==0)throw new Exception("fixture shape");
  IntPtr[] handles=new IntPtr[formats.Length];
  try{
   for(int i=0;i<handles.Length;i++){
    byte[] bytes=blobs[i];var mem=GlobalAlloc(0x42,(UIntPtr)bytes.Length);handles[i]=mem;
    if(mem==IntPtr.Zero)throw new Exception("alloc");
    IntPtr p=GlobalLock(mem);if(p==IntPtr.Zero)throw new Exception("lock");
    try{Marshal.Copy(bytes,0,p,bytes.Length);}finally{GlobalUnlock(mem);}
   }
   if(!OpenClipboard(h))throw new Exception("clipboard busy");
   try{
    if(!EmptyClipboard())throw new Exception("empty");
    for(int i=0;i<handles.Length;i++){
     if(SetClipboardData(formats[i],handles[i])==IntPtr.Zero)throw new Exception("write");
     handles[i]=IntPtr.Zero;
    }
   }finally{CloseClipboard();}
   return GetClipboardSequenceNumber();
  }finally{foreach(IntPtr mem in handles)if(mem!=IntPtr.Zero)GlobalFree(mem);}
 }
 // Hosted synthetic test only. Subclass our own writer to respond to WM_RENDERFORMAT.
 [UnmanagedFunctionPointer(CallingConvention.Winapi)] delegate IntPtr WindowProc(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll",EntryPoint="SetWindowLongPtrW",SetLastError=true)] static extern IntPtr SetWindowLongPtr(IntPtr h,int index,IntPtr ptr);
 [DllImport("user32.dll",EntryPoint="CallWindowProcW")] static extern IntPtr CallWindowProc(IntPtr proc,IntPtr h,uint msg,IntPtr w,IntPtr l);
 static readonly WindowProc renderProc=RenderMessage;
 static IntPtr previousProc=IntPtr.Zero;
 public static int Rendered{get;private set;}
 static IntPtr RenderMessage(IntPtr h,uint msg,IntPtr w,IntPtr l){
  if(msg==0x0305 && unchecked((uint)w.ToInt64())==Format("PNG")){
   byte[] bytes=Png();IntPtr mem=GlobalAlloc(0x42,(UIntPtr)bytes.Length);
   if(mem==IntPtr.Zero)return IntPtr.Zero;
   IntPtr p=GlobalLock(mem);if(p==IntPtr.Zero){GlobalFree(mem);return IntPtr.Zero;}
   try{Marshal.Copy(bytes,0,p,bytes.Length);}finally{GlobalUnlock(mem);}
   if(SetClipboardData(Format("PNG"),mem)==IntPtr.Zero)GlobalFree(mem);else Rendered++;
   return IntPtr.Zero;
  }
  return CallWindowProc(previousProc,h,msg,w,l);
 }
 public static uint BeginDelayedPng(IntPtr h){
  if(previousProc!=IntPtr.Zero)throw new Exception("already subclassed");
  Rendered=0;previousProc=SetWindowLongPtr(h,-4,Marshal.GetFunctionPointerForDelegate(renderProc));
  if(previousProc==IntPtr.Zero)throw new Exception("subclass");
  if(!OpenClipboard(h))throw new Exception("clipboard busy");
  try{if(!EmptyClipboard())throw new Exception("empty");SetClipboardData(Format("PNG"),IntPtr.Zero);}finally{CloseClipboard();}
  return GetClipboardSequenceNumber();
 }
 public static void EndDelayedPng(IntPtr h){
  if(previousProc!=IntPtr.Zero){SetWindowLongPtr(h,-4,previousProc);previousProc=IntPtr.Zero;}
 }
 public static void Clean(IntPtr h,uint seq) {
  if(seq==0||GetClipboardOwner()!=h||GetClipboardSequenceNumber()!=seq||!OpenClipboard(h))return;
  try{if(GetClipboardOwner()==h&&GetClipboardSequenceNumber()==seq)EmptyClipboard();}finally{CloseClipboard();}
 }
}
'@

Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class IntegratedWindow{
 [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L,T,R,B; }
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h,out Rect r);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool AllowSetForegroundWindow(uint pid);
 private delegate bool EnumWindowsCallback(IntPtr h,IntPtr data);
 [DllImport("user32.dll")] private static extern bool EnumWindows(EnumWindowsCallback callback,IntPtr data);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] private static extern int GetWindowText(IntPtr h,System.Text.StringBuilder text,int count);
 public static IntPtr FindVisibleWindow(uint pid,string title) {
  IntPtr found=IntPtr.Zero;bool ambiguous=false;
  EnumWindows(delegate(IntPtr h,IntPtr data){
   uint owner;
   if(GetWindowThreadProcessId(h,out owner)==0||owner!=pid||!IsWindowVisible(h))return true;
   var text=new System.Text.StringBuilder(512);
   if(GetWindowText(h,text,text.Capacity)<=0||!String.Equals(text.ToString(),title,StringComparison.Ordinal))return true;
   if(found!=IntPtr.Zero){ambiguous=true;return false;}
   found=h;return true;
  },IntPtr.Zero);
  return ambiguous?IntPtr.Zero:found;
 }
 [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
 [DllImport("user32.dll")] public static extern IntPtr GetFocus();
 [StructLayout(LayoutKind.Sequential)] public struct Point {public int X,Y;}
 [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Point p);
 [DllImport("user32.dll")] static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] static extern void mouse_event(uint flags,uint dx,uint dy,uint data,UIntPtr extra);
 public static bool ClickOwnedWindow(IntPtr h,uint pid){
  Rect r;uint owner;
  if(h==IntPtr.Zero||GetWindowThreadProcessId(h,out owner)==0||owner!=pid||!IsWindowVisible(h)||!GetWindowRect(h,out r))return false;
  var p=new Point{X=(r.L+r.R)/2,Y=(r.T+r.B)/2};
  if(GetAncestor(WindowFromPoint(p),2)!=h||!SetCursorPos(p.X,p.Y)||GetAncestor(WindowFromPoint(p),2)!=h)return false;
  mouse_event(2,0,0,0,UIntPtr.Zero);mouse_event(4,0,0,0,UIntPtr.Zero);return true;
 }
 [DllImport("user32.dll")] static extern void keybd_event(byte vk,byte scan,uint flags,UIntPtr extra);
 public static void Tap(byte key){keybd_event(key,0,0,UIntPtr.Zero);keybd_event(key,0,2,UIntPtr.Zero);}
 public static void Chord(byte key,bool shift){
  keybd_event(0x11,0,0,UIntPtr.Zero);if(shift)keybd_event(0x10,0,0,UIntPtr.Zero);
  keybd_event(key,0,0,UIntPtr.Zero);keybd_event(key,0,2,UIntPtr.Zero);
  if(shift)keybd_event(0x10,0,2,UIntPtr.Zero);keybd_event(0x11,0,2,UIntPtr.Zero);
 }
 [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h,uint flags);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h,System.Text.StringBuilder s,int n);
 public static string ClassName(IntPtr h){var b=new System.Text.StringBuilder(256);GetClassName(h,b,b.Capacity);return b.ToString();}
 [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h,int mode);
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll", SetLastError=true)] public static extern bool PostMessage(IntPtr h,uint msg,IntPtr w,IntPtr l);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint pid);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll", SetLastError=true)] public static extern bool RegisterHotKey(IntPtr h,int id,uint modifiers,uint key);
 [DllImport("user32.dll", SetLastError=true)] public static extern bool UnregisterHotKey(IntPtr h,int id);
 [DllImport("user32.dll", SetLastError=true)] static extern IntPtr SendMessageTimeout(IntPtr h,uint msg,IntPtr w,IntPtr l,uint flags,uint timeout,out UIntPtr result);
 [DllImport("kernel32.dll", SetLastError=true)] public static extern uint WaitForSingleObject(IntPtr h,uint timeout);
 [DllImport("kernel32.dll", SetLastError=true)] public static extern bool GetExitCodeProcess(IntPtr h,out uint code);
 public static bool Responds(IntPtr h,uint pid) {
  uint owner; UIntPtr result;
  return h!=IntPtr.Zero && GetWindowThreadProcessId(h,out owner)!=0 && owner==pid &&
   IsWindowVisible(h) && SendMessageTimeout(h,0,IntPtr.Zero,IntPtr.Zero,3,250,out result)!=IntPtr.Zero;
 }
}
'@
[void][IntegratedWindow]::SetProcessDPIAware()
$reportPath=[IO.Path]::GetFullPath($Report);New-Item -ItemType Directory -Force $reportPath|Out-Null
$root=Join-Path $env:RUNNER_TEMP ('iced-lab-'+[Guid]::NewGuid().ToString('N'))
$cleanupRoot=$root
if($CandidateOnly){$root=Join-Path $root 'Plugins/Data/mishakov1c.clipboard';New-Item -ItemType Directory -Force $root|Out-Null}
$writer=New-Object Windows.Forms.Form;$hwnd=$writer.Handle;$last=[uint32]0
$env:APPSHELF_LAB_OWNER="$PID";if($GeneralOnly){$env:APPSHELF_LAB_GENERAL="1"}else{Remove-Item Env:APPSHELF_LAB_GENERAL -ErrorAction SilentlyContinue};$results=[Collections.Generic.List[object]]::new();$script:id=0;$p=$null;$children=[Collections.Generic.List[int]]::new()
function Record($metric,$value,$unit){$results.Add([pscustomobject]@{metric=$metric;value=$value;unit=$unit});Write-Host "$metric | $value $unit"}
function ReadExact($s,[int]$n,[int]$timeout=15000){
 $b=[byte[]]::new($n);$offset=0
 while($offset -lt $n){$t=$s.ReadAsync($b,$offset,$n-$offset);if($RestoreOnly -or $FormatsOnly){$sw=[Diagnostics.Stopwatch]::StartNew();while(-not $t.IsCompleted -and $sw.ElapsedMilliseconds -lt $timeout){[Windows.Forms.Application]::DoEvents();Start-Sleep -Milliseconds 10};if(-not $t.IsCompleted){throw 'IPC timeout'}}elseif(-not $t.Wait($timeout)){throw 'IPC timeout'};$got=$t.Result;if($got -eq 0){throw 'IPC EOF'};$offset+=$got}
 return ,$b
}
function Request([string]$method,$extra=@{},[int]$timeout=15000,[hashtable]$Timings=$null){
 $script:id++;$request=@{id=$script:id;apiVersion=1;method=$method}
 foreach($k in $extra.Keys){$request[$k]=$extra[$k]}
 $bytes=[Text.Encoding]::UTF8.GetBytes(($request|ConvertTo-Json -Compress))
 $s=$p.StandardInput.BaseStream;$h=[BitConverter]::GetBytes([uint32]$bytes.Length)
 if($null -ne $Timings){$Timings.start=[Diagnostics.Stopwatch]::GetTimestamp()}
 $s.Write($h,0,4);$s.Write($bytes,0,$bytes.Length);$s.Flush()
 $o=$p.StandardOutput.BaseStream
 try{
  $n=[BitConverter]::ToUInt32((ReadExact $o 4 $timeout),0)
  if($n -lt 1 -or $n -gt 65536){throw 'IPC response length'}
  $r=[Text.Encoding]::UTF8.GetString((ReadExact $o $n $timeout))|ConvertFrom-Json
 }catch{throw "IPC request '$method' (id $script:id) failed: $_"}
 if($null -ne $Timings){$Timings.reply=[Diagnostics.Stopwatch]::GetTimestamp()}
 if($r.id -ne $script:id -or $r.apiVersion -ne 1 -or -not $r.ok){throw "Request $method failed: $($r.error)"}
 return $r
}
function ActivateWriter{
 $writer.Show();$writer.Activate()
 $sw=[Diagnostics.Stopwatch]::StartNew()
 do{
  [void][IntegratedWindow]::SetForegroundWindow($writer.Handle);[Windows.Forms.Application]::DoEvents()
  if([IntegratedWindow]::GetForegroundWindow() -eq $writer.Handle){return}
  $writer.TopMost=$true;[Windows.Forms.Application]::DoEvents()
  if([IntegratedWindow]::ClickOwnedWindow($writer.Handle,[uint32]$PID)){[Windows.Forms.Application]::DoEvents()}
  $writer.TopMost=$false
  if([IntegratedWindow]::GetForegroundWindow() -eq $writer.Handle){return}
  Start-Sleep -Milliseconds 50
 }while($sw.ElapsedMilliseconds -lt 5000)
 throw "Synthetic writer foreground unavailable: expected=$($writer.Handle), actual=$([IntegratedWindow]::GetForegroundWindow())"
}
function WaitCount([int]$expected){$s=[Diagnostics.Stopwatch]::StartNew();do{if($FormatsOnly){[Windows.Forms.Application]::DoEvents()};if((Request 'labCount').count -eq $expected){return};Start-Sleep -Milliseconds 50}while($s.ElapsedMilliseconds -lt 8000);throw "Expected $expected captures"}
function WaitWindow([int]$child,[string]$title){
 $s=[Diagnostics.Stopwatch]::StartNew();$u=[Diagnostics.Process]::GetProcessById($child)
 # Keep a process handle open across exit, including for a process launched by the host.
 [void]$u.Handle
 do{
  $u.Refresh();if($u.HasExited){throw "UI exited during startup: $($u.ExitCode)"}
  # Owned top-level windows are excluded by Process.MainWindowHandle.
  $h=[IntegratedWindow]::FindVisibleWindow([uint32]$child,$title)
  if([IntegratedWindow]::Responds($h,[uint32]$child)){
   Start-Sleep -Milliseconds 500
   $u.Refresh();if($u.HasExited){throw "UI exited during initialization: $($u.ExitCode)"}
   if([IntegratedWindow]::FindVisibleWindow([uint32]$child,$title) -eq $h -and [IntegratedWindow]::Responds($h,[uint32]$child)){
    Write-Host "UI ready: PID $child, HWND $h";return $u
   }
  }
  Start-Sleep -Milliseconds 25
 }while($s.ElapsedMilliseconds -lt 15000)
 $u.Dispose();throw "UI window not ready: $title"
}
function SettingsWindow($proc){
 $h=[IntegratedWindow]::FindVisibleWindow([uint32]$proc.Id,'ClipboardPlugin — Settings')
 if(-not [IntegratedWindow]::Responds($h,[uint32]$proc.Id)){throw "Settings HWND unavailable for PID $($proc.Id)"}
 return $h
}
function OpenHistory([int]$n){
 $r=Request 'invoke' @{commandId='open'};$children.Add([int]$r.uiPid)
 return (WaitWindow $r.uiPid "AppShelf — Clipboard ($n)")
}
function CloseUI($u){
 $u.Refresh();$h=$u.MainWindowHandle;$childId=$u.Id;[uint32]$ownerId=0
 if($h -eq [IntPtr]::Zero -or [IntegratedWindow]::GetWindowThreadProcessId($h,[ref]$ownerId) -eq 0 -or $ownerId -ne $childId){throw "UI HWND ownership mismatch for PID $childId"}
 $sw=[Diagnostics.Stopwatch]::StartNew()
 if(-not [IntegratedWindow]::PostMessage($h,0x10,[IntPtr]::Zero,[IntPtr]::Zero)){throw "WM_CLOSE failed: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"}
 $wait=[IntegratedWindow]::WaitForSingleObject($u.Handle,5000)
 if($wait -eq 258){
  $u.Refresh();throw "UI close timeout: PID $childId, HWND $h, current HWND $($u.MainWindowHandle), elapsed $($sw.ElapsedMilliseconds) ms"
 }
 if($wait -ne 0){throw "Native process wait failed: result $wait, Win32 $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"}
 [uint32]$code=0
 if(-not [IntegratedWindow]::GetExitCodeProcess($u.Handle,[ref]$code)){throw 'Cannot read child exit code'}
 Write-Host "UI closed: PID $childId, exit $code, elapsed $($sw.ElapsedMilliseconds) ms"
 if($code -ne 0){throw "UI nonzero exit: $code"}
 $u.Dispose()
 if(-not $CandidateOnly -and (Request 'labStatus').historyPid -ne 0){throw 'Closed UI still registered'}
}
function Sample($name,$u=$null,[int]$seconds=12){
 Start-Sleep -Seconds 4;$p.Refresh();$c0=$p.TotalProcessorTime.TotalMilliseconds;$c1=0
 if($u){$u.Refresh();$c1=$u.TotalProcessorTime.TotalMilliseconds}
 $s=[Diagnostics.Stopwatch]::StartNew();Start-Sleep -Seconds $seconds
 $p.Refresh();if($p.HasExited){throw 'Host exited'}
 $ws=$p.WorkingSet64;$priv=$p.PrivateMemorySize64;$cpu=$p.TotalProcessorTime.TotalMilliseconds-$c0
 Record "$name host WS" ([Math]::Round($ws/1MB,2)) 'MiB'
 Record "$name host private" ([Math]::Round($priv/1MB,2)) 'MiB'
 if($u){$u.Refresh();if($u.HasExited){throw 'UI exited'};Record "$name UI WS" ([Math]::Round($u.WorkingSet64/1MB,2)) 'MiB';Record "$name UI private" ([Math]::Round($u.PrivateMemorySize64/1MB,2)) 'MiB';$ws+=$u.WorkingSet64;$priv+=$u.PrivateMemorySize64;$cpu+=$u.TotalProcessorTime.TotalMilliseconds-$c1}
 Record "$name summed WS" ([Math]::Round($ws/1MB,2)) 'MiB'
 Record "$name summed private" ([Math]::Round($priv/1MB,2)) 'MiB'
 Record "$name summed CPU one core" ([Math]::Round(100*$cpu/$s.Elapsed.TotalMilliseconds,3)) '%'
}
function Screenshot($u,$name){
 $u.Refresh();$h=$u.MainWindowHandle;[void][IntegratedWindow]::ShowWindow($h,9);[void][IntegratedWindow]::SetForegroundWindow($h);Start-Sleep -Milliseconds 500
 if([IntegratedWindow]::GetForegroundWindow() -ne $h){throw 'Screenshot foreground unavailable'}
 $r=New-Object IntegratedWindow+Rect;if(-not [IntegratedWindow]::GetWindowRect($h,[ref]$r)){throw 'Window rect'}
 $b=[Drawing.Bitmap]::new(($r.R-$r.L),($r.B-$r.T));$g=[Drawing.Graphics]::FromImage($b)
 try{$g.CopyFromScreen($r.L,$r.T,0,0,$b.Size);$b.Save((Join-Path $reportPath "$name.png"),[Drawing.Imaging.ImageFormat]::Png)}finally{$g.Dispose();$b.Dispose()}
}
try{
 $exe=(Resolve-Path $Exe).Path;$psi=[Diagnostics.ProcessStartInfo]::new($exe);$psi.UseShellExecute=$false;$psi.CreateNoWindow=$true
 $psi.RedirectStandardInput=$true;$psi.RedirectStandardOutput=$true;$psi.RedirectStandardError=$true;$psi.StandardInputEncoding=[Text.UTF8Encoding]::new($false,$true)
 if(-not ($CandidateOnly -or $ManagerOnly -or $QuickOnly -or $PrivacyOnly -or $RestoreOnly -or $FormatsOnly -or $GeneralOnly)){
  $psi.Environment['APPSHELF_LAB_HISTORY']='CB010'
 }
 $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-PREEXISTING')
 $p=[Diagnostics.Process]::Start($psi);$err=$p.StandardError.ReadToEndAsync()
 if($CandidateOnly){
  [void](Request 'hello' @{pluginId='mishakov1c.clipboard';pluginVersion='0.5.11';locale='en-US';dataDirectory=$root})
  [void](Request 'startBackground')
  $db=Join-Path $root 'history.sqlite'
  if(-not(Test-Path $db)){throw 'Enabled candidate did not start recording'}
  $widgets=(Request 'getWidgets').widgets
  if($widgets.Count -ne 1 -or $widgets[0].id -ne 'clipboard' -or $widgets[0].kind -ne 'indicator' -or $widgets[0].elements[1].commandId -ne 'open' -or $widgets[0].elements[0].label -cne 'Recording'){throw 'Candidate indicator incorrect'}
  foreach($method in @('labRecord','labSeed','labStatus','labPrivacy','labPaste','labInspect')){
   $rejected=$false;try{[void](Request $method)}catch{if($_.Exception.Message -match 'Unsupported command'){$rejected=$true}else{throw}}
   if(-not $rejected){throw 'Candidate accepted laboratory command'}
  }
  $s0=Request 'settings';$children.Add([int]$s0.uiPid);$s=WaitWindow $s0.uiPid 'ClipboardPlugin — Settings'
  $u=OpenHistory 0;CloseUI $u
  ActivateWriter
  # Default physical history shortcut in the production candidate.
  [IntegratedWindow]::Chord(0x48,$true)
  $sw=[Diagnostics.Stopwatch]::StartNew();$historyWindow=$null
  do{$historyWindow=Get-Process -Name clipboard_integrated_ui -ErrorAction SilentlyContinue|Where-Object {$_.MainWindowTitle -eq 'AppShelf — Clipboard (0)'}|Select-Object -First 1;if($historyWindow){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 8000)
  if(-not $historyWindow){throw 'Default history shortcut did not open manager'}
  $children.Add([int]$historyWindow.Id);$historyWindow=WaitWindow $historyWindow.Id 'AppShelf — Clipboard (0)';CloseUI $historyWindow
  Record 'candidate default history hotkey opens manager' 1 'pass'
  ActivateWriter
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-CANDIDATE');Start-Sleep -Milliseconds 600
  $u=OpenHistory 1;CloseUI $u
  [void][IntegratedWindow]::SetForegroundWindow((SettingsWindow $s));Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne (SettingsWindow $s)){throw 'Candidate settings foreground unavailable'}
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'png');Start-Sleep -Milliseconds 600
  $u=OpenHistory 2;CloseUI $u
  [void][IntegratedWindow]::SetForegroundWindow((SettingsWindow $s));Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne (SettingsWindow $s)){throw 'Candidate settings foreground unavailable'}
  [IntegratedWindow]::Chord(0x52,$false);Start-Sleep -Milliseconds 2200
  if((Request 'getWidgets').widgets[0].elements[0].label -cne 'Paused'){throw 'Candidate pause failed'}
  ActivateWriter;$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-PAUSED');Start-Sleep -Milliseconds 600
  $u=OpenHistory 2;CloseUI $u
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Candidate shutdown failed'}
  if([IntegratedWindow]::WaitForSingleObject($s.Handle,5000) -ne 0){throw 'Candidate settings orphan'};$s.Dispose();$p.Dispose()
  $script:id=0;$p=[Diagnostics.Process]::Start($psi);$err=$p.StandardError.ReadToEndAsync()
  [void](Request 'hello' @{pluginId='mishakov1c.clipboard';pluginVersion='0.5.11';locale='en-US';dataDirectory=$root});[void](Request 'startBackground')
  ActivateWriter;$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-CANDIDATE-RESTART');Start-Sleep -Milliseconds 600
  $u=OpenHistory 2;CloseUI $u
  if((Request 'getWidgets').widgets[0].elements[0].label -cne 'Paused'){throw 'Pause lost on restart'}
  $s0=Request 'settings';$children.Add([int]$s0.uiPid);$s=WaitWindow $s0.uiPid 'ClipboardPlugin — Settings'
  [void][IntegratedWindow]::SetForegroundWindow((SettingsWindow $s));Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne (SettingsWindow $s)){throw 'Candidate resume foreground unavailable'}
  [IntegratedWindow]::Chord(0x52,$false);Start-Sleep -Milliseconds 2200
  if((Request 'getWidgets').widgets[0].elements[0].label -cne 'Recording'){throw 'Resume failed'}
  ActivateWriter;$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-RESUMED');Start-Sleep -Milliseconds 600
  $u=OpenHistory 3;CloseUI $u
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Candidate restart shutdown failed'}
  if([IntegratedWindow]::WaitForSingleObject($s.Handle,5000) -ne 0){throw 'Candidate settings orphan'};$s.Dispose();$p.Dispose()
  $script:id=0;$p=[Diagnostics.Process]::Start($psi);$err=$p.StandardError.ReadToEndAsync()
  [void](Request 'hello' @{pluginId='mishakov1c.clipboard';pluginVersion='0.5.11';locale='en-US';dataDirectory=$root});[void](Request 'startBackground')
  ActivateWriter;$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-AUTO-RESTART');Start-Sleep -Milliseconds 600
  $u=OpenHistory 4;CloseUI $u
  # Actual package keyboard paste: isolated test writer only.
  $s0=Request 'settings';$children.Add([int]$s0.uiPid);$s=WaitWindow $s0.uiPid 'ClipboardPlugin — Settings'
  [void][IntegratedWindow]::SetForegroundWindow((SettingsWindow $s));Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne (SettingsWindow $s)){throw 'Candidate hotkey settings not foreground'}
  [IntegratedWindow]::Chord(0x34,$false);Start-Sleep -Milliseconds 2300
  if((Get-Content -Raw (Join-Path $root 'hotkey.json')|ConvertFrom-Json) -ne 0x4A){throw 'Candidate quick shortcut configuration failed'}
  $field=[Windows.Forms.TextBox]::new();$field.Multiline=$true;$field.Dock='Fill';$writer.Controls.Add($field)
  $writer.Show();ActivateWriter;[void]$field.Focus();[Windows.Forms.Application]::DoEvents()
  if([IntegratedWindow]::GetForegroundWindow() -ne $writer.Handle -or [IntegratedWindow]::GetFocus() -ne $field.Handle){throw 'Candidate original field not focused'}
  [IntegratedWindow]::Chord(0x4A,$true)
  $q=$null;$sw=[Diagnostics.Stopwatch]::StartNew()
  do{
   [Windows.Forms.Application]::DoEvents()
   $q=Get-Process -Name clipboard_integrated_ui -ErrorAction SilentlyContinue|Where-Object {$_.MainWindowTitle -eq 'Clipboard — Quick access'}|Select-Object -First 1
   if($q){break};Start-Sleep -Milliseconds 50
  }while($sw.ElapsedMilliseconds -lt 8000)
  if(-not $q){throw 'Candidate hotkey quick window missing'}
  $children.Add([int]$q.Id);[void][IntegratedWindow]::SetForegroundWindow($q.MainWindowHandle);Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne $q.MainWindowHandle){throw 'Candidate quick not foreground'}
  [IntegratedWindow]::Tap(0x0D)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{[Windows.Forms.Application]::DoEvents();$q.Refresh();if($q.HasExited -and $field.Text -eq 'APPSHELF-LAB-AUTO-RESTART'){break};Start-Sleep -Milliseconds 25}while($sw.ElapsedMilliseconds -lt 8000)
  if(-not $q.HasExited -or $field.Text -ne 'APPSHELF-LAB-AUTO-RESTART'){throw 'Candidate Enter paste or close failed'}
  $q.Dispose();$u=OpenHistory 4;CloseUI $u
  Record 'production quick Enter paste, original field, no duplicate, closes' 1 'pass'
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Candidate auto restart shutdown failed'}
  Record 'candidate auto start, foreground PNG, indicator, durable pause/resume, auto restart' 1 'pass'
  if([IntegratedWindow]::WaitForSingleObject($s.Handle,5000) -ne 0){throw 'Candidate settings orphan after quick paste'}
  $s.Dispose();$p.Dispose();$script:id=0
  $p=[Diagnostics.Process]::Start($psi);$err=$p.StandardError.ReadToEndAsync()
  $version=(Get-Content (Join-Path $PSScriptRoot '../plugin.json') -Raw|ConvertFrom-Json).version
  [void](Request 'hello' @{pluginId='mishakov1c.clipboard';pluginVersion=$version;locale='ru-RU';dataDirectory=$root})
  [void](Request 'startBackground')
  $s0=Request 'settings';$children.Add([int]$s0.uiPid);$s=WaitWindow $s0.uiPid 'ClipboardPlugin — Настройки'
  & (Join-Path $PSScriptRoot 'tests/CompactSettings.ps1') -Child $s -Data $root -OutputFolder $reportPath
  Record 'candidate settings: real fit, separate scroll gutter, diagnostic wheel, Tab and save' 1 'pass'
  # Write the default History binding through the real keyboard handler.
  Start-Sleep -Milliseconds 1800
  $settingsHandle=[IntegratedWindow]::FindVisibleWindow([uint32]$s.Id,'ClipboardPlugin — Настройки')
  if($settingsHandle -eq [IntPtr]::Zero -or [IntegratedWindow]::GetForegroundWindow() -ne $settingsHandle){throw 'Lost RU settings foreground'}
  [IntegratedWindow]::Chord(0x74,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  while(-not (Test-Path (Join-Path $root 'history-hotkey.json')) -and $sw.ElapsedMilliseconds -lt 5000){Start-Sleep -Milliseconds 50}
  if((Get-Content -Raw (Join-Path $root 'history-hotkey.json')|ConvertFrom-Json) -ne 0x48){throw 'History binding missing'}
  if((Get-Content -Raw (Join-Path $root 'hotkey.json')|ConvertFrom-Json) -ne 0x4A){throw 'Quick binding changed'}
  $history=Request 'invoke' @{commandId='open'};$children.Add([int]$history.uiPid)
  $u=WaitWindow $history.uiPid 'AppShelf — Буфер обмена (4)'
  & (Join-Path $PSScriptRoot 'tests/CompactHistory.ps1') -Child $u -Data $root -OutputFolder $reportPath -Case ru
  CloseUI $u
  Record 'candidate compact RU history at both toolbar widths' 1 'pass'
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Candidate RU settings shutdown failed'}
  if([IntegratedWindow]::WaitForSingleObject($s.Handle,5000) -ne 0){throw 'Candidate RU settings orphan'}
  # Snapshot the closed synthetic CI profile, outside uploaded reports.
  $fixture=Join-Path $env:RUNNER_TEMP 'clipboard-upgrade-synthetic'
  [void](New-Item -ItemType Directory -Path $fixture -ErrorAction Stop)
  foreach($name in @('history.sqlite','privacy.json','hotkey.json','history-hotkey.json')){
   Copy-Item -LiteralPath (Join-Path $root $name) -Destination (Join-Path $fixture $name)
  }
  $s.Dispose()
  return
 }
 [void](Request 'hello' @{pluginId='mishakov1c.clipboard.icedlab';pluginVersion='0.0.1';locale='en-US';dataDirectory=$root})
 [void](Request 'startBackground');WaitCount 0
 if(Test-Path $root){throw 'Data created before opt-in'}
 if($PrivacyOnly){
  $exeName=([Diagnostics.Process]::GetCurrentProcess().ProcessName+'.exe')
  [void](Request 'labPrivacy' @{exclusions=@($exeName.ToUpperInvariant())})
  $policyPath=Join-Path $root 'privacy.json'
  $policy=Get-Content -Raw $policyPath|ConvertFrom-Json
  if($policy.exclusions.Count -ne 1 -or $policy.exclusions[0] -cne $exeName.ToLowerInvariant()){throw 'Privacy normalization failed'}
  $invalid=$false
  try{[void](Request 'labPrivacy' @{exclusions=@('C:\bad.exe')})}catch{if($_.Exception.Message -match 'Invalid executable name'){$invalid=$true}else{throw}}
  if(-not $invalid){throw 'Invalid exclusion accepted'}
  [void](Request 'labRecord');Start-Sleep -Milliseconds 350;WaitCount 0
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-EXCLUDED');Start-Sleep -Milliseconds 600;WaitCount 0
  [void](Request 'labPrivacy' @{exclusions=@()});Start-Sleep -Milliseconds 350;WaitCount 0
  ActivateWriter
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-ALLOWED');WaitCount 1
  $u=OpenHistory 1
  [void][IntegratedWindow]::SetForegroundWindow($u.MainWindowHandle);Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne $u.MainWindowHandle){throw 'Excluded plugin foreground unavailable'}
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-FOREGROUND-ALLOWED');WaitCount 2
  [void](Request 'labPrivacy' @{exclusions=@('clipboard_integrated_ui.exe')})
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-FOREGROUND-EXCLUDED');Start-Sleep -Milliseconds 600;WaitCount 2
  $d=(Request 'labStatus').diagnostics
  if($d.counts[5] -lt 1 -or $d.counts[6] -lt 1 -or -not($d.recent|Where-Object {$_.detail -eq 'clipboard_integrated_ui.exe'})){throw 'Diagnostic exclusions mismatch'}
  Record 'default plugin foreground allowed; explicit exclusion and diagnostic detail honored' 1 'pass'
  [void](Request 'labPrivacy' @{exclusions=@()})
  CloseUI $u;ActivateWriter
  [void](Request 'labStop')
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-PAUSED');Start-Sleep -Milliseconds 350;WaitCount 2
  [void](Request 'labRecord');Start-Sleep -Milliseconds 350;WaitCount 2
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-RESUMED');WaitCount 3
  [void](Request 'labStop')
  'invalid json'|Set-Content -Encoding utf8 $policyPath
  $rejected=$false
  try{[void](Request 'labRecord')}catch{if($_.Exception.Message -match 'Invalid privacy settings'){$rejected=$true}else{throw}}
  if(-not $rejected -or (Request 'labStatus').recording){throw 'Corrupt policy did not fail closed'}
  [void](Request 'labPrivacy' @{exclusions=@($exeName)})
  $settings=Request 'settings';$children.Add([int]$settings.uiPid);$s=WaitWindow $settings.uiPid 'ClipboardPlugin — Settings'
  [void][IntegratedWindow]::SetForegroundWindow((SettingsWindow $s));Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne (SettingsWindow $s)){throw 'Privacy settings foreground unavailable'}
  [IntegratedWindow]::Chord(0x45,$false);Start-Sleep -Milliseconds 150
  [IntegratedWindow]::Chord(0x41,$false);[IntegratedWindow]::Tap(8)
  [Windows.Forms.SendKeys]::SendWait('notepad.exe');[IntegratedWindow]::Chord(0x53,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{$policy=Get-Content -Raw $policyPath|ConvertFrom-Json;if($policy.exclusions.Count -eq 1 -and $policy.exclusions[0] -eq 'notepad.exe'){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 5000)
  if($policy.exclusions.Count -ne 1 -or $policy.exclusions[0] -ne 'notepad.exe'){throw 'UI exclusion save failed'}
  Start-Sleep -Milliseconds 2200
  [IntegratedWindow]::Chord(0x52,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{$recording=(Request 'labStatus').recording;if($recording){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 5000)
  if(-not $recording){throw 'UI explicit consent failed'}
  Start-Sleep -Milliseconds 2200
  [IntegratedWindow]::Chord(0x52,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{$recording=(Request 'labStatus').recording;if(-not $recording){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 5000)
  if($recording){throw 'UI pause failed'}
  if(-not [IntegratedWindow]::PostMessage((SettingsWindow $s),0x10,[IntPtr]::Zero,[IntPtr]::Zero)){throw 'Privacy settings close post failed'}
  $closeClock=[Diagnostics.Stopwatch]::StartNew()
  do{[Windows.Forms.Application]::DoEvents();if([IntegratedWindow]::WaitForSingleObject($s.Handle,25) -eq 0){break}}while($closeClock.ElapsedMilliseconds -lt 5000)
  if([IntegratedWindow]::WaitForSingleObject($s.Handle,0) -ne 0){throw 'Privacy settings close failed'};$s.Dispose()
  Record 'actual privacy editor, explicit consent and pause' 1 'pass'
  [void](Request 'labPrivacy' @{exclusions=@($exeName)})
  [void](Request 'labRecord');$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-EXCLUDED-AGAIN');Start-Sleep -Milliseconds 600;WaitCount 3
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Privacy host shutdown failed'}
  Record 'owner exclusion, policy changes, pause/resume, invalid policy fail closed' 1 'pass'
  $p.Dispose();$script:id=0;$p=[Diagnostics.Process]::Start($psi);$err=$p.StandardError.ReadToEndAsync()
  [void](Request 'hello' @{pluginId='mishakov1c.clipboard.icedlab';pluginVersion='0.0.1';locale='en-US';dataDirectory=$root})
  [void](Request 'startBackground')
  if((Request 'labStatus').recording){throw 'Recording automatically resumed'}
  $policy=Get-Content -Raw $policyPath|ConvertFrom-Json
  if($policy.exclusions[0] -ne $exeName){throw 'Exclusion lost on restart'}
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Privacy restart shutdown failed'}
  Record 'session consent not restored, exclusions persisted' 1 'pass'
  return
 }
 if($ManagerOnly){
  [void](Request 'labRecord');Start-Sleep -Milliseconds 350
  foreach($v in @('APPSHELF-LAB-ALPHA','APPSHELF-LAB-BETA','APPSHELF-LAB-GAMMA')){$last=[SyntheticClipboard]::Write($hwnd,$v);Start-Sleep -Milliseconds 100}
  WaitCount 3
  $u=OpenHistory 3
  function ActivateUI($proc){
   $proc.Refresh();if($proc.HasExited){throw 'UI exited early'}
   $h=$proc.MainWindowHandle
   if($h -eq [IntPtr]::Zero){$h=SettingsWindow $proc}
   [void][IntegratedWindow]::SetForegroundWindow($h);Start-Sleep -Milliseconds 150
   if([IntegratedWindow]::GetForegroundWindow() -ne $h){throw 'UI foreground unavailable'}
  }
  function WaitTitle($proc,[int]$count){
   $sw=[Diagnostics.Stopwatch]::StartNew()
   do{$proc.Refresh();if($proc.HasExited){throw 'UI exited early'};if($proc.MainWindowTitle -eq "AppShelf — Clipboard ($count)"){return};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 8000)
   throw "Expected history title count $count, got $($proc.MainWindowTitle)"
  }
  function WaitFlags([int]$count,[int]$pins,[int]$favorites){
   $sw=[Diagnostics.Stopwatch]::StartNew()
   do{$r=Request 'labInspect';if($r.count -eq $count -and $r.pinned -eq $pins -and $r.favorite -eq $favorites){return};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 5000)
   throw "Manager flags mismatch: count=$($r.count) pinned=$($r.pinned) favorite=$($r.favorite)"
  }
  ActivateUI $u
  [IntegratedWindow]::Chord(0x46,$false);Start-Sleep -Milliseconds 150
  [Windows.Forms.SendKeys]::SendWait('BETA');WaitTitle $u 1
  [IntegratedWindow]::Chord(0x50,$false);WaitFlags 3 1 0
  [IntegratedWindow]::Chord(0x44,$false);WaitFlags 3 1 1
  [IntegratedWindow]::Chord(0x41,$false);[IntegratedWindow]::Tap(8);WaitTitle $u 3
  & (Join-Path $PSScriptRoot 'tests/CompactHistory.ps1') -Child $u -Data $root -OutputFolder $reportPath -Case protected
  WaitFlags 3 1 1
  ActivateWriter;$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-DELTA');WaitCount 4;WaitTitle $u 4
  ActivateUI $u;[IntegratedWindow]::Chord(0x2E,$false);Start-Sleep -Milliseconds 200;[IntegratedWindow]::Tap(0x1B);WaitFlags 4 1 1
  [IntegratedWindow]::Chord(0x2E,$false);Start-Sleep -Milliseconds 200;[IntegratedWindow]::Tap(0x0D);WaitFlags 1 1 1;WaitTitle $u 1
  [IntegratedWindow]::Chord(0x2E,$true);Start-Sleep -Milliseconds 200;[IntegratedWindow]::Tap(0x0D);WaitFlags 0 0 0;WaitTitle $u 0
  CloseUI $u
  Record 'actual manager search, pin, favorite, live refresh, cancel, clear unpinned/all' 1 'pass'
  ActivateWriter
  if(-not [IntegratedWindow]::AllowSetForegroundWindow([uint32]$p.Id)){throw 'Synthetic settings caller could not grant host foreground permission'}
  $settings=Request 'settings';$children.Add([int]$settings.uiPid);$s=WaitWindow $settings.uiPid 'ClipboardPlugin — Settings'
  if([IntegratedWindow]::GetForegroundWindow() -ne (SettingsWindow $s)){throw 'Explicit settings open did not receive foreground'}
  Record 'explicit settings open receives foreground' 1 'pass'
  $reserveId=0x6671
  if(-not [IntegratedWindow]::RegisterHotKey($hwnd,$reserveId,0x4006,0x4A)){throw 'Cannot reserve settings test shortcut'}
  try{
   ActivateUI $s;[IntegratedWindow]::Chord(0x34,$false);Start-Sleep -Milliseconds 2300
   if((Request 'labStatus').hotkey -ne 0){throw 'Settings UI conflict accepted'}
  }finally{[void][IntegratedWindow]::UnregisterHotKey($hwnd,$reserveId)}
  ActivateUI $s;[IntegratedWindow]::Chord(0x34,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{$active=(Request 'labStatus').hotkey;if($active -eq 0x4A){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 5000)
  if($active -ne 0x4A){throw 'Settings UI registration failed'}
  if((Get-Content -Raw (Join-Path $root 'hotkey.json')|ConvertFrom-Json) -ne 0x4A){throw 'Settings persistence failed'}
  # Host state changes before the UI has processed its acknowledgement.
  # Let the settings UI consume it before issuing a separate command.
  Start-Sleep -Milliseconds 2300
  ActivateUI $s;[IntegratedWindow]::Chord(0x74,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{$active=(Request 'labStatus').historyHotkey;if($active -eq 0x48){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 5000)
  if($active -ne 0x48){throw "Settings history shortcut registration failed: active=$active"}
  if((Get-Content -Raw (Join-Path $root 'history-hotkey.json')|ConvertFrom-Json) -ne 0x48){throw 'Settings history shortcut persistence failed'}
  [void](Request 'labStop');[void](Request 'shutdown')
  if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Manager host shutdown failed'}
  if([IntegratedWindow]::WaitForSingleObject($s.Handle,5000) -ne 0){throw 'Settings orphan'};$s.Dispose();$p.Dispose()
  $script:id=0;$p=[Diagnostics.Process]::Start($psi);$err=$p.StandardError.ReadToEndAsync()
  [void](Request 'hello' @{pluginId='mishakov1c.clipboard.icedlab';pluginVersion='0.0.1';locale='en-US';dataDirectory=$root});[void](Request 'startBackground')
  if((Request 'labStatus').hotkey -ne 0x4A -or (Request 'labStatus').historyHotkey -ne 0x48){throw 'Shortcuts not restored after restart'}
  $settings=Request 'settings';$children.Add([int]$settings.uiPid);$s=WaitWindow $settings.uiPid 'ClipboardPlugin — Settings'
  ActivateUI $s;[IntegratedWindow]::Chord(0x31,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{$active=(Request 'labStatus').hotkey;if($active -eq 0){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 5000)
  if($active -ne 0){throw 'Settings UI disable failed'}
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Restarted host shutdown failed'}
  if([IntegratedWindow]::WaitForSingleObject($s.Handle,5000) -ne 0){throw 'Restarted settings orphan'};$s.Dispose()
  Record 'actual settings shortcut selection, conflict, persistence, restart, disable' 1 'pass'
  & (Join-Path $PSScriptRoot 'tests/history_startup/Run.ps1') -LabHost $exe
  Record 'CB001 history IPC, redraw, responsive window, reactivation and exit' 1 'pass'
  return
 }
 if($RestoreOnly){
  [void](Request 'labRecord');Start-Sleep -Milliseconds 350
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'mixed');WaitCount 1
  [void](Request 'labRestore' @{fixture='mixed';plain=$false});[void](Request 'labVerifyRestore' @{fixture='mixed';plain=$false})
  [void](Request 'labRestore' @{fixture='mixed';plain=$true});[void](Request 'labVerifyRestore' @{fixture='mixed';plain=$true})
  Start-Sleep -Milliseconds 350;WaitCount 1
  $field=[Windows.Forms.TextBox]::new();$field.Multiline=$true;$field.Dock='Fill';$writer.Controls.Add($field)
  $writer.Text='AppShelf isolated paste target';$writer.Show();$writer.Activate()
  $targetReady=[Diagnostics.Stopwatch]::StartNew()
  do{
   [void][IntegratedWindow]::SetForegroundWindow($writer.Handle)
   $writer.Activate();[void]$field.Focus();[Windows.Forms.Application]::DoEvents()
   if([IntegratedWindow]::GetForegroundWindow() -eq $writer.Handle -and [IntegratedWindow]::GetFocus() -eq $field.Handle -and [IntegratedWindow]::GetAncestor($field.Handle,2) -eq $writer.Handle){break}
   Start-Sleep -Milliseconds 50
  }while($targetReady.ElapsedMilliseconds -lt 5000)
  $targetClass=[IntegratedWindow]::ClassName($field.Handle)
  Write-Host "Paste target readiness: foreground=$([IntegratedWindow]::GetForegroundWindow()) root=$($writer.Handle) focus=$([IntegratedWindow]::GetFocus()) field=$($field.Handle) class=$targetClass"
  if([IntegratedWindow]::GetForegroundWindow() -ne $writer.Handle -or [IntegratedWindow]::GetFocus() -ne $field.Handle -or [IntegratedWindow]::GetAncestor($field.Handle,2) -ne $writer.Handle){throw 'Isolated test field not foreground/focused'}
  Write-Host 'CASE reject non-EDIT target before clipboard modification'
  $rejected=$false
  try{[void](Request 'labPaste' @{fixture='mixed';plain=$false;target=$writer.Handle.ToInt64()})}catch{if($_.Exception.Message -match 'Paste target (not focused|class not allowed)'){$rejected=$true}else{throw}}
  if(-not $rejected){throw 'Non-EDIT paste target accepted'}
  [void](Request 'labVerifyRestore' @{fixture='mixed';plain=$true})
  Write-Host 'CASE focused EDIT plain and rich paste'
  [void](Request 'labPaste' @{fixture='mixed';plain=$true;target=$field.Handle.ToInt64()})
  if($field.Text -ne 'APPSHELF-LAB-MIXED'){throw 'Pasted text mismatch'}
  $field.SelectionStart=$field.TextLength;$field.SelectionLength=0
  [void](Request 'labPaste' @{fixture='mixed';plain=$false;target=$field.Handle.ToInt64()})
  if($field.Text -ne 'APPSHELF-LAB-MIXEDAPPSHELF-LAB-MIXED'){throw 'Rich restoration paste mismatch'}
  [void](Request 'labVerifyRestore' @{fixture='mixed';plain=$false})
  Start-Sleep -Milliseconds 350;WaitCount 1
  Write-Host 'CASE actual hotkey, quick UI Ctrl+Enter and original EDIT'
  $hot=Request 'labHotkey' @{key=0x4A};if(-not $hot.accepted){throw 'Test hotkey unavailable'}
  $field.Clear();[void]$field.Focus();[Windows.Forms.Application]::DoEvents()
  # Restore known writer ownership; same fixture is deduplicated.
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'mixed');Start-Sleep -Milliseconds 350;WaitCount 1
  if([IntegratedWindow]::GetForegroundWindow() -ne $writer.Handle -or [IntegratedWindow]::GetFocus() -ne $field.Handle){throw 'Original test focus unavailable'}
  [IntegratedWindow]::Chord(0x4A,$true)
  $sw=[Diagnostics.Stopwatch]::StartNew();$quickId=0
  do{[Windows.Forms.Application]::DoEvents();$quickId=(Request 'labStatus').quickPid;if($quickId -gt 0){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 8000)
  if($quickId -le 0){throw 'Physical hotkey did not open quick window'}
  $children.Add([int]$quickId);$q=WaitWindow $quickId 'Clipboard — Quick access'
  [void][IntegratedWindow]::SetForegroundWindow($q.MainWindowHandle)
  [Windows.Forms.Application]::DoEvents();Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne $q.MainWindowHandle){throw 'Quick window did not receive focus'}
  [IntegratedWindow]::Chord(0x0D,$false)
  $sw=[Diagnostics.Stopwatch]::StartNew()
  do{[Windows.Forms.Application]::DoEvents();if($q.HasExited -and $field.Text -eq 'APPSHELF-LAB-MIXED'){break};Start-Sleep -Milliseconds 25}while($sw.ElapsedMilliseconds -lt 8000)
  if(-not $q.HasExited -or $field.Text -ne 'APPSHELF-LAB-MIXED'){throw 'Quick UI paste or close failed'}
  $q.Dispose();WaitCount 1
  Record 'physical hotkey and quick UI paste to original EDIT' 1 'pass'
  function OpenQuickFromField{
   [void][IntegratedWindow]::SetForegroundWindow($writer.Handle);$writer.Activate();[void]$field.Focus();[Windows.Forms.Application]::DoEvents()
   if([IntegratedWindow]::GetForegroundWindow() -ne $writer.Handle -or [IntegratedWindow]::GetFocus() -ne $field.Handle){throw 'Original test field not focused for negative case'}
   [IntegratedWindow]::Chord(0x4A,$true)
   $sw=[Diagnostics.Stopwatch]::StartNew();$quickId=0
   do{[Windows.Forms.Application]::DoEvents();$quickId=(Request 'labStatus').quickPid;if($quickId -gt 0){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 8000)
   if($quickId -le 0){throw 'Negative case quick did not open'}
   $children.Add([int]$quickId);$proc=WaitWindow $quickId 'Clipboard — Quick access'
   [void][IntegratedWindow]::SetForegroundWindow($proc.MainWindowHandle);Start-Sleep -Milliseconds 150
   if([IntegratedWindow]::GetForegroundWindow() -ne $proc.MainWindowHandle){throw 'Negative case quick not focused'}
   return $proc
  }
  function RejectQuick($proc){
   [IntegratedWindow]::Chord(0x0D,$false)
   $sw=[Diagnostics.Stopwatch]::StartNew()
   do{[Windows.Forms.Application]::DoEvents();Start-Sleep -Milliseconds 25}while($sw.ElapsedMilliseconds -lt 1200)
   if($proc.HasExited -or $field.Text -ne '' -or $other.Text -ne ''){throw 'Unsafe quick paste accepted'}
   [void][IntegratedWindow]::PostMessage($proc.MainWindowHandle,0x10,[IntPtr]::Zero,[IntPtr]::Zero)
   if([IntegratedWindow]::WaitForSingleObject($proc.Handle,5000) -ne 0){throw 'Rejected quick did not close'};$proc.Dispose()
   if((Request 'labStatus').quickPid -ne 0){throw 'Rejected quick child still active'}
  }
  $field.Clear();$other=[Windows.Forms.TextBox]::new();$other.Dock='Top';$writer.Controls.Add($other);$other.BringToFront()
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'mixed');Start-Sleep -Milliseconds 350;WaitCount 1
  $q=OpenQuickFromField
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'mixed');Start-Sleep -Milliseconds 350;WaitCount 1
  if([IntegratedWindow]::GetForegroundWindow() -ne $q.MainWindowHandle){throw 'Quick lost focus after synthetic clipboard change'}
  RejectQuick $q
  Record 'quick refuses changed clipboard sequence' 1 'pass'
  $q=OpenQuickFromField
  [void][IntegratedWindow]::SetForegroundWindow($writer.Handle);$writer.Activate();[void]$other.Focus();[Windows.Forms.Application]::DoEvents()
  if([IntegratedWindow]::GetFocus() -ne $other.Handle){throw 'Alternate test field not focused'}
  [void][IntegratedWindow]::SetForegroundWindow($q.MainWindowHandle);Start-Sleep -Milliseconds 150
  if([IntegratedWindow]::GetForegroundWindow() -ne $q.MainWindowHandle){throw 'Quick lost foreground in changed focus case'}
  RejectQuick $q
  Record 'quick refuses changed focused EDIT' 1 'pass'
  WaitCount 1;[void](Request 'labHotkey' @{key=0})
  [void](Request 'labStop')
  $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-RESTORE-CLEANUP')
  [void](Request 'shutdown');if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Restore host shutdown failed'}
  Record 'rich/plain restore, actual EDIT paste and no self capture' 1 'pass'
  return
 }
 if($QuickOnly){
  $reservedHotkeyId=0x5511;$reserved=[IntegratedWindow]::RegisterHotKey($hwnd,$reservedHotkeyId,0x4006,0x4A)
  if(-not $reserved){throw "Cannot reserve isolated test hotkey: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"}
  try{
   $conflict=Request 'labHotkey' @{key=0x4A};if($conflict.accepted -or $conflict.key -ne 0){throw 'Hotkey conflict was not rejected'}
  }finally{if(-not [IntegratedWindow]::UnregisterHotKey($hwnd,$reservedHotkeyId)){throw "Cannot release reserved hotkey: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())"}}
  $hot=Request 'labHotkey' @{key=0x4A};if(-not $hot.accepted -or $hot.key -ne 0x4A){throw "Hotkey registration failed: Win32 $($hot.win32Error)"}
  $id2=0x5512;if([IntegratedWindow]::RegisterHotKey($hwnd,$id2,0x4006,0x4A)){[void][IntegratedWindow]::UnregisterHotKey($hwnd,$id2);throw 'Host did not own the hotkey'}
  $pref=Join-Path $root 'hotkey.json';if((Get-Content -Raw $pref|ConvertFrom-Json) -ne 0x4A){throw 'Hotkey persistence failed'}
  $duplicate=Request 'labHotkey' @{key=0x4A;history=$true};if($duplicate.accepted -or $duplicate.key -ne 0){throw 'History accepted quick shortcut'}
  $historyKey=Request 'labHotkey' @{key=0x48;history=$true};if(-not $historyKey.accepted -or $historyKey.key -ne 0x48){throw 'History shortcut registration failed'}
  $duplicate=Request 'labHotkey' @{key=0x48};if($duplicate.accepted -or $duplicate.key -ne 0x4A){throw 'Quick accepted history shortcut'}
  if((Get-Content -Raw (Join-Path $root 'history-hotkey.json')|ConvertFrom-Json) -ne 0x48){throw 'History shortcut persistence failed'}
  $off=Request 'labHotkey' @{key=0};if(-not $off.accepted -or $off.key -ne 0){throw 'Hotkey disable failed'}
  if((Get-Content -Raw $pref|ConvertFrom-Json) -ne 0){throw 'Hotkey off persistence failed'}
  if(-not [IntegratedWindow]::RegisterHotKey($hwnd,$id2,0x4006,0x4A)){throw 'Hotkey was not released'};[void][IntegratedWindow]::UnregisterHotKey($hwnd,$id2)
  [void](Request 'labRecord');Start-Sleep -Milliseconds 350
  for($i=1;$i -le 3;$i++){$last=[SyntheticClipboard]::Write($hwnd,"APPSHELF-LAB-QUICK-$i");WaitCount $i}
  ActivateWriter;[IntegratedWindow]::Chord(0x48,$true)
  $sw=[Diagnostics.Stopwatch]::StartNew();$historyId=0
  do{$historyId=(Request 'labStatus').historyPid;if($historyId -gt 0){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 8000)
  if($historyId -le 0){throw 'Physical history hotkey failed'}
  $children.Add([int]$historyId);$historyUI=WaitWindow $historyId 'AppShelf — Clipboard (3)'
  ActivateWriter;[IntegratedWindow]::Chord(0x48,$true);Start-Sleep -Milliseconds 400
  if((Request 'labStatus').historyPid -ne $historyId){throw 'History shortcut duplicate window'}
  CloseUI $historyUI
  $disabled=Request 'labHotkey' @{key=0;history=$true};if(-not $disabled.accepted -or $disabled.key -ne 0){throw 'History shortcut disable failed'}
  if(-not [IntegratedWindow]::RegisterHotKey($hwnd,$id2,0x4006,0x48)){throw 'History shortcut not released'};[void][IntegratedWindow]::UnregisterHotKey($hwnd,$id2)
  Record 'independent history shortcut, conflicts, physical open, reuse and release' 1 'pass'
  ActivateWriter;$last=[SyntheticClipboard]::WriteFormat($hwnd,'png');WaitCount 4
  $q=Request 'invoke' @{commandId='quick'};$children.Add([int]$q.uiPid);$u=WaitWindow $q.uiPid 'Clipboard — Quick access'
  $again=Request 'invoke' @{commandId='quick'};if($again.uiPid -ne $u.Id){throw 'Quick duplicate'}
  Screenshot $u 'quick-image-preview'
  ActivateWriter;$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-QUICK-4');WaitCount 5
  [void](Request 'shutdown')
  if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Quick host shutdown failed'}
  if([IntegratedWindow]::WaitForSingleObject($u.Handle,5000) -ne 0){throw 'Quick orphan'};$u.Dispose()
  Record 'quick command, hotkey conflict/release, recording and shutdown' 1 'pass'
  return
 }
 if($GeneralOnly){
  [void](Request 'labRecord');Start-Sleep -Milliseconds 350;WaitCount 0
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'general');WaitCount 1;[void](Request 'labVerifyGeneral')
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'general');Start-Sleep -Milliseconds 500;WaitCount 1
  foreach($kind in @('private','deny','malformed')){$last=[SyntheticClipboard]::WriteFormat($hwnd,$kind);Start-Sleep -Milliseconds 350;WaitCount 1}
  [void](Request 'labVerifyGeneral')
  [void](Request 'labStop');[void](Request 'shutdown')
  if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'General host shutdown failed'}
  Record 'general payload, mixed event, dedup, privacy' 1 'pass'
  return
 }
 if($FormatsOnly){
  [void](Request 'labRecord');Start-Sleep -Milliseconds 350;WaitCount 0
  $n=0
  foreach($kind in @('unicode','html','rtf','png','dib','dibv5','files','mixed')){
   Write-Host "CASE format $kind";$n++
   if($kind -eq 'png'){
    ActivateWriter
    try{
     $last=[SyntheticClipboard]::BeginDelayedPng($hwnd)
     WaitCount $n
     if([SyntheticClipboard]::Rendered -lt 1){throw 'Delayed PNG was not rendered'}
     Record 'actual delayed PNG render and capture' 1 'pass'
     $last=[SyntheticClipboard]::WriteFormat($hwnd,'png')
     Start-Sleep -Milliseconds 350;WaitCount $n
    }finally{[SyntheticClipboard]::EndDelayedPng($hwnd)}
   }else{$last=[SyntheticClipboard]::WriteFormat($hwnd,$kind);WaitCount $n}
   Record "capture $kind" $n 'pass'
  }
  [void](Request 'labVerifyFormats')
  $last=[SyntheticClipboard]::WriteFormat($hwnd,'mixed');Start-Sleep -Milliseconds 500;WaitCount 8
  foreach($kind in @('unknown','private','deny','malformed')){
   $last=[SyntheticClipboard]::WriteFormat($hwnd,$kind);Start-Sleep -Milliseconds 500;WaitCount 8
   Record "reject $kind" 1 'pass'
  }
  $status=Request 'labStatus';if(-not $status.recording -or $status.captureError){throw 'Format policy stopped capture'}
  $d=$status.diagnostics
  if($d.counts[0] -ne 8 -or $d.counts[1] -lt 1 -or $d.counts[8] -lt 2 -or $d.counts[9] -lt 1 -or $d.recent.Count -gt 12){throw 'Diagnostic outcome counters mismatch'}
  Record 'diagnostic saved, duplicate, privacy and unsupported counters' 1 'pass'
  [void](Request 'labVerifyFormats')
  [void](Request 'labStop');[void](Request 'shutdown')
  if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Format host shutdown failed'}
  Record 'exact formats, mixed snapshot, dedup and privacy skips' 1 'pass'
  return
 }
 Write-Host 'CASE recording off, initial history open/close'
 $u=OpenHistory 0;CloseUI $u
 if(Test-Path $root){throw 'UI created data before opt-in'}
 Sample 'off closed'
 [void](Request 'labRecord');Start-Sleep -Milliseconds 350;WaitCount 0
 for($i=1;$i -le 12;$i++){$last=[SyntheticClipboard]::Write($hwnd,"APPSHELF-LAB-$i");WaitCount $i}
 foreach($seed in @(1,2)){$last=[SyntheticClipboard]::WriteImage($hwnd,[byte]$seed);WaitCount (12+2*$seed-1);$last=[SyntheticClipboard]::WriteFiles($hwnd,[byte]$seed);WaitCount (12+2*$seed)}
 [void](Request 'labVerify');Record 'real captures and exact media' 16 'pass'
 Sample 'on closed'
 $u=OpenHistory 16
 # Model an explicit reopen request from the foreground synthetic caller.
 ActivateWriter
 if(-not [IntegratedWindow]::AllowSetForegroundWindow([uint32]$p.Id)){throw 'Synthetic caller could not grant host foreground permission'}
 $again=Request 'invoke' @{commandId='open'};if($again.uiPid -ne $u.Id){throw 'Duplicate UI'}
 $u.Refresh();if([IntegratedWindow]::GetForegroundWindow() -ne $u.MainWindowHandle){throw 'Reopened history did not receive foreground'}
 # Minimize only the known test UI before transferring foreground to the writer.
 # A live but minimized manager must still receive the next capture.
 $u.Refresh();$historyWindow=$u.MainWindowHandle
 [void][IntegratedWindow]::ShowWindow($historyWindow,6)
 ActivateWriter
 $last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-WHILE-OPEN');WaitCount 17
 $u.Refresh();if($u.HasExited){throw 'History exited while minimized'}
 if(-not [IntegratedWindow]::AllowSetForegroundWindow([uint32]$p.Id)){throw 'Synthetic caller could not grant host foreground permission after minimize'}
 $again=Request 'invoke' @{commandId='open'};if($again.uiPid -ne $u.Id){throw 'History replaced after minimized capture'}
 $u.Refresh();if([IntegratedWindow]::GetForegroundWindow() -ne $u.MainWindowHandle){throw 'Restored history did not receive foreground'}
 $sw=[Diagnostics.Stopwatch]::StartNew()
 do{$u.Refresh();if($u.MainWindowTitle -eq 'AppShelf — Clipboard (17)'){break};Start-Sleep -Milliseconds 50}while($sw.ElapsedMilliseconds -lt 8000)
 if($u.MainWindowTitle -ne 'AppShelf — Clipboard (17)'){throw 'History did not refresh after minimized capture'}
 Record 'capture while history minimized and live refresh after restore' 1 'pass'
 Screenshot $u 'mixed-history'
 Sample 'on window mixed' $u
 $untouched=Request 'labInspect'
 & (Join-Path $PSScriptRoot 'tests/CompactHistory.ps1') -Child $u -Data $root -OutputFolder $reportPath -Case mixed
 $reviewed=Request 'labInspect'
 if($reviewed.count -ne 17 -or $reviewed.count -ne $untouched.count -or $reviewed.pinned -ne $untouched.pinned -or $reviewed.favorite -ne $untouched.favorite){throw 'History altered by layout or review'}
 [void](Request 'labVerify')
 Record 'compact manager row density, maximize, restore and exact media' 1 'pass'
 CloseUI $u
 $u=OpenHistory 17
 & (Join-Path $PSScriptRoot 'tests/CompactHistory.ps1') -Child $u -Data $root -OutputFolder $reportPath -Case review
 $reviewed=Request 'labInspect'
 if($reviewed.count -ne 17 -or $reviewed.pinned -ne $untouched.pinned -or $reviewed.favorite -ne $untouched.favorite){throw 'History altered by age review'}
 [void](Request 'labVerify')
 Record 'history menu, age review and cancel, exact media' 1 'pass'
 CloseUI $u
 ActivateWriter;$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-AFTER-CLOSE');WaitCount 18
 $u=OpenHistory 18;CloseUI $u
 Record 'capture continues with UI open and after close' 1 'pass'
 [void](Request 'labStop');$last=[SyntheticClipboard]::Write($hwnd,'APPSHELF-LAB-STOPPED');Start-Sleep -Milliseconds 350;WaitCount 18
 Write-Host 'CASE prepare 5000-row disposable resource fixture'
 $seedTime=[Diagnostics.Stopwatch]::StartNew()
 [void](Request 'labSeed' @{} 60000)
 Record 'bulk fixture seed' $seedTime.ElapsedMilliseconds 'ms'
 WaitCount 5000;[void](Request 'labVerify')
 [void](Request 'labRecord')
 $u=OpenHistory 5000;Screenshot $u 'history-5000';Sample 'on window 5000' $u
 & (Join-Path $PSScriptRoot 'tests/CompactHistory.ps1') -Child $u -Data $root -OutputFolder $reportPath -Case long
 WaitCount 5000;CloseUI $u
 for($i=0;$i -lt 10;$i++){$u=OpenHistory 5000;CloseUI $u}
 Record 'UI restart cycles' 10 'pass'
 Sample 'on closed 5000' $null 180
 $u=OpenHistory 5000;$uiId=$u.Id
 [void](Request 'shutdown')
 if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'Host shutdown failed'}
 if([IntegratedWindow]::WaitForSingleObject($u.Handle,5000) -ne 0){throw 'Orphan UI on shutdown'}
 [uint32]$uiCode=0
 if(-not [IntegratedWindow]::GetExitCodeProcess($u.Handle,[ref]$uiCode) -or $uiCode -ne 0){throw "UI shutdown exit code: $uiCode"}
 $u.Dispose();Record 'shutdown with UI open' 1 'pass'
 Record 'acceptance' 1 'pass'
}finally{
 if($p -and -not $p.HasExited){$p.Kill();[void]$p.WaitForExit(5000)}
 foreach($child in $children){$orphan=Get-Process -Id $child -ErrorAction SilentlyContinue;if($orphan -and $orphan.ProcessName -eq 'clipboard_integrated_ui'){Stop-Process -Id $child -Force -ErrorAction SilentlyContinue}}
 if($p){
  if($err -and $err.Wait(5000)){$diagnostics=$err.GetAwaiter().GetResult();$diagnostics|Set-Content -Encoding utf8 (Join-Path $reportPath 'stderr.txt');if($diagnostics){Write-Host "Synthetic lab stderr: $diagnostics"}}
  elseif($err){Write-Warning 'stderr drain timed out during cleanup'}
  $p.Dispose()
 }
 [SyntheticClipboard]::Clean($hwnd,$last);$writer.Dispose()
 Remove-Item Env:APPSHELF_LAB_OWNER -ErrorAction SilentlyContinue
 Remove-Item Env:APPSHELF_LAB_GENERAL -ErrorAction SilentlyContinue
 if(Test-Path $cleanupRoot){Remove-Item -LiteralPath $cleanupRoot -Recurse -Force}
 $results|ConvertTo-Json -Depth 4|Set-Content -Encoding utf8 (Join-Path $reportPath 'results.json')
}
