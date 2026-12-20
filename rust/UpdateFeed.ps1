# Test actual pinned AppShelf selection, offline and with synthetic release metadata only.
param([Parameter(Mandatory=$true)][string]$HostSourceDirectory,[Parameter(Mandatory=$true)][string]$Package)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows'){throw 'Hosted Windows only'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$hash=(Get-FileHash -Algorithm SHA256 $Package).Hash.ToLowerInvariant()
$size=(Get-Item $Package).Length
$archive=[IO.Compression.ZipFile]::OpenRead((Resolve-Path $Package).Path)
try{$reader=[IO.StreamReader]::new($archive.GetEntry('plugin.json').Open());try{$m=$reader.ReadToEnd()|ConvertFrom-Json}finally{$reader.Dispose()}}finally{$archive.Dispose()}
if($m.id -cne 'mishakov1c.clipboard' -or $m.version -cne '1.0.1' -or $m.update.provider -cne 'github' -or $m.update.repository -cne 'mishakov1c/app_shelf_clipboard'){throw 'Update manifest mismatch'}
$provider=New-Object Microsoft.CSharp.CSharpCodeProvider
try{
 $harness=@'
using System;
using AppShelf;
namespace AppShelf { internal static class ConfigStore { internal static void Log(Exception e) {} } }
public static class FeedTest {
 static string Release(string repo,string tag,string name,string digest,long size,bool preview) {
  return "{\"tag_name\":\""+tag+"\",\"draft\":false,\"prerelease\":"+(preview?"true":"false")+",\"assets\":[{\"name\":\""+name+"\",\"size\":"+size+",\"digest\":\"sha256:"+digest+"\",\"browser_download_url\":\"https://github.com/"+repo+"/releases/download/"+tag+"/"+name+"\"}]}";
 }
 public static void Run(string repo,string digest,long size) {
  string legacy=Release(repo,"v0.3.0","ClipboardPlugin-0.3.0.asplugin",digest,size,true);
  string old=Release(repo,"v0.5.1","ClipboardPlugin-0.5.1.asplugin",digest,size,true);
  string experimental=Release(repo,"rust-preview-v0.9.0","ClipboardRustPreview-0.9.0.asplugin",digest,size,true);
  string current=Release(repo,"v0.5.2","ClipboardPlugin-0.5.2.asplugin",digest,size,true);
  string feed="["+legacy+","+old+","+experimental+","+current+"]";
  var choices=AppUpdate.SelectPluginReleasesFromJson(feed,repo,"0.5.1");
  if(choices.Length!=1||choices[0].Version!="0.5.2"||choices[0].Asset!="ClipboardPlugin-0.5.2.asplugin"||choices[0].Sha256.ToLowerInvariant()!=digest||!choices[0].Preview)throw new Exception("Canonical release selection failed");
  if(AppUpdate.SelectPluginReleasesFromJson(feed,repo,"0.5.2").Length!=0)throw new Exception("Same/old/experimental release offered");
  string next=Release(repo,"v1.0.0","ClipboardPlugin-1.0.0.asplugin",digest,size,true);
  string previous=Release(repo,"v0.5.6","ClipboardPlugin-0.5.6.asplugin",digest,size,false);
  string stable=Release(repo,"v1.0.0","ClipboardPlugin-1.0.0.asplugin",digest,size,false);
  var stableChoices=AppUpdate.SelectPluginReleasesFromJson("["+previous+","+stable+"]",repo,"0.5.6");
  if(stableChoices.Length!=1||stableChoices[0].Version!="1.0.0"||stableChoices[0].Preview)throw new Exception("Stable candidate selection failed");
  var update=AppUpdate.SelectPluginReleasesFromJson("["+old+","+experimental+","+current+","+next+"]",repo,"0.5.2");
   if(update.Length!=1||update[0].Version!="1.0.0")throw new Exception("Future canonical update selection failed");
  string priorPreview=Release(repo,"v0.5.11","ClipboardPlugin-0.5.11.asplugin","37faf569a898c7de98010ba5b30f74a08eeadd91415ec6b471da4e8c86214334",4668387,true);
  string fromStable="["+previous+","+priorPreview+","+next+"]";
  var preview=AppUpdate.SelectPluginReleasesFromJson(fromStable,repo,"0.5.6");
  if(preview.Length!=1||preview[0].Version!="1.0.0"||!preview[0].Preview||preview[0].Asset!="ClipboardPlugin-1.0.0.asplugin"||preview[0].Sha256.ToLowerInvariant()!=digest||preview[0].Size!=size)throw new Exception("Preview from stable 0.5.6 missing or mismatched");
  if(AppUpdate.SelectPluginReleasesFromJson(fromStable,repo,"1.0.0").Length!=0)throw new Exception("Installed preview offered again");
  var target=new AppUpdate.AutoTarget { Id="mishakov1c.clipboard", Name="ClipboardPlugin", Repository=repo, Installed="0.5.11" };
  foreach(bool enabled in new[]{false,true}){
   var batch=AppUpdate.CollectAutomatic("0.0.0",false,false,enabled,new[]{target},null,
    delegate(string repository,string installed){return AppUpdate.SelectPluginReleasesFromJson(fromStable,repository,installed);},System.Threading.CancellationToken.None);
   if(batch.Checked!=1||batch.Failed!=0||batch.Available.Count!=(enabled?1:0))throw new Exception("Preview setting mismatch for installed 0.5.11");
   if(enabled&&(!batch.Available[0].Preview||batch.Available[0].Version!="1.0.0"||batch.Available[0].Installed!="0.5.11"))throw new Exception("Expected preview update 0.5.11 to 1.0.0");
  }
  string released=Release(repo,"v1.0.0","ClipboardPlugin-1.0.0.asplugin","ccc60100acde15c001d3b6cae9314689ca21ccb2bf7d76eb3275604533f0fa61",4668500,false);
  string candidate=Release(repo,"v1.0.1","ClipboardPlugin-1.0.1.asplugin",digest,size,true);
  string catalog="["+candidate+","+released+","+priorPreview+","+previous+"]";
  var offered=AppUpdate.SelectPluginReleasesFromJson(catalog,repo,"1.0.0");
  if(offered.Length!=1||!offered[0].Preview||offered[0].Version!="1.0.1"||offered[0].Asset!="ClipboardPlugin-1.0.1.asplugin"||offered[0].Sha256.ToLowerInvariant()!=digest||offered[0].Size!=size)throw new Exception("1.0.1 preview mismatch");
  if(AppUpdate.SelectPluginReleasesFromJson(catalog,repo,"1.0.1").Length!=0)throw new Exception("1.0.1 offered again");
  var installedStable=new AppUpdate.AutoTarget { Id="mishakov1c.clipboard", Name="ClipboardPlugin", Repository=repo, Installed="1.0.0" };
  foreach(bool enabled in new[]{false,true}){
   var batch=AppUpdate.CollectAutomatic("0.0.0",false,false,enabled,new[]{installedStable},null,
    delegate(string repository,string installed){return AppUpdate.SelectPluginReleasesFromJson(catalog,repository,installed);},System.Threading.CancellationToken.None);
   if(batch.Checked!=1||batch.Failed!=0||batch.Available.Count!=(enabled?1:0))throw new Exception("Preview setting mismatch for installed 1.0.0");
   if(enabled&&(!batch.Available[0].Preview||batch.Available[0].Version!="1.0.1"||batch.Available[0].Installed!="1.0.0"))throw new Exception("Expected preview update 1.0.0 to 1.0.1");
  }
  Console.WriteLine("PASS actual AppShelf automatic selection: 1.0.0 to 1.0.1 only with plugin previews enabled");
  Console.WriteLine("PASS actual AppShelf automatic selection: 0.5.11 to 1.0.0 only with plugin previews enabled; stable remains 0.5.6");
  Console.WriteLine("PASS actual AppShelf release selection: canonical ID feed, historic preview ignored, future version selected");
 }
}
'@
 $parameters=New-Object CodeDom.Compiler.CompilerParameters
 $parameters.GenerateInMemory=$true
 foreach($ref in @('System.dll','System.Core.dll','System.Runtime.Serialization.dll','System.Xml.dll','System.Net.Http.dll',"$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\WindowsBase.dll","$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\PresentationFramework.dll","$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\WPF\PresentationCore.dll")){[void]$parameters.ReferencedAssemblies.Add($ref)}
 $result=$provider.CompileAssemblyFromSource($parameters,[string[]]@([IO.File]::ReadAllText((Join-Path $HostSourceDirectory 'AppUpdate.cs')),$harness))
 if($result.Errors.HasErrors){throw ($result.Errors|Out-String)}
 $result.CompiledAssembly.GetType('FeedTest').GetMethod('Run').Invoke($null,[object[]]@([string]$m.update.repository,[string]$hash,[long]$size))
}finally{$provider.Dispose()}
