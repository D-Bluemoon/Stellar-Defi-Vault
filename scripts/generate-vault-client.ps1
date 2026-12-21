$ErrorActionPreference = "Stop"

$root = Resolve-Path (Join-Path $PSScriptRoot "..")
$wasm = Join-Path $root "target\wasm32v1-none\release\stellar_defi_vault.wasm"
$output = Join-Path $root "packages\vault-client"

Push-Location $root
try {
    cargo build --locked --target wasm32v1-none --release --package stellar-defi-vault --features vault-wasm
    stellar contract bindings rust --wasm $wasm
    if (-not (Test-Path $output)) {
        throw "Rust binding generator did not produce $output"
    }
}
finally {
    Pop-Location
}
