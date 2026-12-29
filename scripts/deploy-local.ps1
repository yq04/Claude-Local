# [INPUT]: 已编译的本地版宿主、构建后的 UI、固定浏览器引擎与受控 quota resource manifest。
# [OUTPUT]: 独立安装目录、扩展目录外隔离回滚备份/逐文件哈希校验、退役扩展与历史残留清扫及专属桌面快捷方式；不写入用户身份数据或配置 statusLine。
# [POS]: Windows 本地部署入口；拒绝运行中的本地宿主，不结束 Claude，不调用官方安装/更新器，绝不向 browser-runtime\quota-bridge\ 写入 .backup-* 文件。
# [PROTOCOL]: 变更时更新此头部，然后检查 CLAUDE.md
param([string]$InstallDirectory = (Join-Path $env:LOCALAPPDATA 'Programs\Claude-Local'))
$ErrorActionPreference = 'Stop'

function Get-Sha256Hex {
    param([Parameter(Mandatory)][string]$LiteralPath)
    $sha = [System.Security.Cryptography.SHA256]::Create()
    $stream = [IO.File]::Open($LiteralPath, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    try {
        return ([BitConverter]::ToString($sha.ComputeHash($stream))).Replace('-', '')
    } finally {
        $stream.Dispose()
        $sha.Dispose()
    }
}

function Sync-QuotaRuntimeResources {
    param(
        [Parameter(Mandatory)][string]$ProjectRoot,
        [Parameter(Mandatory)][string]$InstallRoot,
        [Parameter(Mandatory)][string]$ManifestPath
    )
    $projectRootFull = [IO.Path]::GetFullPath($ProjectRoot)
    $installRootFull = [IO.Path]::GetFullPath($InstallRoot)
    $manifestRaw = (Get-Content -LiteralPath $ManifestPath -Raw -Encoding UTF8).TrimStart([char]0xFEFF)
    if ($PSVersionTable.PSVersion.Major -ge 7) {
        $resourceManifest = $manifestRaw | ConvertFrom-Json -AsHashtable
    } else {
        Add-Type -AssemblyName System.Web.Extensions -ErrorAction Stop
        $serializer = New-Object System.Web.Script.Serialization.JavaScriptSerializer
        $resourceManifest = $serializer.DeserializeObject($manifestRaw)
    }
    $quotaBridgeDir = [IO.Path]::GetFullPath((Join-Path $installRootFull 'browser-runtime\quota-bridge'))
    $quotaBridgePrefix = $quotaBridgeDir + [IO.Path]::DirectorySeparatorChar
    $backupStamp = Get-Date -Format 'yyyyMMdd-HHmmss-fff'
    $resourceBackupRoot = [IO.Path]::GetFullPath((Join-Path $installRootFull (Join-Path '.deploy-backups' $backupStamp)))
    $resourceBackupPrefix = $resourceBackupRoot + [IO.Path]::DirectorySeparatorChar
    $manifestDestinations = [Collections.Generic.HashSet[string]]::new([StringComparer]::OrdinalIgnoreCase)
    $resourceBackups = [Collections.Generic.List[object]]::new()
    try {
        foreach ($mapping in ($resourceManifest.resources.GetEnumerator() | Sort-Object Key)) {
            $sourceRelative = $mapping.Key -replace '^\.\./', ''
            $targetRelative = ($mapping.Value -replace '/', '\').TrimStart('\')
            $source = [IO.Path]::GetFullPath((Join-Path $projectRootFull $sourceRelative))
            $destination = [IO.Path]::GetFullPath((Join-Path $installRootFull $targetRelative))
            if (-not $source.StartsWith($projectRootFull + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or
                -not $destination.StartsWith($installRootFull + [IO.Path]::DirectorySeparatorChar, [StringComparison]::OrdinalIgnoreCase) -or
                -not (Test-Path -LiteralPath $source -PathType Leaf)) { throw 'Quota resource manifest contains an invalid or missing file.' }
            $null = $manifestDestinations.Add($destination)
            $parent = Split-Path -Parent $destination
            New-Item -ItemType Directory -Path $parent -Force | Out-Null
            $backup = $null
            if (Test-Path -LiteralPath $destination -PathType Leaf) {
                $backup = [IO.Path]::GetFullPath((Join-Path $resourceBackupRoot $targetRelative))
                if (-not $backup.StartsWith($resourceBackupPrefix, [StringComparison]::OrdinalIgnoreCase) -or
                    $backup.StartsWith($quotaBridgePrefix, [StringComparison]::OrdinalIgnoreCase)) {
                    throw 'Isolated resource backup path escaped safe boundary.'
                }
                $backupParent = Split-Path -Parent $backup
                New-Item -ItemType Directory -Path $backupParent -Force | Out-Null
                Copy-Item -LiteralPath $destination -Destination $backup -Force
            }
            $resourceBackups.Add([pscustomobject]@{ Destination = $destination; Backup = $backup })
            Copy-Item -LiteralPath $source -Destination $destination -Force
            if ((Get-Sha256Hex -LiteralPath $source) -ne (Get-Sha256Hex -LiteralPath $destination)) {
                throw 'Quota resource hash mismatch.'
            }
        }
    } catch {
        foreach ($item in $resourceBackups) {
            if ($item.Backup) { Copy-Item -LiteralPath $item.Backup -Destination $item.Destination -Force }
            elseif (Test-Path -LiteralPath $item.Destination -PathType Leaf) { Remove-Item -LiteralPath $item.Destination -Force }
        }
        throw
    }
    # All manifest resources are copied and hash-verified; now prune retired workers (background.js / background.v2.js) and historical *.backup-* inside quota-bridge.
    if (Test-Path -LiteralPath $quotaBridgeDir -PathType Container) {
        foreach ($retiredName in @('background.js', 'background.v2.js')) {
            $retiredWorker = [IO.Path]::GetFullPath((Join-Path $quotaBridgeDir $retiredName))
            if ((Test-Path -LiteralPath $retiredWorker -PathType Leaf) -and -not $manifestDestinations.Contains($retiredWorker)) {
                $retiredBackup = [IO.Path]::GetFullPath((Join-Path $resourceBackupRoot (Join-Path 'browser-runtime\quota-bridge' $retiredName)))
                New-Item -ItemType Directory -Path (Split-Path -Parent $retiredBackup) -Force | Out-Null
                Copy-Item -LiteralPath $retiredWorker -Destination $retiredBackup -Force
                Remove-Item -LiteralPath $retiredWorker -Force
            }
        }
        foreach ($staleBackup in @(Get-ChildItem -LiteralPath $quotaBridgeDir -File -Force | Where-Object { $_.Name -like '*.backup-*' })) {
            if (-not $manifestDestinations.Contains($staleBackup.FullName)) {
                Remove-Item -LiteralPath $staleBackup.FullName -Force
            }
        }
    }
}

if ($MyInvocation.InvocationName -ne '.') {
    $projectRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
    $installRoot = [IO.Path]::GetFullPath($InstallDirectory)
    if (-not [IO.Path]::IsPathRooted($InstallDirectory) -or $installRoot -eq [IO.Path]::GetPathRoot($installRoot)) {
        throw 'Use a dedicated absolute installation directory.'
    }
    $binary = Join-Path $projectRoot 'src-tauri\target\release\claude-local.exe'
    $engine = Join-Path $projectRoot 'browser-runtime\WindowsBrowser'
    foreach ($required in @($binary, (Join-Path $engine 'chrome.exe'), (Join-Path $projectRoot 'dist\browser.html'))) {
        if (-not (Test-Path -LiteralPath $required -PathType Leaf)) { throw "Build resource missing: $required" }
    }
    if (Get-Process -Name 'claude-local' -ErrorAction SilentlyContinue) { throw 'Quit Claude-Local before deploying.' }
    if (Test-Path -LiteralPath $installRoot) {
        if ((Get-Item -LiteralPath $installRoot).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Linked install directory refused.' }
        if (Get-ChildItem -LiteralPath $installRoot -Recurse -Force | Where-Object { $_.Attributes -band [IO.FileAttributes]::ReparsePoint }) { throw 'Linked install contents refused.' }
        $installed = Join-Path $installRoot 'claude-local.exe'
        if (Test-Path -LiteralPath $installed) {
            $hostBackupDir = Join-Path $installRoot '.deploy-backups\host'
            New-Item -ItemType Directory -Path $hostBackupDir -Force | Out-Null
            Copy-Item -LiteralPath $installed -Destination (Join-Path $hostBackupDir ('claude-local.exe.backup-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))) -Force
            Get-ChildItem -LiteralPath $hostBackupDir -Filter 'claude-local.exe.backup-*' -File -ErrorAction SilentlyContinue |
                Sort-Object LastWriteTime -Descending | Select-Object -Skip 3 | Remove-Item -Force -ErrorAction SilentlyContinue
        }
    } else { New-Item -ItemType Directory -Path $installRoot | Out-Null }
    foreach ($folder in @('browser-runtime', 'browser-runtime\icons', 'browser-ui', 'licenses', 'scripts')) {
        New-Item -ItemType Directory -Path (Join-Path $installRoot $folder) -Force | Out-Null
    }
    Copy-Item -LiteralPath $engine -Destination (Join-Path $installRoot 'browser-runtime') -Recurse -Force
    Get-ChildItem -LiteralPath (Join-Path $projectRoot 'dist') | Copy-Item -Destination (Join-Path $installRoot 'browser-ui') -Recurse -Force
    Copy-Item -LiteralPath (Join-Path $projectRoot 'browser-runtime\version.txt') -Destination (Join-Path $installRoot 'browser-runtime\version.txt') -Force
    Copy-Item -LiteralPath (Join-Path $projectRoot 'browser-runtime\icons\browser.ico') -Destination (Join-Path $installRoot 'browser-runtime\icons\browser.ico') -Force
    Copy-Item -LiteralPath (Join-Path $projectRoot 'browser-runtime\LICENSE.fingerprint-chromium') -Destination (Join-Path $installRoot 'browser-runtime\LICENSE.fingerprint-chromium') -Force
    Copy-Item -LiteralPath (Join-Path $projectRoot 'assets\ai-icons\LICENSE.lobehub.txt') -Destination (Join-Path $installRoot 'licenses\LICENSE.lobehub.txt') -Force
    Copy-Item -LiteralPath (Join-Path $projectRoot 'src-tauri\windows\LICENSE.unicode.txt') -Destination (Join-Path $installRoot 'licenses\LICENSE.unicode.txt') -Force
    Copy-Item -LiteralPath $binary -Destination (Join-Path $installRoot 'claude-local.exe') -Force
    Sync-QuotaRuntimeResources -ProjectRoot $projectRoot -InstallRoot $installRoot -ManifestPath (Join-Path $PSScriptRoot 'runtime-resources.json')
    $sourceHash = Get-Sha256Hex -LiteralPath $binary
    if ((Get-Sha256Hex -LiteralPath (Join-Path $installRoot 'claude-local.exe')) -ne $sourceHash) { throw 'Installed binary hash mismatch.' }
    # Post-verification cleanup: remove superseded dist/ (moved to browser-ui/) and legacy root/scripts .backup-* clutter
    $legacyDistDir = Join-Path $installRoot 'dist'
    if (Test-Path -LiteralPath $legacyDistDir -PathType Container) { Remove-Item -LiteralPath $legacyDistDir -Recurse -Force -ErrorAction SilentlyContinue }
    Get-ChildItem -LiteralPath $installRoot -Filter 'claude-local.exe.backup-*' -File -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    Get-ChildItem -LiteralPath (Join-Path $installRoot 'scripts') -Filter '*.backup-*' -File -ErrorAction SilentlyContinue | Remove-Item -Force -ErrorAction SilentlyContinue
    Get-ChildItem -LiteralPath (Join-Path $installRoot '.deploy-backups') -Directory -ErrorAction SilentlyContinue |
        Where-Object { $_.Name -ne 'host' } | Sort-Object LastWriteTime -Descending | Select-Object -Skip 3 | Remove-Item -Recurse -Force -ErrorAction SilentlyContinue
    $desktop = [Environment]::GetFolderPath('Desktop')
    $shortcutShell = New-Object -ComObject WScript.Shell
    foreach ($entry in @(
        @('Claude-Local', '', (Join-Path $installRoot 'claude-local.exe')),
        @('Claude-Local Browser', '--browser', (Join-Path $installRoot 'browser-runtime\icons\browser.ico'))
    )) {
        $shortcut = $shortcutShell.CreateShortcut((Join-Path $desktop ($entry[0] + '.lnk')))
        $shortcut.TargetPath = Join-Path $installRoot 'claude-local.exe'
        $shortcut.Arguments = $entry[1]
        $shortcut.WorkingDirectory = $installRoot
        $shortcut.IconLocation = "$($entry[2]),0"
        $shortcut.Description = 'Independent local Claude-Local edition'
        $shortcut.Save()
    }
    Write-Output "Claude-Local deployed: $installRoot"
    Write-Output "SHA256: $sourceHash"
}
