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
    if (Test-Path -LiteralPath "$work\go\bin\go.exe") {
        $env:GOROOT = "$work\go"
        $env:GOPATH = "$work\gopath"
        $env:GOCACHE = "$work\gocache"
        $env:GOENV = 'off'
        $env:GOTOOLCHAIN = 'local'
        $env:GOTELEMETRY = 'off'
        $env:Path = "$env:GOROOT\bin;$env:Path"
        if (!$Online -and (Test-Path -LiteralPath "$env:GOPATH\pkg\mod\cache")) {
            $env:GOPROXY = 'off'
        }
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
    foreach ($tool in 'bun','go','rustc','cargo') {
        if (!(Get-Command $tool -ErrorAction SilentlyContinue)) {
            throw "Missing $tool. See README.md for the Windows build requirements."
        }
    }
    Invoke-ProjectTool bun @('install', '--frozen-lockfile')
    Invoke-ProjectTool bun @('run', 'check')
    Invoke-ProjectTool bun @('run', 'test')
    Invoke-ProjectTool go @('test', './codec', './internal/...')
    New-Item -Path 'src-tauri/binaries' -ItemType Directory -Force | Out-Null
    Invoke-ProjectTool go @('build', '-buildvcs=false', '-trimpath', '-ldflags', '-s -w', '-o', 'src-tauri/binaries/source2.exe', './codec')
    if ($Dev) {
        Invoke-ProjectTool bun @('tauri','dev')
        return
    }
    # Tests compile the same Tauri context as the packaged app.
    if ($TestOnly) {
        Invoke-ProjectTool bun @('run','build')
    } else {
        Invoke-ProjectTool bun @('tauri','build','--no-bundle')
    }
    $tests = @('test','--release','--locked','--manifest-path','src-tauri/Cargo.toml')
    if ($Demo) {
        $env:REPLAY_STUDIO_DEMO = (Resolve-Path -LiteralPath $Demo).Path
        $tests += @('--','--include-ignored')
    }
    Invoke-ProjectTool cargo $tests
    if ($TestOnly) { return }
    $output = Join-Path $PSScriptRoot '回放换肤桌面版.exe'
    Copy-Item -LiteralPath "$env:CARGO_TARGET_DIR\release\replay-studio.exe" -Destination $output -Force
    Write-Host "Built $output"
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
