$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent $PSScriptRoot
Set-Location $Root

$Conf = Get-Content "src-tauri/tauri.conf.json" -Raw | ConvertFrom-Json
$Version = $Conf.version
Write-Host "=== Building Nexora v$Version (Unified Custom Setup + Updater) ===" -ForegroundColor Cyan

Write-Host "[1/6] Building frontend (dist/)..." -ForegroundColor Yellow
npm run build
if ($LASTEXITCODE -ne 0) { throw "npm run build failed" }

Write-Host "[2/6] Building nexora.exe & nexora-pack.exe..." -ForegroundColor Yellow
cargo build --release -p nexora --features custom-protocol
if ($LASTEXITCODE -ne 0) { throw "cargo build nexora failed" }
cargo build --release -p nexora-installer-core --bin nexora-pack
if ($LASTEXITCODE -ne 0) { throw "cargo build nexora-pack failed" }

$AppExe = Join-Path $Root "target\release\nexora.exe"
$PackExe = Join-Path $Root "target\release\nexora-pack.exe"
if (-not (Test-Path $AppExe)) { throw "nexora.exe not found at $AppExe" }
if (-not (Test-Path $PackExe)) { throw "nexora-pack.exe not found at $PackExe" }

Write-Host "[3/6] Packing sealed zstd payload..." -ForegroundColor Yellow
$PayloadOut = Join-Path $Root "target\release\nexora-payload.bin"
if (Test-Path $PayloadOut) { Remove-Item -Force $PayloadOut }

$PackArgs = @("Nexora", $Version, $PayloadOut, "nexora.exe=$AppExe")
if (Test-Path (Join-Path $Root "LICENSE-MIT")) {
    $PackArgs += "LICENSE-MIT=$(Join-Path $Root 'LICENSE-MIT')"
} elseif (Test-Path (Join-Path $Root "README.md")) {
    $PackArgs += "README.md=$(Join-Path $Root 'README.md')"
}
& $PackExe @PackArgs
if ($LASTEXITCODE -ne 0) { throw "nexora-pack failed with exit code $LASTEXITCODE" }
if (-not (Test-Path $PayloadOut)) { throw "Payload file was not created at $PayloadOut" }
$PayloadBytes = (Get-Item $PayloadOut).Length
if ($PayloadBytes -lt 100000) { throw "Payload file is unexpectedly small ($PayloadBytes bytes) — aborting!" }
Write-Host ("Packed sealed payload: {0:N2} MB ($PayloadBytes bytes)" -f ($PayloadBytes/1MB)) -ForegroundColor Cyan

Write-Host "[4/6] Building nexora-setup.exe..." -ForegroundColor Yellow
$env:NEXORA_PAYLOAD_PATH = (Resolve-Path $PayloadOut).Path
cargo build --release -p nexora-setup --features custom-protocol
if ($LASTEXITCODE -ne 0) { throw "cargo build nexora-setup failed" }
$SetupRaw = Join-Path $Root "target\release\nexora-setup.exe"
if (-not (Test-Path $SetupRaw)) { throw "nexora-setup.exe not found at $SetupRaw" }

Write-Host "[5/6] Packaging dist-release..." -ForegroundColor Yellow
$DistDir = Join-Path $Root "dist-release"
if (Test-Path $DistDir) { Remove-Item -Recurse -Force $DistDir }
New-Item -ItemType Directory -Path $DistDir | Out-Null

$SetupName = "Nexora-$Version-setup.exe"
$SetupOut = Join-Path $DistDir $SetupName
Copy-Item $SetupRaw $SetupOut

$Sha256 = (Get-FileHash -Algorithm SHA256 $SetupOut).Hash.ToLowerInvariant()
Set-Content -Path "$SetupOut.sha256" -Value $Sha256 -NoNewline

Write-Host "[6/6] Signing $SetupName..." -ForegroundColor Yellow
if (-not [string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY)) {
    $CleanKey = ($env:TAURI_SIGNING_PRIVATE_KEY -replace '\s+', '')
    $SignArgs = @("tauri", "signer", "sign", "--private-key", $CleanKey)
    if (-not [string]::IsNullOrWhiteSpace($env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD)) {
        $SignArgs += @("--password", $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD)
    }
    $SignArgs += $SetupOut
    & npx @SignArgs
    if ($LASTEXITCODE -ne 0) { throw "tauri signer sign failed with exit code $LASTEXITCODE" }
} else {
    Write-Warning "TAURI_SIGNING_PRIVATE_KEY not set — skipping signature."
}

$AppBytes = (Get-Item $AppExe).Length
$SetupBytes = (Get-Item $SetupOut).Length
Write-Host ("=== Build Complete: nexora.exe = {0:N2} MB | {1} = {2:N2} MB | sha256={3} ===" -f ($AppBytes/1MB), $SetupName, ($SetupBytes/1MB), $Sha256) -ForegroundColor Green
