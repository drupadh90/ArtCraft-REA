$ErrorActionPreference = "Stop"

$RepoUrl = "https://github.com/drupadh90/ArtCraft-REA.git"
$ArchiveUrl = "https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip"
$TargetDir = if ($env:ARTCRAFT_SKILL_DIR) { $env:ARTCRAFT_SKILL_DIR } else { ".agents/skills/artcraft-rea" }

function Invoke-Native {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [Parameter(Mandatory = $true)][string[]]$Args,
        [switch]$AllowFailure
    )
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $Exe @Args
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $prevPref
    }
    if (-not $AllowFailure -and $code -ne 0) {
        throw "Command failed ($code): $Exe $($Args -join ' ')"
    }
    return $code
}

if (Test-Path (Join-Path $TargetDir ".git")) {
    Write-Host "Updating existing ArtCraft-REA installation in $TargetDir..."
    Invoke-Native -Exe "git" -Args @("-C", $TargetDir, "pull", "--ff-only") | Out-Null
} elseif (Get-Command git -ErrorAction SilentlyContinue) {
    $parentDir = Split-Path -Parent $TargetDir
    if ($parentDir) { New-Item -ItemType Directory -Force -Path $parentDir | Out-Null }
    Write-Host "Cloning ArtCraft-REA into $TargetDir..."
    Invoke-Native -Exe "git" -Args @("clone", "--depth", "1", $RepoUrl, $TargetDir) | Out-Null
} else {
    Write-Host "Downloading ArtCraft-REA archive into $TargetDir..."
    $zipPath = Join-Path $env:TEMP "ArtCraft-REA-$([guid]::NewGuid().ToString('N')).zip"
    $extractDir = Join-Path $env:TEMP "ArtCraft-REA-$([guid]::NewGuid().ToString('N'))"
    try {
        Invoke-WebRequest -Uri $ArchiveUrl -OutFile $zipPath
        Expand-Archive -Path $zipPath -DestinationPath $extractDir -Force
        $extracted = Join-Path $extractDir "ArtCraft-REA-main"
        $parentDir = Split-Path -Parent $TargetDir
        if ($parentDir) { New-Item -ItemType Directory -Force -Path $parentDir | Out-Null }
        if (Test-Path $TargetDir) { Remove-Item -Recurse -Force $TargetDir }
        Move-Item -Path $extracted -Destination $TargetDir
    } finally {
        Remove-Item -Path $zipPath, $extractDir -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$CargoExe = $null
$cargoCmd = Get-Command cargo -ErrorAction SilentlyContinue
if ($cargoCmd) {
    $CargoExe = $cargoCmd.Source
} elseif ($env:CARGO_HOME -and (Test-Path (Join-Path $env:CARGO_HOME "bin\cargo.exe"))) {
    $CargoExe = Join-Path $env:CARGO_HOME "bin\cargo.exe"
} elseif (Test-Path "D:\rust\cargo\bin\cargo.exe") {
    $CargoExe = "D:\rust\cargo\bin\cargo.exe"
    if (-not $env:CARGO_HOME) { $env:CARGO_HOME = "D:\rust\cargo" }
    if (-not $env:RUSTUP_HOME -and (Test-Path "D:\rust\rustup")) { $env:RUSTUP_HOME = "D:\rust\rustup" }
}

if ($CargoExe) {
    Write-Host "Building Rust core binaries..."
    $cargoBinDir = Split-Path -Parent $CargoExe
    if ($env:PATH -notlike "*$cargoBinDir*") { $env:PATH = "$cargoBinDir;$env:PATH" }
    Invoke-Native -Exe $CargoExe -Args @("build", "--manifest-path", (Join-Path $TargetDir "rust-core/Cargo.toml"), "--bins") | Out-Null
} else {
    Write-Host "Note: 'cargo' not found. Install Rust and run: cargo build --manifest-path $TargetDir/rust-core/Cargo.toml --bins"
}

$pyCmd = Get-Command python -ErrorAction SilentlyContinue
if ($pyCmd) {
    $pipCode = Invoke-Native -Exe $pyCmd.Source -Args @("-m", "pip", "install", "--disable-pip-version-check", "-e", (Join-Path $TargetDir "python-bridge"), "--quiet") -AllowFailure
    if ($pipCode -ne 0) {
        Write-Host "Note: pip editable install skipped; run via `$env:PYTHONPATH='$TargetDir/python-bridge/src'; python -m artcraft_rea --help"
    }
}

Write-Host "ArtCraft-REA skill ready at: $(Join-Path $TargetDir 'SKILL.md')"
