# Test actual pinned AppShelf selection, offline and with synthetic release metadata only.
param([Parameter(Mandatory=$true)][string]$HostSourceDirectory,[Parameter(Mandatory=$true)][string]$Package)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows'){throw 'Hosted Windows only'}
Add-Type -AssemblyName System.IO.Compression.FileSystem
$hash=(Get-FileHash -Algorithm SHA256 $Package).Hash.ToLowerInvariant()
$size=(Get-Item $Package).Length
$archive=[IO.Compression.ZipFile]::OpenRead((Resolve-Path $Package).Path)
try{$reader=[IO.StreamReader]::new($archive.GetEntry('plugin.json').Open());try{$m=$reader.ReadToEnd()|ConvertFrom-Json}finally{$reader.Dispose()}}finally{$archive.Dispose()}
if($m.id -cne 'mishakov1c.clipboard' -or $m.version -cne '0.5.7' -or $m.update.provider -cne 'github' -or $m.update.repository -cne 'mishakov1c/app_shelf_clipboard'){throw 'Update manifest mismatch'}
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
  string next=Release(repo,"v0.5.7","ClipboardPlugin-0.5.7.asplugin",digest,size,true);
  string previous=Release(repo,"v0.5.6","ClipboardPlugin-0.5.6.asplugin",digest,size,false);
  string stable=Release(repo,"v0.5.7","ClipboardPlugin-0.5.7.asplugin",digest,size,false);
  var stableChoices=AppUpdate.SelectPluginReleasesFromJson("["+previous+","+stable+"]",repo,"0.5.6");
  if(stableChoices.Length!=1||stableChoices[0].Version!="0.5.7"||stableChoices[0].Preview)throw new Exception("Stable candidate selection failed");
  var update=AppUpdate.SelectPluginReleasesFromJson("["+old+","+experimental+","+current+","+next+"]",repo,"0.5.2");
   if(update.Length!=1||update[0].Version!="0.5.7")throw new Exception("Future canonical update selection failed");
  string fromStable="["+previous+","+next+"]";
  var preview=AppUpdate.SelectPluginReleasesFromJson(fromStable,repo,"0.5.6");
  if(preview.Length!=1||preview[0].Version!="0.5.7"||!preview[0].Preview||preview[0].Asset!="ClipboardPlugin-0.5.7.asplugin"||preview[0].Sha256.ToLowerInvariant()!=digest||preview[0].Size!=size)throw new Exception("Preview from stable 0.5.6 missing or mismatched");
  if(AppUpdate.SelectPluginReleasesFromJson(fromStable,repo,"0.5.7").Length!=0)throw new Exception("Installed preview offered again");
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
