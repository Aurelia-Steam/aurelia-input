# Downloads SDL3's prebuilt Windows libraries into vendor/SDL3.
# build.rs links SDL3.lib from there and copies SDL3.dll next to the exes.

param([string]$Version = "3.4.22")

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root "vendor\SDL3"
$zip = Join-Path ([IO.Path]::GetTempPath()) "SDL3-devel-$Version-VC.zip"
$url = "https://github.com/libsdl-org/SDL/releases/download/release-$Version/SDL3-devel-$Version-VC.zip"

Write-Host "Downloading $url"
Invoke-WebRequest -Uri $url -OutFile $zip
$unpack = Join-Path ([IO.Path]::GetTempPath()) "SDL3-$Version-unpack"
if (Test-Path $unpack) { Remove-Item -Recurse -Force $unpack }
Expand-Archive -Path $zip -DestinationPath $unpack
$src = Join-Path $unpack "SDL3-$Version"
if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item -Recurse (Join-Path $src "lib") $dest
Copy-Item (Join-Path $src "LICENSE.txt") $dest
Remove-Item -Recurse -Force $unpack, $zip
Write-Host "SDL3 $Version in $dest"
