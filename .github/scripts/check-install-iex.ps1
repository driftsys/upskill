# Runs install.ps1 the way users do, `irm ... | iex`, against a local copy of
# the built release files in dist/. Checks that the session keeps its
# variables and preferences, and that the built upskill.exe is installed.
# Written for both PowerShell 7 and Windows PowerShell 5.1.
# The parameter is not named Target: PowerShell variable names ignore case, so
# it would hide a leaked $target of install.ps1.
param([Parameter(Mandatory = $true)][string]$AssetTarget)

$ErrorActionPreference = 'Continue'
$ProgressPreference = 'Continue'

$server = Start-Process python -ArgumentList '-m', 'http.server', '8766', '--bind', '127.0.0.1', '--directory', 'dist' -PassThru
try {
    $ready = $false
    foreach ($i in 1..30) {
        try {
            Invoke-WebRequest -UseBasicParsing -Uri 'http://127.0.0.1:8766/' -ErrorAction Stop | Out-Null
            $ready = $true
            break
        } catch {
            Start-Sleep -Milliseconds 500
        }
    }
    if (-not $ready) { throw 'the local web server did not start' }

    $env:UPSKILL_BASE_URL = 'http://127.0.0.1:8766'
    $env:UPSKILL_INSTALL_DIR = Join-Path $env:RUNNER_TEMP ('upskill-iex-' + $PSVersionTable.PSVersion.Major)
    Get-Content -Raw ./install.ps1 | Invoke-Expression

    if ($ErrorActionPreference -ne 'Continue') { throw "install.ps1 changed ErrorActionPreference to $ErrorActionPreference" }
    if ($ProgressPreference -ne 'Continue') { throw "install.ps1 changed ProgressPreference to $ProgressPreference" }
    foreach ($name in 'Repo', 'Version', 'target', 'exe', 'installDir') {
        if (Test-Path "variable:$name") { throw "install.ps1 left the variable `$$name in the session" }
    }

    $built = Join-Path $env:RUNNER_TEMP ('built-iex-' + $PSVersionTable.PSVersion.Major)
    Expand-Archive -Path "dist/upskill-$AssetTarget.zip" -DestinationPath $built
    $want = (Get-FileHash (Join-Path $built 'upskill.exe')).Hash
    $got = (Get-FileHash (Join-Path $env:UPSKILL_INSTALL_DIR 'upskill.exe')).Hash
    if ($want -ne $got) { throw "installed upskill.exe ($got) is not the built one ($want)" }
    Write-Output "PowerShell $($PSVersionTable.PSVersion): install.ps1 through Invoke-Expression passed"
} finally {
    Stop-Process -Id $server.Id
}
