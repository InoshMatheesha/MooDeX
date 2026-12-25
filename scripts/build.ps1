# build.ps1 - Local release build: the native app as MooDeX.exe + NSIS/MSI installers (+ signed updater feed).
# Usage: powershell -ExecutionPolicy Bypass -File scripts\build.ps1 [-NoBundle]
param([switch]$NoBundle, [string]$CertPath)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$env:Path = "$env:USERPROFILE\.cargo\bin;$env:Path"

# GNU toolchain hosts need MinGW gcc for the bundled SQLite, ring and libwebp C sources.
$mingw = "C:\msys64\mingw64\bin"
$gnu = (rustup show active-toolchain) -match "gnu"
if ($gnu -and (Test-Path $mingw)) { $env:Path = "$mingw;$env:Path" }

$rel = Join-Path $root "target\release"
# A MooDeX running from the build output folder locks MooDeX.exe and breaks linking/bundling.
$locked = Get-Process -Name MooDeX, MooDeX-native -ErrorAction SilentlyContinue | Where-Object { $_.Path -and $_.Path.StartsWith($rel, [StringComparison]::OrdinalIgnoreCase) }
if ($locked) {
    throw "MooDeX is running - quit it from the tray icon (Quit MooDeX), then build again."
}
$exe = Join-Path $rel "MooDeX.exe"
$conf = Get-Content (Join-Path $root "app\src-tauri\tauri.conf.json") -Raw | ConvertFrom-Json
$version = $conf.version

# Updater packages are minisign-signed with the private key kept outside the repo.
$keyFile = Join-Path $env:USERPROFILE ".tauri\moodex.key"
$bundleArgs = @()
if (Test-Path $keyFile) {
    $env:TAURI_SIGNING_PRIVATE_KEY = Get-Content $keyFile -Raw
    if (-not $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD) { $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = "" }
} else {
    Write-Warning "No updater key at $keyFile - building without updater packages."
    $bundleArgs = @("--config", '{"bundle":{"createUpdaterArtifacts":false}}')
}

# The certificate's password: from $env:MOODEX_SIGN_PASSWORD, else the saved copy, else typed once and saved.
# The copy is encrypted by Windows for this user on this PC; delete the .password file to forget it.
function Get-SignPassword([string]$cert) {
    $store = [IO.Path]::ChangeExtension($cert, ".password")
    $plain = { param($s) (New-Object PSCredential "x", $s).GetNetworkCredential().Password }
    $opens = {
        param($p)
        try { [void](New-Object Security.Cryptography.X509Certificates.X509Certificate2 $cert, $p); $true } catch { $false }
    }
    if ($env:MOODEX_SIGN_PASSWORD) {
        if (& $opens $env:MOODEX_SIGN_PASSWORD) { return $env:MOODEX_SIGN_PASSWORD }
        throw "MOODEX_SIGN_PASSWORD does not open $cert."
    }
    if (Test-Path $store) {
        # Unreadable or out of date (another user, a new certificate or password): ask again.
        try { $p = & $plain ((Get-Content $store -Raw).Trim() | ConvertTo-SecureString -ErrorAction Stop) } catch { $p = $null }
        if ($p -and (& $opens $p)) { return $p }
    }
    $typed = Read-Host "Password of $cert" -AsSecureString
    $p = & $plain $typed
    if (-not (& $opens $p)) { throw "That password does not open $cert." }
    $typed | ConvertFrom-SecureString | Set-Content $store
    return $p
}

# Authenticode: sign with the local certificate when present (kept outside the repo).
# Override with -CertPath; set MOODEX_SIGNTOOL if signtool.exe isn't found.
if (-not $CertPath) { $CertPath = Join-Path $env:USERPROFILE ".moodex-signing\MooDeX.pfx" }
$signArgs = $null
if (Test-Path $CertPath) {
    $signtool = $env:MOODEX_SIGNTOOL
    if (-not $signtool) {
        $signtool = (Get-ChildItem "C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe" -ErrorAction SilentlyContinue | Select-Object -Last 1).FullName
    }
    if (-not $signtool -or -not (Test-Path $signtool)) { throw "signtool.exe not found - set MOODEX_SIGNTOOL to its full path." }
    $env:MOODEX_SIGN_PASSWORD = Get-SignPassword $CertPath
    $signArgs = @("sign", "/f", $CertPath, "/p", $env:MOODEX_SIGN_PASSWORD, "/fd", "SHA256",
        "/tr", "http://timestamp.digicert.com", "/td", "SHA256", "/d", "MooDeX")
    # tauri bundle signs the installers and bundled DLLs; the main exe is signed below before bundling.
    $signConf = @{ bundle = @{ windows = @{ signCommand = @{ cmd = $signtool; args = $signArgs + "%1" } } } }
    $signConfPath = Join-Path $env:TEMP "moodex-sign.conf.json"
    [IO.File]::WriteAllText($signConfPath, ($signConf | ConvertTo-Json -Depth 6), (New-Object Text.UTF8Encoding $false))
    $bundleArgs += @("--config", $signConfPath)
} else {
    Write-Warning "No signing certificate at $CertPath - building unsigned."
}

