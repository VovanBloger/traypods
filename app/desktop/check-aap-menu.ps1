# Run from a full checkout. Only a bench broker and one offscreen test run.
$ErrorActionPreference = 'Stop'
$previous = $env:TRAYPODS_MENU_BENCH
Push-Location -LiteralPath $PSScriptRoot
try {
    # Use dev output to keep the native release binary separate.
    $broker = @(& cargo build --locked --offline --manifest-path ../aap-service/Cargo.toml --no-default-features --features bench --bin TrayPods-Aap-Host --message-format=json-render-diagnostics |
        ConvertFrom-Json | Where-Object { $_.executable -and $_.target.name -eq 'TrayPods-Aap-Host' } |
        ForEach-Object { $_.executable })
    if ($LASTEXITCODE -or $broker.Count -ne 1) { throw 'bench build' }
    $bin = $broker[0]
    $hash = (Get-FileHash -LiteralPath $bin).Hash
    python -B ../aap-service/tools/audit.py $bin
    if ($LASTEXITCODE) { throw 'not a simulator' }
    $tests = @(& cargo test --locked --offline --features airpods-bridge-lab --no-run --message-format=json-render-diagnostics |
        ConvertFrom-Json | Where-Object { $_.executable } | ForEach-Object { $_.executable })
    if ($LASTEXITCODE -or $tests.Count -ne 1) { throw 'test build' }
    $test = $tests[0]
    $case = 'ui::tray_menu::tests::listening_cases::real_menu_through_supervisor_and_synthetic_radio'
    $listed = & $test --list --ignored --exact $case
    if ($LASTEXITCODE -or $listed -cnotcontains "${case}: test") { throw 'missing test' }
    if ((Get-FileHash -LiteralPath $bin).Hash -ne $hash) { throw 'simulator changed' }
    $env:TRAYPODS_MENU_BENCH = $bin
    & $test --ignored --exact --test-threads=1 --nocapture $case
    if ($LASTEXITCODE) { throw 'menu integration' }
} finally {
    $env:TRAYPODS_MENU_BENCH = $previous
    Pop-Location
}
