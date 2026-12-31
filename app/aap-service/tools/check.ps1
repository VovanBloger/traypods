# Only the synthetic target may be executed. No elevation or system setup.
[CmdletBinding()]
param(
    [switch]$Endurance,
    [switch]$NoIpc,
    [switch]$CompileService,
    [switch]$WithEngineTests
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
function Invoke-TrayPodsHostCargo {
    param([string[]]$CargoArguments)
    & cargo @CargoArguments
    if ($LASTEXITCODE) { throw ('Cargo failed ' + ($CargoArguments -join ' ')) }
}
function Get-TrayPodsHostImage {
    param([string[]]$CargoArguments)
    $lines = @(& cargo @CargoArguments --offline --locked --message-format=json)
    if ($LASTEXITCODE) {
        $lines | ForEach-Object { ConvertFrom-Json -InputObject $_ } |
            Where-Object { $_.reason -eq 'compiler-message' } | ForEach-Object { Write-Warning $_.message.rendered }
        throw 'No executable produced'
    }
    $images = @($lines | ForEach-Object { ConvertFrom-Json -InputObject $_ } |
        Where-Object { $_.reason -eq 'compiler-artifact' -and $_.executable -and $_.target.name -eq 'TrayPods-Aap-Host' } |
        ForEach-Object { $_.executable })
    if ($images.Count -ne 1) { throw 'Ambiguous output' }
    return $images[0]
}
function Confirm-TrayPodsFixture {
    param([string]$Image,[string]$Mode,[string]$Digest)
    if ((Get-FileHash -LiteralPath $Image -Algorithm SHA256).Hash -ne $Digest) { throw 'Image changed' }
    $lines = @(& $Image $Mode)
    $exitCode = $LASTEXITCODE
    $lines | Write-Output
    if ($exitCode -or !($lines -match '^inbox=true class_cuts=3 restored=true$') -or !($lines -match '^PASS synthetic=true') -or ($lines -match '^FAIL ')) { throw "Stand failed $Mode" }
    if ($Mode -eq '--extended') {
        if (@($lines -match '^fault_case=\d+ ').Count -ne 10 -or
            !($lines -match '^fault_case=9 manual_driver_preserved=true return_record_retained=true$') -or
            !($lines -match '^abrupt supervisor exit, .*OK$') -or !($lines -match '^simulated suspend/resume .*OK$') -or
            !($lines -match '^traffic ticks=10000 replies=140000 ')) { throw 'Incomplete fault matrix' }
    }
    if ($Mode -eq '--endurance' -and (!($lines -match '^paced_ticks=30000 verified_replies=420000 ') -or
        !($lines -match '^worker_windows=\d+ ') -or !($lines -match '^additional_cycles=32 '))) { throw 'Incomplete sustained run' }
}
Push-Location -LiteralPath (Join-Path $PSScriptRoot '..')
try {
    Invoke-TrayPodsHostCargo @('fmt','--all','--','--check')
    Invoke-TrayPodsHostCargo @('clippy','--all-targets','--locked','--offline','--','-D','warnings')
    $harness = Get-TrayPodsHostImage @('test','--no-run')
    & python -B ..\aap\tools\verify_lab.py $harness --test-harness
    if ($LASTEXITCODE) { throw 'Harness must have no device imports' }
    & $harness --test-threads=1
    if ($LASTEXITCODE) { throw 'Host tests failed' }
    $fixture = Get-TrayPodsHostImage @('build','--release')
    $digest = (Get-FileHash -LiteralPath $fixture -Algorithm SHA256).Hash
    & python -B .\tools\audit.py $fixture
    if ($LASTEXITCODE) { throw 'Not an isolated fixture' }
    if ($NoIpc) {
        if ($Endurance) { throw 'Endurance requires local IPC' }
        Write-Output 'Fixture built and verified. IPC integration not run.'
    } else {
        Confirm-TrayPodsFixture $fixture '--self-test' $digest
        Confirm-TrayPodsFixture $fixture '--extended' $digest
        if ($Endurance) { Confirm-TrayPodsFixture $fixture '--endurance' $digest }
    }
    if ($CompileService) {
        $dir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $PWD.Path 'target' }
        $buildOnly = Join-Path $dir 'service-build-only'
        $flags = @('--no-default-features','--features','windows-service','--target-dir',$buildOnly,'--release')
        Invoke-TrayPodsHostCargo (@('clippy','--locked','--offline') + $flags + @('--','-D','warnings'))
        $image = Get-TrayPodsHostImage (@('build') + $flags)
        # This is strictly a static inspection. No invocation, copy or registration.
        & python -B .\tools\audit.py $image --inspect-service
        if ($LASTEXITCODE) { throw 'Wrong system profile' }
    }
    if ($WithEngineTests) { & ..\aap\tools\check.ps1 -WithDesktopTests }
} finally {
    Pop-Location
}