Push-Location (Join-Path $root "app")
try {
    if (-not (Test-Path "node_modules")) { npm ci }
    cargo build --release --locked -p moodex-native
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
    # The installers and the updater know the app as MooDeX.exe; Tauri only packages it.
    Copy-Item (Join-Path $rel "MooDeX-native.exe") $exe -Force
    # Left by builds of the earlier app, which needed it; the packager would pick it up again.
    Remove-Item (Join-Path $rel "WebView2Loader.dll") -ErrorAction SilentlyContinue

    # GNU embeds DWARF in the exe; archive it as MooDeX.debug, never ship it.
    if ($gnu) {
        $full = Join-Path $rel "MooDeX.full.exe"
        Copy-Item $exe $full -Force
        & "$mingw\objcopy.exe" --only-keep-debug $full (Join-Path $rel "MooDeX.debug")
        & "$mingw\objcopy.exe" --strip-debug "--add-gnu-debuglink=$(Join-Path $rel 'MooDeX.debug')" $full $exe
        Remove-Item $full
    }

    if ($signArgs) {
        & $signtool @signArgs $exe
        if ($LASTEXITCODE -ne 0) { throw "signing MooDeX.exe failed" }
    }

    if (-not $NoBundle) {
        # --ci: the updater key has no password, and without it Tauri would stop to ask for one.
        npx tauri bundle --ci @bundleArgs
        if ($LASTEXITCODE -ne 0) { throw "tauri bundle failed" }
    }
} finally {
    Pop-Location
    # Both files hold the signing password in plain text.
    if ($signConfPath) { Remove-Item $signConfPath -ErrorAction SilentlyContinue }
    Remove-Item (Join-Path $rel "nsis\x64\installer.nsi") -ErrorAction SilentlyContinue
}

# Updater feed for GitHub Releases: latest.json points at the signed NSIS installer.
$setup = Join-Path $rel "bundle\nsis\MooDeX_${version}_x64-setup.exe"
$sig = "$setup.sig"
if (Test-Path $sig) {
    $changelog = Get-Content (Join-Path $root "CHANGELOG.md") -Raw
    $m = [regex]::Match($changelog, "(?s)## $([regex]::Escape($version))[^\n]*\n(.*?)(?=\n## |\z)")
    $notes = if ($m.Success) { $m.Groups[1].Value.Trim() } else { "MooDeX $version" }
    $url = "https://github.com/InoshMatheesha/MooDeX/releases/download/v$version/MooDeX_${version}_x64-setup.exe"
    $entry = @{ signature = (Get-Content $sig -Raw).Trim(); url = $url }
    $feed = [ordered]@{
        version   = $version
        notes     = $notes
        pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
        platforms = [ordered]@{ "windows-x86_64" = $entry; "windows-x86_64-nsis" = $entry }
    }
    $feedPath = Join-Path $rel "bundle\latest.json"
    # No BOM: the updater parses this with a strict JSON reader.
    [IO.File]::WriteAllText($feedPath, ($feed | ConvertTo-Json -Depth 5), (New-Object Text.UTF8Encoding $false))
    Write-Host "Updater feed: $feedPath"
}

# Checksums published with the release.
if (-not $NoBundle) {
    $msi = Join-Path $rel "bundle\msi\MooDeX_${version}_x64_en-US.msi"
    $made = @($setup, "$setup.sig", $msi, "$msi.sig") | Where-Object { Test-Path $_ }
    $sums = $made | ForEach-Object { "{0}  {1}" -f (Get-FileHash $_ -Algorithm SHA256).Hash.ToLower(), (Split-Path $_ -Leaf) }
    [IO.File]::WriteAllLines((Join-Path $rel "bundle\SHA256SUMS.txt"), [string[]]$sums)
}

if (Test-Path $exe) {
    $h = (Get-FileHash $exe -Algorithm SHA256).Hash
    Write-Host "Built $exe ($([math]::Round((Get-Item $exe).Length / 1MB, 1)) MB)`nSHA-256 $h"
    $sig = Get-AuthenticodeSignature $exe
    if ($sig.SignerCertificate) {
        Write-Host "Signed by $($sig.SignerCertificate.Subject) (timestamped: $([bool]$sig.TimeStamperCertificate))"
    } else {
        Write-Warning "Not Authenticode-signed: Windows SmartScreen will warn until a code-signing certificate is used."
    }
}
