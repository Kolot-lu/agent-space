# Installs the `kas` binary from a GitHub release into %LOCALAPPDATA%\kas\bin.
#
#   powershell -ExecutionPolicy Bypass -File install.ps1
#
# Environment:
#   KAS_VERSION           release to install, e.g. 1.2.3 (default: latest)
#   KAS_INSTALL_DIR       target folder (default: %LOCALAPPDATA%\kas\bin)
#   KAS_INSTALL_BASE_URL  folder that holds SHA256SUMS and the archive; replaces the GitHub URL
$ErrorActionPreference = 'Stop'

$RepoUrl = 'https://github.com/Kolot-lu/agent-space/releases'
$Target = 'x86_64-pc-windows-msvc'

if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') {
    throw "unsupported architecture $($env:PROCESSOR_ARCHITECTURE) (supported: Windows x64)"
}

if ($env:KAS_INSTALL_BASE_URL) {
    $Base = $env:KAS_INSTALL_BASE_URL
} elseif ($env:KAS_VERSION) {
    $Base = "$RepoUrl/download/v$($env:KAS_VERSION.TrimStart('v'))"
} else {
    $Base = "$RepoUrl/latest/download"
}

$Work = Join-Path ([System.IO.Path]::GetTempPath()) ("kas-install-" + [System.Guid]::NewGuid())
New-Item -ItemType Directory -Path $Work | Out-Null
try {
    Write-Host "Downloading checksums ($Target)..."
    $Sums = Join-Path $Work 'SHA256SUMS'
    Invoke-WebRequest -UseBasicParsing -Uri "$Base/SHA256SUMS" -OutFile $Sums

    $Prefix = if ($env:KAS_VERSION) { "kas-$($env:KAS_VERSION.TrimStart('v'))-" } else { 'kas-' }
    $Entry = Get-Content $Sums | ForEach-Object {
        $Parts = $_ -split '\s+', 2
        if ($Parts.Count -eq 2) {
            [pscustomobject]@{ Hash = $Parts[0]; Name = $Parts[1].TrimStart('*') }
        }
    } | Where-Object { $_.Name.StartsWith($Prefix) -and $_.Name -match '^kas-\d' -and $_.Name.EndsWith("-$Target.zip") } |
        Select-Object -First 1
    if (-not $Entry) { throw "no release archive for $Target in SHA256SUMS" }

    Write-Host "Downloading $($Entry.Name)..."
    $Archive = Join-Path $Work $Entry.Name
    Invoke-WebRequest -UseBasicParsing -Uri "$Base/$($Entry.Name)" -OutFile $Archive
    $Actual = (Get-FileHash -Algorithm SHA256 -Path $Archive).Hash.ToLowerInvariant()
    if ($Actual -ne $Entry.Hash.ToLowerInvariant()) {
        throw "checksum mismatch for $($Entry.Name) (expected $($Entry.Hash), got $Actual); nothing was installed"
    }

    $Unpack = Join-Path $Work 'unpack'
    Expand-Archive -Path $Archive -DestinationPath $Unpack
    $Exe = Join-Path $Unpack 'kas.exe'
    if (-not (Test-Path $Exe)) { throw "$($Entry.Name) does not contain kas.exe" }

    $Dest = if ($env:KAS_INSTALL_DIR) { $env:KAS_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'kas\bin' }
    New-Item -ItemType Directory -Force -Path $Dest | Out-Null
    Copy-Item -Force $Exe (Join-Path $Dest 'kas.exe')
    Write-Host "Installed $(Join-Path $Dest 'kas.exe')"

    $OnPath = ($env:PATH -split ';') -contains $Dest
    if (-not $OnPath) {
        Write-Host "Add it to your PATH:  setx PATH `"$Dest;%PATH%`""
    }
    Write-Host ''
    Write-Host 'Next: run `kas service install --iroh`, then `kas pair` to connect your laptop.'
} finally {
    Remove-Item -Recurse -Force $Work -ErrorAction SilentlyContinue
}
