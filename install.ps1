# upskill installer for Windows: downloads a prebuilt release binary.
#
#   irm https://raw.githubusercontent.com/driftsys/upskill/main/install.ps1 | iex
#
# Environment:
#   UPSKILL_VERSION       Release tag to install (default: latest)
#   UPSKILL_INSTALL_DIR   Install directory (default: $HOME\.local\bin)
#   UPSKILL_BASE_URL      Download from this URL instead of the GitHub release,
#                         for example an internal mirror of the release files
# The script runs in a child scope, so `irm | iex` changes no variable or
# preference of the calling session.
& {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    $Repo = 'driftsys/upskill'
    $Version = if ($env:UPSKILL_VERSION) { $env:UPSKILL_VERSION } else { 'latest' }

    # A 32-bit PowerShell on a 64-bit Windows reports the host in PROCESSOR_ARCHITEW6432.
    $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    switch ($arch) {
        'AMD64' { $target = 'x86_64-pc-windows-msvc' }
        'ARM64' { $target = 'aarch64-pc-windows-msvc' }
        default { throw "install.ps1: no prebuilt binary for Windows/$arch; install with: cargo install upskill" }
    }

    $asset = "upskill-$target.zip"
    if ($env:UPSKILL_BASE_URL) {
        $base = $env:UPSKILL_BASE_URL.TrimEnd('/')
    } elseif ($Version -eq 'latest') {
        $base = "https://github.com/$Repo/releases/latest/download"
    } else {
        $base = "https://github.com/$Repo/releases/download/$Version"
    }

    $installDir = $env:UPSKILL_INSTALL_DIR
    if (-not $installDir) {
        $installDir = Join-Path $HOME '.local\bin'
    }

    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ([System.IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $tmp | Out-Null
    try {
        Write-Host "Downloading $asset ($Version)..."
        $zip = Join-Path $tmp $asset
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset" -OutFile $zip
        Invoke-WebRequest -UseBasicParsing -Uri "$base/$asset.sha256" -OutFile "$zip.sha256"

        Write-Host 'Verifying checksum...'
        $expected = ((Get-Content "$zip.sha256" -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
        $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
        if ($expected -ne $actual) {
            throw "install.ps1: checksum verification failed for $asset"
        }

        Expand-Archive -Path $zip -DestinationPath $tmp -Force
        New-Item -ItemType Directory -Path $installDir -Force | Out-Null
        $exe = Join-Path $installDir 'upskill.exe'
        try {
            Move-Item -Path (Join-Path $tmp 'upskill.exe') -Destination $exe -Force
        } catch {
            throw "install.ps1: cannot replace $exe; close any running upskill and try again ($_)"
        }
    } finally {
        Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
    }

    Write-Host "Installed upskill to $exe"
    $onPath = ($env:PATH -split ';') | Where-Object { $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') }
    if (-not $onPath) {
        Write-Host "Note: $installDir is not on your PATH. Add it for your user with:"
        Write-Host "  [Environment]::SetEnvironmentVariable('Path', `"$installDir;`" + [Environment]::GetEnvironmentVariable('Path', 'User'), 'User')"
    }

    & $exe --version

    Write-Host @'
Set up upskill in your AI client (skills and update notices):
  claude  plugin marketplace add driftsys/metapowers; claude  plugin install upskill@metapowers
  copilot plugin marketplace add driftsys/metapowers; copilot plugin install upskill@metapowers
opencode: upskill add driftsys/upskill --global --opencode
'@
}
