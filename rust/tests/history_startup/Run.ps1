# Invoked only by the hosted STA manager test, after its normal acceptance.
# Use the same framed IPC and HWND checks as the rest of that stand. Neither
# lab host registers a listener or receives a capture or restore command.
param([Parameter(Mandatory=$true)][string]$LabHost)
$ErrorActionPreference='Stop'
if(-not $ManagerOnly -or $CandidateOnly -or $env:GITHUB_ACTIONS -cne 'true' -or
   $env:RUNNER_ENVIRONMENT -cne 'github-hosted' -or $env:RUNNER_OS -cne 'Windows' -or
   [Threading.Thread]::CurrentThread.ApartmentState -ne 'STA'){
 throw 'CB001 requires the hosted Windows manager stand'
}
$base=Join-Path $env:RUNNER_TEMP ("cb001-{0}-{1}" -f [uint64]$env:GITHUB_RUN_ID,[uint64]$env:GITHUB_RUN_ATTEMPT)
function Micros([long]$ticks){
 # Stopwatch and the Rust marker both use the same machine-wide QPC clock.
 return [long][Math]::Floor(1e6*$ticks/[Diagnostics.Stopwatch]::Frequency)
}
function Open-Host([string]$directory,[string]$mode){
 $psi=[Diagnostics.ProcessStartInfo]::new($LabHost)
 $psi.UseShellExecute=$false
 $psi.CreateNoWindow=$true
 $psi.RedirectStandardInput=$true
 $psi.RedirectStandardOutput=$true
 $psi.RedirectStandardError=$true
 $psi.StandardInputEncoding=[Text.UTF8Encoding]::new($false,$true)
 $psi.Environment['APPSHELF_LAB_TIMING']='CB001'
 $psi.Environment['APPSHELF_LAB_TIMING_EAGER']=[string][int]($mode -eq 'eager')
 $psi.Environment['APPSHELF_LAB_ALL_ROWS']=[string][int]($mode -ne 'startup')
 $p=[Diagnostics.Process]::Start($psi)
 try{
  [void](Request 'hello' @{pluginId='mishakov1c.clipboard.icedlab';pluginVersion='0.0.1';locale='en-US';dataDirectory=$directory})
  [void](Request 'startBackground')
  $command=(Request 'getWidgets').widgets[0].elements[1].commandId
  if($command -cne 'open' -or (Request 'labStatus').recording -ne $false){throw 'CB001 invalid indicator or recording enabled'}
  return $p
 }catch{
  Close-Host $p
  throw
 }
}
function Close-Host($p){
 if(-not $p.HasExited){
  $p.StandardInput.Close()
  if(-not $p.WaitForExit(5000)){$p.Kill($true);[void]$p.WaitForExit(5000)}
 }
 $p.Dispose()
}
function Read-Marks($p,$ui,[bool]$again){
 $remaining=@('dispatch','visible','active')
 if(-not $again){
  $remaining+=@('spawn','spawned','main','iced','init','watch','watched','rows','headers',
               'thumbs','selected','initial_height','page','view','redraw','interactive')
 }
 $t=@{};$n=@{};$watch=[Diagnostics.Stopwatch]::StartNew()
 while($remaining.Count -gt 0){
  $read=$p.StandardError.ReadLineAsync()
  while(-not $read.IsCompleted -and $watch.ElapsedMilliseconds -lt 15000){
   [Windows.Forms.Application]::DoEvents()
   if($read.Wait(5) -or $ui.HasExited){break}
  }
  if(-not $read.IsCompleted -or $null -eq $read.Result){
   throw "CB001 missing markers: $remaining; UI exited=$($ui.HasExited); host exited=$($p.HasExited)"
  }
  if($read.Result -cnotmatch '^CB001 ([a-z_]+) ([0-9]+) ([0-9]+)$'){continue}
  $key=$Matches[1]
  if($t.ContainsKey($key)){throw "CB001 duplicate $key"}
  $t[$key]=[long]$Matches[2];$n[$key]=[long]$Matches[3]
  $remaining=@($remaining | Where-Object {$_ -cne $key})
 }
 if($again -and $t.ContainsKey('spawn')){throw 'CB001 unexpected second spawn'}
 return @{at=$t;n=$n}
}
function Measure-Open($p,[int]$rows,[int]$images,[bool]$eager,[bool]$shortcut=$false){
 $timing=@{}
 if($shortcut){
  if((Request 'labStatus').historyHotkey -ne 0x48){throw 'CB001 history hotkey not registered'}
  ActivateWriter
  $timing.start=[Diagnostics.Stopwatch]::GetTimestamp()
  [IntegratedWindow]::Chord(0x48,$true)
  $wait=[Diagnostics.Stopwatch]::StartNew()
  do{
   [Windows.Forms.Application]::DoEvents()
   $childId=[int](Request 'labStatus').historyPid
   if($childId -gt 0){break}
   Start-Sleep -Milliseconds 10
  }while($wait.ElapsedMilliseconds -lt 10000)
 }else{
  $first=Request 'invoke' @{commandId='open'} -Timings $timing
  $childId=[int]$first.uiPid
 }
 if($childId -le 0){throw 'CB001 missing history process'}
 $ui=[Diagnostics.Process]::GetProcessById($childId)
 [void]$ui.Handle
 try{
  $marks=Read-Marks $p $ui $false
  $t=$marks.at;$n=$marks.n
  $title="AppShelf — Clipboard ($rows)"
  $window=[IntegratedWindow]::FindVisibleWindow($childId,$title)
  if(-not [IntegratedWindow]::Responds($window,$childId)){throw 'CB001 visible window failed WM_NULL'}
  $ack=[Diagnostics.Stopwatch]::GetTimestamp()
  $page=[Math]::Min($rows,100)
  $expected=$images
  # 44 px per manager row + 2 px gap; one overscan row, image every fifth row.
  if($images -and -not $eager){$expected=[Math]::Ceiling(([Math]::Ceiling($n.initial_height/46.0)+1)/5.0)}
  $selected=if($images){1280*720}else{[int]($rows -gt 0)}
  if($n.rows -ne $rows -or $n.headers -ne $page -or $n.page -ne $page -or $n.view -ne $page -or
      $n.thumbs -ne $expected -or $n.selected -ne $selected -or $n.interactive -ne 1){
   throw "CB001 incomplete page: rows=$($n.rows) headers=$($n.headers) page=$($n.page) view=$($n.view) thumbs=$($n.thumbs) selected=$($n.selected) ok=$($n.interactive)"
  }

  $repeat=@{}
  if($shortcut){
   ActivateWriter
   $repeat.start=[Diagnostics.Stopwatch]::GetTimestamp()
   [IntegratedWindow]::Chord(0x48,$true)
   $reused=Read-Marks $p $ui $true
   $reactivation=$reused.at.active-(Micros $repeat.start)
   if((Request 'labStatus').historyPid -ne $childId){throw 'CB001 shortcut changed history PID'}
  }else{
   $again=Request 'invoke' @{commandId='open'} -Timings $repeat
   if($again.uiPid -ne $childId){throw 'CB001 history PID changed on repeated open'}
   [void](Read-Marks $p $ui $true)
   $reactivation=(Micros $repeat.reply)-(Micros $repeat.start)
  }
  if([IntegratedWindow]::FindVisibleWindow($childId,$title) -ne $window -or
     -not [IntegratedWindow]::Responds($window,$childId)){throw 'CB001 reactivation failed'}
  CloseUI $ui
 }finally{$ui.Dispose()}

 $start=Micros $timing.start

 $returnEvent=if($t.ContainsKey('deferred')){$t.deferred}else{$t.active}
 $sample=[ordered]@{
  decoded_count=$n.thumbs
  spawn_call=$t.spawned-$t.spawn;spawn_to_main=$t.main-$t.spawn
  before_iced=$t.iced-$t.main;iced_to_init=$t.init-$t.iced
  sqlite_watch=$t.watched-$t.watch;list=$t.rows-$t.watched
  headers=$t.headers-$t.rows;thumbs=$t.thumbs-$t.headers;selected=$t.selected-$t.thumbs
  page_at=$t.page-$start;view_at=$t.view-$start;page_to_redraw=$t.redraw-$t.page
  redraw_at=$t.redraw-$start;iced_ack_at=$t.interactive-$start
  visible_at=$t.visible-$start;activation_at=$t.active-$start
  deferred=[int]$t.ContainsKey('deferred')
  window_ack_at=(Micros $ack)-$start;reactivate=$reactivation
 }
 if($shortcut){
  $sample.shortcut_in=$t.dispatch-$start
 }else{
  $reply=Micros $timing.reply
  $sample.ipc_in=$t.dispatch-$start
  $sample.ipc_out=$reply-$returnEvent
  $sample.reply_at=$reply-$start
 }
 foreach($value in $sample.Values){if($value -lt 0){throw 'CB001 inconsistent timestamp order'}}
 return $sample
}

