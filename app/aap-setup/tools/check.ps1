# Run only audited synthetic binaries. The native PE is never invoked,
# registered or passed to SetupAPI. No installer download or elevation.
[CmdletBinding()]
param(
    [string]$Archive,
    [switch]$SkipHardLink
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Invoke-TrayPodsSetupBuild {
    param([string[]]$Arguments)
    & cargo @Arguments
    if ($LASTEXITCODE) { throw ('cargo failed ' + ($Arguments -join ' ')) }
}
function Get-TrayPodsSetupImage {
    param([string[]]$Arguments)
    $lines = @(& cargo @Arguments --locked --offline --message-format=json)
    if ($LASTEXITCODE) {
        $lines | ConvertFrom-Json | Where-Object { $_.reason -eq 'compiler-message' } |
            ForEach-Object { Write-Warning $_.message.rendered }
        throw 'Compilation failed'
    }
    $out = @($lines | ConvertFrom-Json |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.target.name -eq 'TrayPods-AirPods' -and $_.executable } |
        ForEach-Object { $_.executable })
    if ($out.Count -ne 1) { throw 'Missing or ambiguous image' }
    return $out[0]
}
function Test-TrayPodsSetupPE {
    param([string]$Image,[string]$Mode)
    $pin = (Get-FileHash -LiteralPath $Image -Algorithm SHA256).Hash
    if ($Mode -eq '--test-harness') {
        & python -B ..\aap\tools\verify_lab.py $Image --test-harness | Out-Host
    } else {
        & python -B .\tools\check_image.py $Image $Mode | Out-Host
    }
    if ($LASTEXITCODE -or $pin -ne (Get-FileHash -LiteralPath $Image -Algorithm SHA256).Hash) {
        throw 'PE check failed or image changed'
    }
}
if ($Archive) { $Archive = (Resolve-Path -LiteralPath $Archive).Path }
$original = $env:CARGO_TARGET_DIR
$payload = $env:TRAYPODS_AAP_PAYLOAD
$epoch = $env:SOURCE_DATE_EPOCH
if ($original) { $target = [IO.Path]::GetFullPath($original) }
else { $target = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..\target')) }
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    $env:CARGO_TARGET_DIR = $target
    $env:SOURCE_DATE_EPOCH = '1798646400'
    # Keep the application's original Cargo roots unchanged. Local crates
    # must share one relative root to avoid path-dependent code generation.
    $staged = @(& python -B .\tools\workspace.py $target)
    if ($LASTEXITCODE -or $staged.Count -ne 1 -or $staged[0] -cnotmatch '^sources-[0-9a-f]{16}$') {
        throw 'Cannot prepare a verified source workspace'
    }
    Set-Location -LiteralPath (Join-Path (Join-Path $target $staged[0]) 'aap-setup')
    # Different staged trees can have identical Cargo package IDs and older
    # source timestamps. Never authorize a binary from another source digest.
    $target = Join-Path $target ('artifacts-' + $staged[0].Substring(8))
    $features = @()
    $bundle = 'false'
    Invoke-TrayPodsSetupBuild @('fmt','--all','--','--check')
    if ($Archive) {
        $bundle = 'true'
        $features = @('--features','bundle')
        $env:CARGO_TARGET_DIR = Join-Path $target 'host'
        & ..\aap-service\tools\check.ps1 -NoIpc -CompileService
        $svc = Join-Path $env:CARGO_TARGET_DIR 'service-build-only\release\TrayPods-Aap-Host.exe'
        $hash = (Get-FileHash -LiteralPath $svc -Algorithm SHA256).Hash
        $env:TRAYPODS_AAP_PAYLOAD = Join-Path $target ('payload-' + $hash.Substring(0,16))
        & python -B .\tools\prepare.py --archive $Archive --service $svc --dest $env:TRAYPODS_AAP_PAYLOAD
        if ($LASTEXITCODE) { throw 'Original package or host validation failed' }
    }
    $lab = if ($Archive) { 'synthetic' } else { 'synthetic-fixtures' }
    $env:CARGO_TARGET_DIR = Join-Path $target $lab
    Invoke-TrayPodsSetupBuild (@('clippy','--offline','--locked','--all-targets') + $features + @('--','-D','warnings'))
    $harness = Get-TrayPodsSetupImage (@('test','--no-run') + $features)
    $filters = @('--test-threads=1')
    if ($Archive -and $SkipHardLink) {
        $filters += @('--skip','disk_tests::changed_service_and_second_file_link_are_preserved')
        Write-Warning 'Hard-link test filtered. Run this test separately in a scratch directory with hard links enabled.'
    }
    Test-TrayPodsSetupPE $harness '--test-harness'
    & $harness @filters
    if ($LASTEXITCODE) { throw 'Offline tests failed' }
    $stand = Get-TrayPodsSetupImage (@('build','--release') + $features)
    Test-TrayPodsSetupPE $stand '--stand'
    $summary = @(& $stand --self-test)
    if ($LASTEXITCODE -or $summary.Count -ne 1 -or
        $summary[0] -notmatch "^PASS setup synthetic=true system_changes=0 real_payload=$bundle files=7 raw=\d+ compressed=\d+ auto_rollback=12 uncertain_retained=2 resumed_remove=7 peak_rust_heap=\d+$") {
        throw 'Synthetic matrix incomplete'
    }
    Write-Output $summary
    if ($Archive) {
        $flags = @('--release','--no-default-features','--features','windows-setup','--target-dir',(Join-Path $target 'inspect-only'))
        Invoke-TrayPodsSetupBuild (@('clippy','--offline','--locked') + $flags + @('--','-D','warnings'))
        $native = Get-TrayPodsSetupImage (@('build') + $flags)
        Test-TrayPodsSetupPE $native '--static-only'
        & python -B .\tools\prove_bundle.py --archive $Archive --service $svc --stand $stand --native $native
        if ($LASTEXITCODE) { throw 'Released images disagree with original files' }
        Write-Output 'Service and native setup compiled and inspected as data only.'
    }
} finally {
    $env:CARGO_TARGET_DIR = $original
    $env:TRAYPODS_AAP_PAYLOAD = $payload
    $env:SOURCE_DATE_EPOCH = $epoch
    Pop-Location
}
