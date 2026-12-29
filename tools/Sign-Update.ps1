# Sign the update manifest locally. This is separate from Windows Authenticode.
# The key must already exist in the current user's Windows key store.
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$KeyName,
    [Parameter(Mandatory)][string]$Exe,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-fA-F]{64}$')][string]$Sha256
)
$ErrorActionPreference = 'Stop'
function ConvertTo-TrayPodsHex([byte[]]$Bytes) {
    [BitConverter]::ToString($Bytes).Replace('-', '').ToLowerInvariant()
}
$file = Get-Item -LiteralPath $Exe -ErrorAction Stop
if ($file.Name -cne 'TrayPods.exe' -or $file.Length -lt 16384 -or $file.Length -gt 8388608) {
    throw 'Expected a release TrayPods.exe between 16 KiB and 8 MiB'
}
$dest = Join-Path $file.DirectoryName 'TrayPods.update'
$src = Join-Path $PSScriptRoot '..\app\desktop'
$expected = [IO.File]::ReadAllText((Join-Path $src 'src\update\public-key.txt')).Trim()
if ($expected -cnotmatch '^4543533120000000[a-f0-9]{128}$') { throw 'Invalid publisher public key' }
$sourceVersion = [regex]::Match([IO.File]::ReadAllText((Join-Path $src 'Cargo.toml')), '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+)"').Groups[1].Value
$inputFile = [IO.File]::Open($file.FullName, 'Open', 'Read', 'Read')
$hasher = [Security.Cryptography.SHA256]::Create()
try {
    $info = [Diagnostics.FileVersionInfo]::GetVersionInfo($file.FullName)
    $version = '{0}.{1}.{2}' -f $info.FileMajorPart,$info.FileMinorPart,$info.FileBuildPart
    if ($info.ProductName -cne 'TrayPods' -or $info.FilePrivatePart -ne 0 -or
        $info.ProductVersion -cne $version -or $sourceVersion -cne $version) {
        throw 'Mismatched TrayPods release version'
    }
    $digest = ConvertTo-TrayPodsHex $hasher.ComputeHash($inputFile)
    if ($digest -ine $Sha256 -or $inputFile.Length -ne $file.Length) { throw 'Unexpected build hash or size' }
    $lf = [char]10
    $body = 'TrayPods/1 Windows-x64' + $lf + $version + $lf + $file.Length + $lf + $digest + $lf
    $hash = $hasher.ComputeHash([Text.Encoding]::ASCII.GetBytes($body))
    $provider = [Security.Cryptography.CngProvider]::MicrosoftSoftwareKeyStorageProvider
    $key = [Security.Cryptography.CngKey]::Open($KeyName, $provider)
    try {
        $public = ConvertTo-TrayPodsHex $key.Export([Security.Cryptography.CngKeyBlobFormat]::EccPublicBlob)
        if ($public -cne $expected) { throw 'The selected key does not match this release channel' }
        $signer = [Security.Cryptography.ECDsaCng]::new($key)
        try {
            $signature = $signer.SignHash($hash)
            if ($signature.Length -ne 64 -or !$signer.VerifyHash($hash,$signature)) {
                throw 'Signature verification failed'
            }
        } finally { $signer.Dispose() }
    } finally { $key.Dispose() }
    $bytes = [Text.Encoding]::ASCII.GetBytes($body + (ConvertTo-TrayPodsHex $signature) + $lf)
    $stream = [IO.File]::Open($dest, 'CreateNew', 'Write', 'None')
    try { $stream.Write($bytes, 0, $bytes.Length) } finally { $stream.Dispose() }
    [pscustomobject]@{ Version=$version; SHA256=$digest; ManifestBytes=$bytes.Length }
} finally {
    $hasher.Dispose()
    $inputFile.Dispose()
}
