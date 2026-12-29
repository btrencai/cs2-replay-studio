<#
.SYNOPSIS
Release PR planner for Conventional-Commits + Release PR flow (Plan B).

On push to main:
  - If main's package.json version is already higher than every existing stable
    tag (and its tag does not exist), mode = "release": a Release PR was just
    merged (or version was manually bumped); build, test and publish that version.
  - Otherwise inspect commits since the latest stable tag:
      * Releasable commits (feat / fix / perf / BREAKING CHANGE) exist:
        mode = "pr": compute next version from last tag, update the four version
        files and CHANGELOG.md, push bot branch autorelease/main and open/update
        one Release PR. Normal pushes never publish a release directly.
      * Only non-releasable commits (docs / ci / chore / refactor / test):
        mode = "noop": do nothing.

-DryRun runs only local computation + file edits (no branch switch, commit,
push or GitHub API calls) so it can be tested against temporary git repositories.
#>
[CmdletBinding()]
param(
    [ValidateSet('auto', 'patch', 'minor', 'major')]
    [string]$Bump = 'auto',
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

function Write-PlanOutputs([hashtable]$Values) {
    if ($DryRun -or [string]::IsNullOrWhiteSpace($env:GITHUB_OUTPUT)) { return }
    $lines = ($Values.GetEnumerator() | ForEach-Object { "$($_.Key)=$($_.Value)`n" }) -join ''
    [System.IO.File]::AppendAllText($env:GITHUB_OUTPUT, $lines, [System.Text.UTF8Encoding]::new($false))
}

function Set-VersionInFile([string]$Path, [string]$Pattern, [string]$Replacement) {
    $text = Get-Content -LiteralPath $Path -Raw
    if ([regex]::Matches($text, $Pattern).Count -eq 0) {
        throw "Version pattern not found in $Path"
    }
    $newText = [System.Text.RegularExpressions.Regex]::new($Pattern).Replace($text, $Replacement, 1)
    [System.IO.File]::WriteAllText((Resolve-Path -LiteralPath $Path).Path, $newText, [System.Text.UTF8Encoding]::new($false))
}

function Set-AllVersions([string]$Version) {
    Set-VersionInFile 'package.json' '("version"\s*:\s*")[^"]+(")' "`${1}$Version`${2}"
    Set-VersionInFile 'src-tauri/tauri.conf.json' '("version"\s*:\s*")[^"]+(")' "`${1}$Version`${2}"
    Set-VersionInFile 'src-tauri/Cargo.toml' '(?m)^version = "[^"]+"' "version = `"$Version`""
    Set-VersionInFile 'src-tauri/Cargo.lock' '(?m)(name = "replay-studio"\r?\nversion = ")[^"]+(")' "`${1}$Version`${2}"
}

function Update-ChangelogSection([string]$Version, [string]$SectionBody) {
    $path = 'CHANGELOG.md'
    $title = "# Changelog`n`n"
    $sectionBlock = $sectionBody.TrimEnd() + "`n`n"
    if (-not (Test-Path -LiteralPath $path)) {
        [System.IO.File]::WriteAllText((Join-Path (Get-Location) $path), $title + $sectionBlock, [System.Text.UTF8Encoding]::new($false))
        return
    }
    $content = (Get-Content -LiteralPath $path -Raw) -replace "`r`n", "`n"
    if ([string]::IsNullOrWhiteSpace($content) -or $content -notmatch '(?m)^# Changelog') {
        $content = $title + $content.TrimStart("`n")
    }
    $escaped = [regex]::Escape($Version)
    $pattern = "(?ms)^## \[$escaped\].*?(?=^## \[|\z)"
    if ([regex]::Matches($content, $pattern).Count -gt 0) {
        # MatchEvaluator avoids $ substitution parsing in replacement content.
        $evaluator = [System.Text.RegularExpressions.MatchEvaluator]{ param($m) $sectionBlock }
        $content = [System.Text.RegularExpressions.Regex]::new($pattern).Replace($content, $evaluator, 1)
    } else {
        $nl = $content.IndexOf("`n")
        $content = $content.Substring(0, $nl + 1) + "`n" + $sectionBlock + $content.Substring($nl + 1).TrimStart("`n")
        if (-not $content.EndsWith("`n")) { $content += "`n" }
    }
    [System.IO.File]::WriteAllText((Resolve-Path -LiteralPath $path).Path, $content, [System.Text.UTF8Encoding]::new($false))
}

if (-not $DryRun) {
    git fetch --tags --force origin 2>&1 | Out-Null
}

# Collect existing stable vX.Y.Z tags and the highest one.
$stableTags = @{}
$maxTag = $null
$lastTagName = $null
foreach ($t in (git tag --list 'v*')) {
    if ($t -match '^v\d+\.\d+\.\d+$') {
        $stableTags[$t] = $true
        $tv = [version]$t.Substring(1)
        if ($null -eq $maxTag -or $tv -gt $maxTag) {
            $maxTag = $tv
            $lastTagName = $t
        }
    }
}

$pkgVersionText = ((Get-Content -LiteralPath 'package.json' -Raw | ConvertFrom-Json).version).ToString()
$pkgVersion = [version]$pkgVersionText
$currentTagName = "v$pkgVersionText"

# Case 1: Release PR merged (version on main exceeds last tag and tag not created yet).
if (-not $stableTags.ContainsKey($currentTagName) -and ($null -eq $maxTag -or $pkgVersion -gt $maxTag)) {
    $sha = (git rev-parse HEAD).Trim()
    Write-Output "Mode=release: main version $pkgVersion has no tag yet (last tag: $lastTagName)."
    Write-PlanOutputs @{ mode = 'release'; version = $pkgVersionText; tag = $currentTagName; sha = $sha }
    return
}

# Case 2: Decide whether commits since last release warrant a Release PR update.
$lastTagSha = if ($lastTagName) { (git rev-parse "$lastTagName^{commit}").Trim() } else { $null }
$range = if ($lastTagSha) { "$lastTagSha..HEAD" } else { 'HEAD' }
$subjects = @(git log $range --format=%s | Where-Object { $_ -and $_ -notlike 'chore(release):*' })
$bodies = (git log $range --format=%B) -join "`n"

$breakingSubjects = @($subjects | Where-Object { $_ -match '^[A-Za-z]+(\([^)]*\))?!:' })
$featSubjects = @($subjects | Where-Object { $_ -match '^feat(\([^)]*\))?:' })
$fixSubjects = @($subjects | Where-Object { $_ -match '^(fix|perf)(\([^)]*\))?:' })
$hasBreaking = ($breakingSubjects.Count -gt 0) -or ($bodies -match 'BREAKING CHANGE')
$manualBump = ($Bump -ne 'auto')
$hasReleasable = $hasBreaking -or ($featSubjects.Count -gt 0) -or ($fixSubjects.Count -gt 0) -or $manualBump

if (-not $hasReleasable) {
    Write-Output "Mode=noop: no releasable Conventional Commits since $lastTagName ($($subjects.Count) non-release commits)."
    Write-PlanOutputs @{ mode = 'noop' }
    return
}

$bumpKind = if ($manualBump) { $Bump } elseif ($hasBreaking) { 'major' } elseif ($featSubjects.Count -gt 0) { 'minor' } else { 'patch' }
if ($null -ne $maxTag) {
    $base = $maxTag
} else {
    $base = [version]'0.0.0'
}
$cand = switch ($bumpKind) {
    'major' { [version]::new($base.Major + 1, 0, 0) }
    'minor' { [version]::new($base.Major, $base.Minor + 1, 0) }
    default { [version]::new($base.Major, $base.Minor, $base.Build + 1) }
}
while (($null -ne $maxTag -and $cand -le $maxTag) -or $stableTags.ContainsKey("v$($cand.ToString())")) {
    $cand = [version]::new($cand.Major, $cand.Minor, $cand.Build + 1)
}
$version = $cand.ToString()
$tag = "v$version"

if (-not $DryRun) {
    git config user.name 'github-actions[bot]'
    git config user.email '41898282+github-actions[bot]@users.noreply.github.com'
    # Reset bot branch from current main HEAD so re-running updates the same PR cleanly.
    git checkout -B autorelease/main HEAD
    if ($LASTEXITCODE -ne 0) { throw 'failed to create release branch' }
}

Set-AllVersions $version

$date = [DateTime]::UtcNow.ToString('yyyy-MM-dd')
$notesLines = [System.Collections.Generic.List[string]]::new()
$notesLines.Add("## [$version] - $date")
if ($hasBreaking) {
    $notesLines.Add('')
    $notesLines.Add('### 破坏性变更')
    $notesLines.Add('')
    foreach ($s in $breakingSubjects) { $notesLines.Add("- $s") }
}
if ($featSubjects.Count -gt 0) {
    $notesLines.Add('')
    $notesLines.Add('### 新功能')
    $notesLines.Add('')
    foreach ($s in $featSubjects) { $notesLines.Add("- $s") }
}
if ($fixSubjects.Count -gt 0) {
    $notesLines.Add('')
    $notesLines.Add('### 修复与优化')
    $notesLines.Add('')
    foreach ($s in $fixSubjects) { $notesLines.Add("- $s") }
}
if (-not $hasBreaking -and $featSubjects.Count -eq 0 -and $fixSubjects.Count -eq 0) {
    $notesLines.Add('')
    $notesLines.Add('- 维护性更新与版本整理')
}
Update-ChangelogSection $version ($notesLines -join "`n")

Write-Output "Mode=pr: prepared Release PR candidate $tag (bump=$bumpKind, base=$base)."

if (-not $DryRun) {
    git add -- package.json src-tauri/tauri.conf.json src-tauri/Cargo.toml src-tauri/Cargo.lock CHANGELOG.md
    git commit -m "chore(release): prepare $tag"
    if ($LASTEXITCODE -ne 0) { throw 'release PR commit failed' }
    git push --force-with-lease origin autorelease/main
    if ($LASTEXITCODE -ne 0) { throw 'push autorelease/main failed' }

    $repo = $env:GITHUB_REPOSITORY
    if ([string]::IsNullOrWhiteSpace($repo)) { $repo = (gh repo view --json nameWithOwner --jq '.nameWithOwner').Trim() }
    $prBody = @"
## 自动生成的版本发布 PR

本 PR 由 Release PR 工作流维护，合并即触发**一次完整测试 + NSIS 安装包构建 + 正式版 Release 发布**。
日常推送代码到 ``main`` 只会更新本 PR，不会直接发版。

- 目标版本：``$tag``（递增类型：``$bumpKind``）
- 修改内容：同步四处版本号并更新 ``CHANGELOG.md``

> 如果暂时不想发布，保持本 PR 打开即可（后续新的 feat/fix 提交会自动合并进来并刷新版本号）；也可直接关闭本 PR。
"@
    $existing = (gh pr list --repo $repo --base main --head autorelease/main --state open --json number --jq '.[0].number' 2>&1).ToString().Trim()
    if ($existing -match '^\d+$') {
        gh pr edit $existing --repo $repo --title "chore(release): $tag" --body $prBody
        if ($LASTEXITCODE -ne 0) { throw 'gh pr edit failed' }
        Write-Output "Updated Release PR #$existing for $tag"
    } else {
        gh pr create --repo $repo --base main --head autorelease/main --title "chore(release): $tag" --body $prBody
        if ($LASTEXITCODE -ne 0) { throw 'gh pr create failed' }
        Write-Output "Created Release PR for $tag"
    }

    # PRs opened by GITHUB_TOKEN do not auto-trigger pull_request workflows; dispatch CI explicitly.
    gh workflow run ci.yml --repo $repo --ref autorelease/main
    if ($LASTEXITCODE -ne 0) { throw 'dispatch ci.yml for Release PR failed' }

    # First-time bot PR runs may sit at action_required; best-effort approve them
    # (non-fatal: the workflow_dispatch CI run above also checks this commit).
    Start-Sleep -Seconds 4
    try {
        $pendingRuns = (gh api "repos/$repo/actions/runs?event=pull_request&per_page=10" --jq ".workflow_runs[] | select(.head_branch==\"autorelease/main\" and .conclusion==\"action_required\") | .id" 2>$null) -split "`n"
        foreach ($rid in $pendingRuns) {
            if ($rid -match '^\d+$') {
                gh api -X POST "repos/$repo/actions/runs/$rid/approve" 2>&1 | Out-Null
                Write-Output "Auto-approved action_required CI run $rid"
            }
        }
    } catch {
        Write-Output "Auto-approve skipped (workflow_dispatch CI still runs): $($_.Exception.Message)"
    }

    Write-PlanOutputs @{ mode = 'pr'; version = $version; tag = $tag }
}