function Write-Samples($runs,$label){
  $median=[ordered]@{}
  foreach($key in $runs[0].Keys){
   $median[$key]=@($runs[1..5] | ForEach-Object {$_[$key]} | Sort-Object)[2]
  }
  Write-Host "$label first_us $($runs[0] | ConvertTo-Json -Compress)"
  Write-Host "$label reopen_median5_us $($median | ConvertTo-Json -Compress)"
}

foreach($case in @('0-0','500-0','500-20','5000-0','5000-20')){
 $rows,$images=$case.Split('-')
 $sessions=@{}
 $samples=@{eager=@();viewport=@();startup=@()}
 try{
  $folder=Join-Path $base $case
  $older=Get-FileHash -LiteralPath (Join-Path $folder 'eager/lab-history.sqlite')
  $newer=Get-FileHash -LiteralPath (Join-Path $folder 'viewport/lab-history.sqlite')
  if($older.Hash -cne $newer.Hash -or $older.Hash -cne (Get-FileHash -LiteralPath (Join-Path $folder 'startup/lab-history.sqlite')).Hash){throw 'CB001 profiles differ'}
  foreach($mode in @('eager','viewport','startup')){
   $sessions[$mode]=Open-Host (Join-Path $folder $mode) $mode
  }
  # The first launch for each profile is shown separately. Alternate order
  # for the next five samples. Every launch starts a new UI on the same host.
  for($i=0;$i -lt 6;$i++){
   $order=if($i%2){'startup','viewport','eager'}else{'eager','viewport','startup'}
   foreach($mode in $order){
    $samples[$mode]+=Measure-Open $sessions[$mode] $rows $images ($mode -eq 'eager')
   }
  }
  foreach($mode in @('eager','viewport','startup')){
   $p=$sessions[$mode]
   if((Request 'labStatus').recording -ne $false){throw 'CB001 unintended recording'}
   Write-Samples $samples[$mode] "CB001 $mode rows=$rows images=$images"
   if($mode -ne 'eager'){
    if(-not (Request 'labHotkey' @{key=0x48;history=$true}).accepted){throw 'CB001 Ctrl+Shift+H unavailable'}
    $keys=@()
    for($i=0;$i -lt 6;$i++){ $keys+=Measure-Open $p $rows $images $false $true }
    Write-Samples $keys "CB001 key-$mode rows=$rows images=$images"
    if((Request 'labStatus').recording -ne $false){throw 'CB001 recording changed'}
    if(-not (Request 'labHotkey' @{key=0;history=$true}).accepted){throw 'CB001 unregister failed'}
   }
   [void](Request 'shutdown')
   if(-not $p.WaitForExit(5000) -or $p.ExitCode -ne 0){throw 'CB001 lab host shutdown failed'}

  }
 }finally{
  foreach($process in $sessions.Values){Close-Host $process}
 }
}
