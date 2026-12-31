# Makes the key that signs the Android app (docs/signing.md), once, on the owner's PC.
# Android only updates an app signed with the same key: whoever loses it cannot update the app
# on any phone, and whoever steals it can. The key is therefore never written in the repository,
# never shown, and never overwritten.
#
#   powershell -ExecutionPolicy Bypass -File scripts\android-signing-key.ps1 [-Folder <folder>]
param([string]$Folder = (Join-Path ([Environment]::GetFolderPath('MyDocuments')) 'IE Recomp - Android key'))
$ErrorActionPreference = 'Stop'

$openssl = (Get-Command openssl -ErrorAction SilentlyContinue).Source
if (-not $openssl) { $openssl = Join-Path $env:ProgramFiles 'Git\usr\bin\openssl.exe' }  # Git for Windows has it
if (-not (Test-Path $openssl)) { throw 'openssl was not found: install Git for Windows, then run this again.' }
function Invoke-OpenSsl {
    & $openssl @args
    if ($LASTEXITCODE) { throw "openssl failed ($LASTEXITCODE)" }
}

$key = Join-Path $Folder 'ie-recomp-android.p12'
if (Test-Path $key) { throw "There is already a key in $Folder. It is the only one that can update the app: keep it." }
$root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$full = [IO.Path]::GetFullPath($Folder)
if (($full + [IO.Path]::DirectorySeparatorChar).StartsWith($root + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase)) { throw 'Choose a folder outside the repository.' }
New-Item -ItemType Directory -Force $full | Out-Null

$private = Join-Path $full 'private.tmp'
$certificate = Join-Path $full 'certificate.pem'
$config = Join-Path $full 'config.tmp'
try {
    [IO.File]::WriteAllText($config, "[req]`ndistinguished_name=dn`nprompt=no`n[dn]`nCN=IE Recomp`n")
    $env:IE_KEY_PASSWORD = (Invoke-OpenSsl rand -hex 24)
    Invoke-OpenSsl req -x509 -newkey rsa:4096 -sha256 -days 10950 -nodes -config $config -keyout $private -out $certificate
    Invoke-OpenSsl pkcs12 -export -name ie-recomp -inkey $private -in $certificate -passout env:IE_KEY_PASSWORD -out $key
    $print = ((Invoke-OpenSsl x509 -in $certificate -noout -fingerprint -sha256) -replace '.*=' -replace ':').Trim().ToLower()
    [IO.File]::WriteAllText((Join-Path $full 'ANDROID_SIGNING_KEY.txt'), [Convert]::ToBase64String([IO.File]::ReadAllBytes($key)))
    [IO.File]::WriteAllText((Join-Path $full 'ANDROID_SIGNING_PASSWORD.txt'), $env:IE_KEY_PASSWORD)
    [IO.File]::WriteAllText((Join-Path $full 'ANDROID_CERTIFICATE_SHA256.txt'), $print)
} finally {
    Remove-Item $private, $config -Force -ErrorAction SilentlyContinue
    Remove-Item Env:IE_KEY_PASSWORD -ErrorAction SilentlyContinue
}
Write-Host "The key is in $full"
Write-Host 'Copy this folder to a USB stick or another safe place now, and give it to nobody.'
Write-Host 'Then, on GitHub (Settings > Secrets and variables > Actions), paste each file''s content:'
Write-Host '  secret   ANDROID_SIGNING_KEY'
Write-Host '  secret   ANDROID_SIGNING_PASSWORD'
Write-Host '  variable ANDROID_CERTIFICATE_SHA256'
