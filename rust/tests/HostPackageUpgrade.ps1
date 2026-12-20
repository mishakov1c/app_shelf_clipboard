# Adapted from AppShelf 2.27.0 tests/ClipboardPackageUpgrade.Tests.ps1; identical installer assertions, updated versions and explicit host source path.
# Actual candidate archive and installer, disposable synthetic data. Never execute a plugin.
param([Parameter(Mandatory=$true)][string]$HostSourceDirectory,[Parameter(Mandatory=$true)][string]$Package,[string]$PreviousPackage,[string]$FixtureDirectory,[ValidateSet('0.5.6','0.5.11','1.0.0')][string]$PreviousVersion='0.5.11')
$ErrorActionPreference='Stop'
if(-not $Package){Write-Output 'SKIP: actual package integration is run by ClipboardPlugin CI with -Package.';return}
$root=$HostSourceDirectory
$packagePath=(Resolve-Path -LiteralPath $Package).Path
if($PreviousPackage){
 if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows'){throw 'Hosted upgrade fixture only'}
 $expected = @{ '0.5.6'='b91da52e75f32293924a5807d7a62b9be5d2d9e37814864a3cf2efe6e8825697'; '0.5.11'='37faf569a898c7de98010ba5b30f74a08eeadd91415ec6b471da4e8c86214334'; '1.0.0'='ccc60100acde15c001d3b6cae9314689ca21ccb2bf7d76eb3275604533f0fa61' }[$PreviousVersion]
 if((Get-FileHash -LiteralPath $PreviousPackage -Algorithm SHA256).Hash.ToLowerInvariant() -cne $expected){throw 'Unexpected previous public archive'}
 if($FixtureDirectory -cne (Join-Path $env:RUNNER_TEMP 'clipboard-upgrade-synthetic')){throw 'Wrong synthetic profile'}
}
$provider=New-Object Microsoft.CSharp.CSharpCodeProvider
try{
 $source=[IO.File]::ReadAllText((Join-Path $root 'PluginPackages.cs'))
 $harness=@'
using System;
using System.IO;
using System.IO.Compression;
using System.Text;
using System.Security.Cryptography;
namespace AppShelf {
public static class ClipboardPackageUpgradeTests {
 static void Assert(bool value,string message){if(!value)throw new Exception(message);}
 static string Hash(string path){using(var sha=SHA256.Create())using(var stream=File.OpenRead(path))return BitConverter.ToString(sha.ComputeHash(stream));}
 public static void Run(string package,string published,string fixture,string priorVersion,bool enabledBefore){
  string root=Path.Combine(Path.GetTempPath(),"opencode","ClipboardPackageUpgrade-"+Guid.NewGuid().ToString("N"));
  Directory.CreateDirectory(root);
  try{
   const string id="mishakov1c.clipboard";
   string old=Path.Combine(root,"synthetic-previous.asplugin");
   using(var input=ZipFile.OpenRead(package))
   using(var output=ZipFile.Open(old,ZipArchiveMode.Create)){
    foreach(var entry in input.Entries){
     using(var src=entry.Open())using(var dest=output.CreateEntry(entry.FullName).Open()){
      if(entry.FullName=="plugin.json"){
       string manifest;using(var reader=new StreamReader(src))manifest=reader.ReadToEnd();
        Assert(manifest.Contains("\"version\": \"1.0.1\""),"candidate version");
        byte[] bytes=Encoding.UTF8.GetBytes(manifest.Replace("\"version\": \"1.0.1\"","\"version\": \"0.5.11\""));
       dest.Write(bytes,0,bytes.Length);
      }else src.CopyTo(dest);
     }
    }
   }
   bool actual=!String.IsNullOrEmpty(published);
   if(actual)old=published; // Only the pinned archive is installed; no downloaded code runs.
   var store=new PluginPackageStore(Path.Combine(root,"profile"));
   Assert(store.Install(old,delegate{return true;}).Version==priorVersion,"old package install");
   string data=store.GetDataDirectory(id),backup=Path.Combine(root,"backup");
   Directory.CreateDirectory(backup);
   string[] names={"history.sqlite","privacy.json","settings.json","manager.json","recording.json","hotkey.json","history-hotkey.json"};
   string[] hashes=new string[names.Length];
   for(int i=0;i<names.Length;i++){
    string path=Path.Combine(data,names[i]);
    if(actual&&(names[i]=="history.sqlite"||names[i]=="privacy.json"||names[i]=="hotkey.json"||names[i]=="history-hotkey.json")){
     File.Copy(Path.Combine(fixture,names[i]),path);
     if(names[i]=="history.sqlite"){
      using(var stream=File.OpenRead(path)){
       byte[] magic=new byte[16];Assert(stream.Read(magic,0,16)==16&&Encoding.ASCII.GetString(magic)=="SQLite format 3\0","synthetic SQLite fixture");
      }
     }
    }else File.WriteAllText(path,"synthetic-sentinel-"+names[i],new UTF8Encoding(false));
    hashes[i]=Hash(path);
   }
   // Sentinels prove installer opacity/byte preservation, not SQLite migration or old executable behavior.
   store.SetEnabled(id,enabledBefore);
   Assert(store.IsEnabled(id)==enabledBefore,"prior enable fixture");
    Assert(store.Install(package,delegate{return true;},id,null,backup,true).Version=="1.0.1","actual candidate upgrade");
   Assert(store.List()[0].Enabled==enabledBefore&&store.IsEnabled(id)==enabledBefore,"stable host must preserve opted-in or opted-out runtime state");
   for(int i=0;i<names.Length;i++)Assert(Hash(Path.Combine(data,names[i]))==hashes[i],"upgrade changed "+names[i]);
   string[] previous=Directory.GetFiles(Path.Combine(backup,"BeforePluginUpdate"),"*.asplugin");
   Assert(previous.Length==1,"previous package backup");
   Assert(PluginPackageStore.ReadArchivedManifest(previous[0],id).Version==priorVersion,"old package backup validated");
   string before=Hash(previous[0]);
   bool equalRejected=false;
   try{store.Install(package,delegate{return true;},id,null,backup,true);}catch(InvalidDataException){equalRejected=true;}
   Assert(equalRejected,"same version requires explicit reinstall permission");
   Assert(store.Install(package,delegate{return false;},id,null,backup,true,null,true)==null,"reinstall cancellation");
   for(int i=0;i<names.Length;i++)Assert(Hash(Path.Combine(data,names[i]))==hashes[i],"cancellation changed "+names[i]);
    Assert(store.Install(package,delegate{return true;},id,null,backup,true,null,true).Version=="1.0.1","explicit repeat install");
   Assert(Hash(previous[0])==before,"repeat install changed existing backup");
   Assert(store.IsEnabled(id)==enabledBefore,"repeat install changed startup consent");
   for(int i=0;i<names.Length;i++)Assert(Hash(Path.Combine(data,names[i]))==hashes[i],"repeat changed "+names[i]);
   bool rejected=false;
   try{store.Install(package,delegate{return true;},id,null,backup,true,new string('0',64));}catch(InvalidDataException){rejected=true;}
    Assert(rejected&&store.ReadInstalled(id).Version=="1.0.1","bad hash did not preserve installed version");
   for(int i=0;i<names.Length;i++)Assert(Hash(Path.Combine(data,names[i]))==hashes[i],"failed install changed "+names[i]);
   string inventory=Encoding.UTF8.GetString(store.CaptureBackup());
   Assert(!inventory.Contains("synthetic-sentinel")&&!inventory.Contains("history.sqlite"),"history leaked into backup");
    if(actual)Console.WriteLine("PASS: published "+priorVersion+" to 1.0.1 with AppShelf installer, enabled-before="+enabledBefore+"; synthetic SQLite, exclusions, both shortcuts, three sentinels and prior archive preserved");
    else Console.WriteLine("PASS: actual Clipboard beta archive, synthetic 0.5.11 manifest upgrade/reinstall/hash refusal; seven data sentinels and prior backup unchanged; no private data in backup");
  }finally{Directory.Delete(root,true);}
 }
}}
'@
 $parameters=New-Object System.CodeDom.Compiler.CompilerParameters
 $parameters.GenerateInMemory=$true
 foreach($ref in @('System.dll','System.Core.dll','System.Runtime.Serialization.dll','System.Xml.dll','System.IO.Compression.dll','System.IO.Compression.FileSystem.dll')){[void]$parameters.ReferencedAssemblies.Add($ref)}
 $result=$provider.CompileAssemblyFromSource($parameters,[string[]]@($source,$harness))
 if($result.Errors.HasErrors){throw ($result.Errors|Out-String)}
 $run=$result.CompiledAssembly.GetType('AppShelf.ClipboardPackageUpgradeTests').GetMethod('Run')
 $run.Invoke($null,[object[]]@($packagePath,'','','0.5.11',$true))
 if($PreviousPackage){
  foreach($enabledBefore in @($true,$false)){
   $run.Invoke($null,[object[]]@($packagePath,$PreviousPackage,$FixtureDirectory,$PreviousVersion,$enabledBefore))
  }
 }
}finally{$provider.Dispose()}
