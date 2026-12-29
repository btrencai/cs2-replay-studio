[CmdletBinding()]
param(
    [switch]$Dev,
    [switch]$TestOnly,
    [switch]$Online,
    [string]$Demo
)
$ErrorActionPreference = 'Stop'
# Run the build with local toolchains when present. Do not modify system PATH.
$original = @{}
Get-ChildItem Env: | ForEach-Object { $original[$_.Name] = $_.Value }
Push-Location -LiteralPath $PSScriptRoot

function Invoke-ProjectTool {
    param([string]$Tool, [string[]]$Arguments)
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "Failed ($LASTEXITCODE) $Tool $Arguments"
    }
}

try {
    $work = Join-Path $PSScriptRoot '.work'
    $env:CARGO_TARGET_DIR = "$work\target"
    if (Test-Path -LiteralPath "$work\rust-local\bin\rustc.exe") {
        $env:Path = "$work\rust-local\bin;$env:Path"
        $env:RUSTUP_HOME = "$work\rustup"
        $env:CARGO_HOME = "$work\fast"
        if (!$Online -and (Test-Path -LiteralPath "$work\fast\registry\cache")) {
            $env:CARGO_NET_OFFLINE = 'true'
        }
    }
    if (Test-Path -LiteralPath "$work\bun\package\bin\bun.exe") {
        $env:BUN_INSTALL = "$work\bun"
        $env:BUN_INSTALL_CACHE_DIR = "$work\bun-cache"
        $env:Path = "$work\bun\package\bin;$env:Path"
    }
    $vc = "$work\win-build\VC\Tools\MSVC\14.44.35207"
    $sdk = "$work\win-build\sdk"
    $headers = "$sdk\c\Include\10.0.26100.0"
    if (Test-Path -LiteralPath "$vc\bin\Hostx64\x64\link.exe") {
        $env:Path = "$vc\bin\Hostx64\x64;$sdk\c\bin\10.0.26100.0\x64;$env:Path"
        $env:LIB = "$vc\lib\x64;$sdk\lib\c\um\x64;$sdk\lib\c\ucrt\x64"
        $env:INCLUDE = "$vc\include;$headers\ucrt;$headers\um;$headers\shared;$headers\winrt"
        $env:VCToolsInstallDir = "$vc\"
        $env:WindowsSdkDir = "$sdk\c\"
        $env:WindowsSDKVersion = "10.0.26100.0\"
    }
    foreach ($tool in 'bun','rustc','cargo') {
        if (!(Get-Command $tool -ErrorAction SilentlyContinue)) {
            throw "Missing $tool. See README.md for the Windows build requirements."
        }
    }
    Invoke-ProjectTool bun @('install', '--frozen-lockfile')
    Invoke-ProjectTool bun @('run', 'check')
    Invoke-ProjectTool bun @('run', 'test')
    if ($Dev) {
        Invoke-ProjectTool bun @('tauri','dev')
        return
    }
    # Tests compile the same Tauri context as the packaged app.
    if ($TestOnly) {
        Invoke-ProjectTool bun @('run','build')
    } else {
        Invoke-ProjectTool bun @('tauri','build','--bundles','nsis')
    }
    if ($Demo) {
        $env:REPLAY_STUDIO_DEMO = (Resolve-Path -LiteralPath $Demo).Path
    }
    $tests = @('test','--release','--locked','--workspace','--manifest-path','src-tauri/Cargo.toml')
    Invoke-ProjectTool cargo $tests
    if ($Demo) {
        # Only run the real-demo Tauri tests driven by REPLAY_STUDIO_DEMO. Passing
        # workspace --include-ignored would also trigger replay-core comparisons
        # that require separate baseline env vars (EXPECTED / GO_EXPORT).
        Invoke-ProjectTool cargo @('test','--release','--locked','-p','replay-studio','--bin','replay-studio','--manifest-path','src-tauri/Cargo.toml','--','--ignored')
    }
    if ($TestOnly) { return }
    $nsisDir = "$env:CARGO_TARGET_DIR\release\bundle\nsis"
    $setup = Get-ChildItem -LiteralPath $nsisDir -Filter '*-setup.exe' -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if (!$setup) { throw "NSIS installer was not produced under $nsisDir" }
    $output = Join-Path $PSScriptRoot 'CS2ReplayStudio-Setup.exe'
    Copy-Item -LiteralPath $setup.FullName -Destination $output -Force
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $output).Hash.ToLower()
    [System.IO.File]::WriteAllText(
        (Join-Path $PSScriptRoot 'SHA256SUMS.txt'),
        "$hash  CS2ReplayStudio-Setup.exe`n",
        [System.Text.UTF8Encoding]::new($false)
    )
    Write-Host "Built installer $output"
} finally {
    Pop-Location
    foreach ($item in (Get-ChildItem Env:)) {
        if (!$original.ContainsKey($item.Name)) {
            [Environment]::SetEnvironmentVariable($item.Name, $null, 'Process')
        }
    }
    foreach ($key in $original.Keys) {
        if ($original[$key] -cne [Environment]::GetEnvironmentVariable($key, 'Process')) {
            [Environment]::SetEnvironmentVariable($key, $original[$key], 'Process')
        }
    }
}
