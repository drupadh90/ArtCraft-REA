param(
    [Parameter(Position = 0)]
    [string]$TargetDir = "",
    [ValidateSet("generic", "codex", "antigravity", "claude-code", "cursor")]
    [string]$Agent = $(if ($env:ARTCRAFT_AGENT) { $env:ARTCRAFT_AGENT } else { "generic" }),
    [string]$LocalRepo = $(if ($env:ARTCRAFT_LOCAL_REPO) { $env:ARTCRAFT_LOCAL_REPO } else { "" }),
    [switch]$WithAgentsMd
)

$ErrorActionPreference = "Stop"

try {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12 -bor 3072
} catch {
    [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
}

$RepoUrl = if ($env:ARTCRAFT_REPO_URL) { $env:ARTCRAFT_REPO_URL } else { "https://github.com/drupadh90/ArtCraft-REA.git" }
$ZipUrl = if ($env:ARTCRAFT_ARCHIVE_URL) { $env:ARTCRAFT_ARCHIVE_URL } else { "https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip" }

if ([string]::IsNullOrWhiteSpace($TargetDir)) {
    if (-not [string]::IsNullOrWhiteSpace($env:ARTCRAFT_SKILL_DIR)) {
        $TargetDir = $env:ARTCRAFT_SKILL_DIR
    } elseif ($Agent -eq "claude-code") {
        $TargetDir = ".claude\skills\artcraft-rea"
    } else {
        $TargetDir = ".agents\skills\artcraft-rea"
    }
}

function Invoke-NativeChecked {
    param(
        [Parameter(Mandatory = $true)][string]$Exe,
        [string[]]$ToolArgs = @()
    )
    & $Exe @ToolArgs
    if ($LASTEXITCODE -ne 0) {
        throw "Command failed ($LASTEXITCODE): $Exe $($ToolArgs -join ' ')"
    }
}

function Invoke-WithRetry {
    param(
        [Parameter(Mandatory = $true)][scriptblock]$Action,
        [int]$MaxAttempts = 3
    )
    $delaySec = 2
    for ($attempt = 1; $attempt -le $MaxAttempts; $attempt++) {
        try {
            & $Action
            return
        } catch {
            if ($attempt -eq $MaxAttempts) {
                throw
            }
            Write-Warning "Attempt $attempt/$MaxAttempts failed ($($_.Exception.Message)); retrying in ${delaySec}s..."
            Start-Sleep -Seconds $delaySec
            $delaySec *= 2
        }
    }
}

function Copy-LocalRepo {
    param(
        [Parameter(Mandatory = $true)][string]$SourcePath,
        [Parameter(Mandatory = $true)][string]$DestPath
    )
    $srcResolved = (Resolve-Path $SourcePath).Path
    if (-not (Test-Path $DestPath)) {
        New-Item -ItemType Directory -Path $DestPath -Force | Out-Null
    }
    $dstResolved = (Resolve-Path $DestPath).Path
    if ($srcResolved.TrimEnd('\') -eq $dstResolved.TrimEnd('\')) {
        return
    }
    $gitCmd = Get-Command git -ErrorAction SilentlyContinue
    if ($gitCmd -and (Test-Path (Join-Path $srcResolved ".git"))) {
        if (Test-Path (Join-Path $dstResolved ".git")) {
            Invoke-NativeChecked "git" @("-C", $dstResolved, "pull", "--ff-only", $srcResolved)
        } else {
            Remove-Item -Recurse -Force $dstResolved -ErrorAction SilentlyContinue
            Invoke-NativeChecked "git" @("clone", "--depth", "1", $srcResolved, $dstResolved)
        }
        return
    }
    Get-ChildItem -Path $srcResolved -Force | Where-Object {
        $_.Name -notin @(".git", ".artcraft-smoke")
    } | ForEach-Object {
        $targetItem = Join-Path $dstResolved $_.Name
        if ($_.PSIsContainer) {
            Copy-Item -Path $_.FullName -Destination $targetItem -Recurse -Force
        } else {
            Copy-Item -Path $_.FullName -Destination $targetItem -Force
        }
    }
    $rustTarget = Join-Path $dstResolved "rust-core\target"
    if (Test-Path $rustTarget) {
        Remove-Item -Recurse -Force $rustTarget -ErrorAction SilentlyContinue
    }
}

$ScriptDir = if ($PSScriptRoot) { $PSScriptRoot } else { (Get-Location).Path }
$HasLocalCheckout = (Test-Path (Join-Path $ScriptDir "SKILL.md")) -and (Test-Path (Join-Path $ScriptDir "rust-core\Cargo.toml"))
$ForceRemote = ($env:ARTCRAFT_FORCE_REMOTE -eq "1")

if (-not [string]::IsNullOrWhiteSpace($LocalRepo)) {
    Write-Host "Installing ArtCraft-REA from local repository '$LocalRepo' -> '$TargetDir'..."
    Copy-LocalRepo -SourcePath $LocalRepo -DestPath $TargetDir
} elseif ($HasLocalCheckout -and (-not $ForceRemote)) {
    Write-Host "Installing ArtCraft-REA from local checkout '$ScriptDir' -> '$TargetDir'..."
    Copy-LocalRepo -SourcePath $ScriptDir -DestPath $TargetDir
} else {
    $parent = Split-Path -Parent $TargetDir
    if (-not [string]::IsNullOrWhiteSpace($parent) -and (-not (Test-Path $parent))) {
        New-Item -ItemType Directory -Path $parent -Force | Out-Null
    }

    $gitCmd = Get-Command git -ErrorAction SilentlyContinue
    $installedOk = $false
    if (Test-Path (Join-Path $TargetDir ".git")) {
        Write-Host "Updating existing ArtCraft-REA clone in '$TargetDir'..."
        Invoke-WithRetry -Action { Invoke-NativeChecked "git" @("-C", $TargetDir, "pull", "--ff-only") }
        $installedOk = $true
    } elseif ($gitCmd) {
        Write-Host "Cloning ArtCraft-REA into '$TargetDir'..."
        try {
            Invoke-WithRetry -Action { Invoke-NativeChecked "git" @("clone", "--depth", "1", $RepoUrl, $TargetDir) }
            $installedOk = $true
        } catch {
            Write-Warning "git clone failed ($($_.Exception.Message)); falling back to zip archive download..."
        }
    }

    if (-not $installedOk) {
        $tmpZip = Join-Path ([System.IO.Path]::GetTempPath()) ("artcraft-rea-" + [guid]::NewGuid().ToString("N") + ".zip")
        $tmpExtract = Join-Path ([System.IO.Path]::GetTempPath()) ("artcraft-rea-" + [guid]::NewGuid().ToString("N"))
        try {
            Write-Host "Downloading ArtCraft-REA archive into '$TargetDir'..."
            Invoke-WithRetry -Action {
                Invoke-WebRequest -Uri $ZipUrl -OutFile $tmpZip -UseBasicParsing -TimeoutSec 60
            }
            Expand-Archive -Path $tmpZip -DestinationPath $tmpExtract -Force
            $inner = Get-ChildItem -Path $tmpExtract -Directory | Select-Object -First 1
            New-Item -ItemType Directory -Path $TargetDir -Force | Out-Null
            Copy-Item -Path (Join-Path $inner.FullName "*") -Destination $TargetDir -Recurse -Force
            $installedOk = $true
        } catch {
            if ($HasLocalCheckout) {
                Write-Warning "Network download failed ($($_.Exception.Message)); falling back to local checkout '$ScriptDir'..."
                Copy-LocalRepo -SourcePath $ScriptDir -DestPath $TargetDir
                $installedOk = $true
            } else {
                throw "Failed to download ArtCraft-REA after retries ($($_.Exception.Message)). Clone manually or pass -LocalRepo <path> / `$env:ARTCRAFT_LOCAL_REPO."
            }
        } finally {
            if (Test-Path $tmpZip) { Remove-Item -Force $tmpZip }
            if (Test-Path $tmpExtract) { Remove-Item -Recurse -Force $tmpExtract }
        }
    }
}

$ResolvedTarget = (Resolve-Path $TargetDir).Path

if ($Agent -eq "cursor") {
    $cursorRuleSrc = Join-Path $ResolvedTarget "adapters\cursor\artcraft-rea.mdc"
    if (Test-Path $cursorRuleSrc) {
        New-Item -ItemType Directory -Path ".cursor\rules" -Force | Out-Null
        Copy-Item -Path $cursorRuleSrc -Destination ".cursor\rules\artcraft-rea.mdc" -Force
        Write-Host "Installed Cursor rule -> .cursor\rules\artcraft-rea.mdc"
    }
}

if (($WithAgentsMd -or ($env:ARTCRAFT_INSTALL_AGENTS_MD -eq "1")) -and (-not (Test-Path "AGENTS.md"))) {
    $agentsTemplate = Join-Path $ResolvedTarget "templates\AGENTS.md"
    if (Test-Path $agentsTemplate) {
        Copy-Item -Path $agentsTemplate -Destination "AGENTS.md"
        Write-Host "Installed clean-room firewall -> .\AGENTS.md"
    }
}

$cargoCmd = Get-Command cargo -ErrorAction SilentlyContinue
if (-not $cargoCmd) {
    foreach ($candidate in @(
        (Join-Path $env:CARGO_HOME "bin\cargo.exe"),
        (Join-Path $HOME ".cargo\bin\cargo.exe")
    )) {
        if (-not [string]::IsNullOrWhiteSpace($candidate) -and (Test-Path $candidate)) {
            $env:PATH = "$(Split-Path -Parent $candidate);$env:PATH"
            $cargoCmd = Get-Command cargo -ErrorAction SilentlyContinue
            break
        }
    }
}

if ($cargoCmd) {
    Write-Host "Building rust-core binaries..."
    Invoke-NativeChecked $cargoCmd.Source @("build", "--manifest-path", (Join-Path $ResolvedTarget "rust-core\Cargo.toml"), "--workspace")
} else {
    Write-Warning "'cargo' not found on PATH; install Rust from https://rustup.rs/ then run cargo build --manifest-path `"$ResolvedTarget\rust-core\Cargo.toml`" --workspace"
}

$pyCmd = Get-Command python -ErrorAction SilentlyContinue
if (-not $pyCmd) { $pyCmd = Get-Command python3 -ErrorAction SilentlyContinue }
if ($pyCmd) {
    $bridgeDir = Join-Path $ResolvedTarget "python-bridge"
    $prevPref = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    & $pyCmd.Source -m pip install -e $bridgeDir 2>&1 | Out-Null
    $pipRc = $LASTEXITCODE
    $ErrorActionPreference = $prevPref
    if ($pipRc -eq 0) {
        Write-Host "Installed Python bridge CLI (artcraft-rea)."
    } else {
        Write-Host "Using zero-dependency PYTHONPATH mode: `$env:PYTHONPATH = `"$bridgeDir\src`"; python -m artcraft_rea --help"
    }
}

Write-Host "ArtCraft-REA installed cleanly at: $ResolvedTarget (agent=$Agent)"
Write-Host "Skill playbook: $(Join-Path $ResolvedTarget 'SKILL.md')"
