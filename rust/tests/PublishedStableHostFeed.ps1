param([Parameter(Mandatory=$true)][string]$HostExe,[Parameter(Mandatory=$true)][string]$Package)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted' -or $env:RUNNER_OS -ne 'Windows'){throw 'Hosted Windows only'}
if((Get-FileHash -LiteralPath $HostExe -Algorithm SHA256).Hash.ToLowerInvariant() -ne 'e247fdd1d3d1f2f313c51534c7047caa643df4d3b24cf57e42b069c47df9e3cf'){throw 'Wrong released AppShelf host bytes'}
if((Get-Item -LiteralPath $HostExe).Length -ne 1918464){throw 'Wrong public AppShelf size'}
Write-Host "Official AppShelf 2.35.0 Authenticode: $((Get-AuthenticodeSignature -LiteralPath $HostExe).Status)"
$repo='mishakov1c/app_shelf_clipboard'
$type=[Reflection.Assembly]::LoadFrom((Resolve-Path -LiteralPath $HostExe).Path).GetType('AppShelf.AppUpdate',$true)
$flags=[Reflection.BindingFlags]'NonPublic,Public,Static'
$feedAddress=$type.GetMethod('PublicFeedAddress',$flags).Invoke($null,[string[]]@($repo))
if($feedAddress -cne 'https://raw.githubusercontent.com/mishakov1c/app_shelf_clipboard/update-feed/releases.json'){throw 'Released host update route changed'}
$sha=(Get-FileHash -LiteralPath $Package -Algorithm SHA256).Hash.ToLowerInvariant()
$len=(Get-Item -LiteralPath $Package).Length
$asset=@{name='ClipboardPlugin-1.0.0.asplugin';size=4668500;digest='sha256:ccc60100acde15c001d3b6cae9314689ca21ccb2bf7d76eb3275604533f0fa61';browser_download_url="https://github.com/$repo/releases/download/v1.0.0/ClipboardPlugin-1.0.0.asplugin"}
$top=@{schema=1;repository=$repo;releases=@(@{tag_name='v1.0.0';draft=$false;prerelease=$false;assets=@($asset)})}
$json=$type.GetMethod('ValidatePublicFeedJson',$flags).Invoke($null,[string[]]@(($top|ConvertTo-Json -Depth 10 -Compress),$repo))
$selector=$type.GetMethod('SelectPluginReleasesFromJson',$flags)
foreach($prior in @('0.5.6','0.5.11','1.0.0')){
  $entries=@($selector.Invoke($null,[string[]]@($json,$repo,$prior)))
  if($prior -eq '1.0.0'){if($entries.Count -ne 0){throw 'Current version offered again'}; continue}
  if($entries.Count -ne 1){throw 'Stable target missing'}
  $item=$entries[0].PSObject.BaseObject
  $f=[Reflection.BindingFlags]'NonPublic,Public,Instance'
  $entryType=$item.GetType()
  $version=$entryType.GetField('Version',$f).GetValue($item)
  $preview=$entryType.GetField('Preview',$f).GetValue($item)
  $digest=$entryType.GetField('Sha256',$f).GetValue($item)
  $size=$entryType.GetField('Size',$f).GetValue($item)
  if($version -cne '1.0.0' -or $preview -ne $false -or $digest.ToLowerInvariant() -cne 'ccc60100acde15c001d3b6cae9314689ca21ccb2bf7d76eb3275604533f0fa61' -or $size -ne $asset.size){throw 'Stable offer did not match exact archive'}
}
Write-Host 'PASS exact released AppShelf 2.35.0 selected 1.0.0 Stable from both prior versions at the real static feed route.'
$previewAsset=@{name='ClipboardPlugin-1.0.1.asplugin';size=$len;digest="sha256:$sha";browser_download_url="https://github.com/$repo/releases/download/v1.0.1/ClipboardPlugin-1.0.1.asplugin"}
$top.releases+=@{tag_name='v1.0.1';draft=$false;prerelease=$true;assets=@($previewAsset)}
$json=$type.GetMethod('ValidatePublicFeedJson',$flags).Invoke($null,[string[]]@(($top|ConvertTo-Json -Depth 10 -Compress),$repo))
$entries=@($selector.Invoke($null,[string[]]@($json,$repo,'1.0.0')))
if($entries.Count -ne 1){throw 'Preview target missing'}
$item=$entries[0].PSObject.BaseObject
$entryType=$item.GetType()
$version=$entryType.GetField('Version',$f).GetValue($item)
$preview=$entryType.GetField('Preview',$f).GetValue($item)
$digest=$entryType.GetField('Sha256',$f).GetValue($item)
$size=$entryType.GetField('Size',$f).GetValue($item)
if($version -cne '1.0.1' -or $preview -ne $true -or $digest.ToLowerInvariant() -cne $sha -or $size -ne $len){throw 'Preview offer did not match exact archive'}
if(@($selector.Invoke($null,[string[]]@($json,$repo,'1.0.1'))).Count -ne 0){throw 'Current preview offered again'}
Write-Host 'PASS released AppShelf 2.35.0 selected the exact 1.0.1 preview over 1.0.0.'
