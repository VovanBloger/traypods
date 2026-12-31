# Offline Windows x64 bench. No hardware discovery, installer, real menu or driver.
[CmdletBinding()]
param(
    [switch]$WithDesktopTests,
    [switch]$Paced,
    [switch]$Day
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Invoke-TrayPodsLabCargo {
    param([string[]]$Arguments)
    & cargo @Arguments
    if ($LASTEXITCODE -ne 0) { throw ('cargo failed: ' + ($Arguments -join ' ')) }
}

function Get-TrayPodsLabArtifact {
    param([string[]]$Arguments, [string]$Name)
    $entries = Invoke-TrayPodsLabCargo -Arguments ($Arguments + @('--offline','--locked','--message-format=json'))
    $found = @($entries | ForEach-Object { ConvertFrom-Json -InputObject $_ } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq $Name -and $_.executable } |
        ForEach-Object { $_.executable })
    if ($found.Count -ne 1) { throw 'Expected exactly one lab executable.' }
    return $found[0]
}

Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    Invoke-TrayPodsLabCargo -Arguments @('fmt','--all','--','--check')
    Invoke-TrayPodsLabCargo -Arguments @('check','--offline','--locked','--lib','--no-default-features')
    Invoke-TrayPodsLabCargo -Arguments @('check','--offline','--locked','--lib','--no-default-features','--features','engine')
    # Compile only. Never construct the native transport.
    Invoke-TrayPodsLabCargo -Arguments @('check','--offline','--locked','--lib','--no-default-features','--features','native-transport')
    Invoke-TrayPodsLabCargo -Arguments @('clippy','--offline','--locked','--all-targets','--all-features','--','-D','warnings')
    Invoke-TrayPodsLabCargo -Arguments @('test','--offline','--locked','--lib','--no-default-features','--','--test-threads=1')
    Invoke-TrayPodsLabCargo -Arguments @('test','--offline','--locked','--','--test-threads=1')
    Invoke-TrayPodsLabCargo -Arguments @('test','--release','--offline','--locked','--','--test-threads=1')
    $mock = Get-TrayPodsLabArtifact -Arguments @('test','--lib','--no-default-features','--features','transport-mock','--no-run') -Name 'traypods_aap'
    & python -B .\tools\verify_lab.py $mock --test-harness
    if ($LASTEXITCODE -ne 0) { throw 'Mock must not link to USB or Bluetooth.' }
    & $mock --test-threads=1
    if ($LASTEXITCODE -ne 0) { throw 'Transport test failed.' }

    $binary = Get-TrayPodsLabArtifact -Arguments @('build','--release','--bin','TrayPods-Aap-Lab') -Name 'TrayPods-Aap-Lab'
    & python -B .\tools\verify_lab.py $binary
    if ($LASTEXITCODE -ne 0) { throw 'Unexpected lab imports.' }
    $modes = @('--self-test','--soak')
    if ($Day) { $modes += '--day' }
    if ($Paced) { $modes += @('--idle','--paced') }
    foreach ($mode in $modes) {
        & $binary $mode
        if ($LASTEXITCODE -ne 0) { throw "Lab failed $mode" }
    }
    if ($WithDesktopTests) {
        # Limited to an isolated set of test jobs and private test pipes.
        # The desktop app itself is never started.
        Push-Location -LiteralPath '..\desktop'
        try {
            Invoke-TrayPodsLabCargo -Arguments @('test','--offline','--locked','--features','airpods-bridge-lab',
                'noise::control::','--','--test-threads=1')
        } finally { Pop-Location }
    }
} finally { Pop-Location }
