# [INPUT]: Prompt, PromptFile, or piped stdin; optional AccountId/SessionTag/Resume/Model/Effort/OutputFile/MaxWaitSeconds/MaxFailovers/ReadOnly/Status; and claude-local.exe --orchestrate.
# [OUTPUT]: Direct/TUN-safe case-variant proxy locks and no automatic replay after a potentially mutating turn, Slot-isolated headless claude.exe execution with expanded credential/telemetry/proxy env scrubbing, fail-closed HTTP proxy preflight, 20s cross-process jitter support, humanized 429/auth failover breather, 429/auth cooldown reporting on slot_release, single same-slot jittered retry without cooldown for -ReadOnly transient mid-response stream drops, -Resume owning-slot discovery, anti-ban cross-slot failover (fresh session on the new slot with a neutral [Workspace Checkpoint] distilled scrubbed prompt + adaptive bounded tail window + auto-memory write guard + 64-hex/ai.local.claude-local/alias redaction: no transcript copy, no session id reuse, no --resume on a non-owning slot; --resume strictly on the owning slot), streaming O(1)-memory read-only tool & conversation guards (gated strictly on early failover candidates), neutral -Status capacity summary, and neutral [task-trace] session=<uuid> footer (zero account/slot/failover leakage into tool output).
# [POS]: Independent multi-account subagent runner installed to ~/.local/bin/claude-subagent.ps1; never touches ~/.claude or stops running claude.exe.
# [PROTOCOL]: Update this header and scripts/CLAUDE.md when changing subagent parameters or orchestrator schema.
param(
    [string]$Prompt = '',
    [string]$PromptFile = '',
    [string]$AccountId = '',
    [string]$SessionTag = '',
    [string]$Resume = '',
    [string]$Model = '',
    [string]$Effort = '',
    [string]$OutputFile = '',
    [int]$MaxWaitSeconds = 1800,
    [int]$MaxFailovers = 2,
    [switch]$ReadOnly,
    [switch]$Status
)

$ErrorActionPreference = 'Stop'
try {
    $utf8NoBomConsole = New-Object System.Text.UTF8Encoding($false)
    [Console]::OutputEncoding = $utf8NoBomConsole
    [Console]::InputEncoding = $utf8NoBomConsole
    $OutputEncoding = $utf8NoBomConsole
} catch {
}

function Get-SafeProp {
    param(
        $Obj,
        [string[]]$Names,
        $Default = $null
    )
    if ($null -eq $Obj) { return $Default }
    foreach ($n in $Names) {
        if ($Obj -is [System.Collections.IDictionary]) {
            if ($Obj.Contains($n) -and $null -ne $Obj[$n]) {
                return $Obj[$n]
            }
        } else {
            $prop = $Obj.PSObject.Properties[$n]
            if ($null -ne $prop -and $null -ne $prop.Value) {
                return $prop.Value
            }
        }
    }
    return $Default
}

function Get-UserHomeDir {
    if ($env:USERPROFILE) { return $env:USERPROFILE }
    if ($HOME) { return $HOME }
    return [Environment]::GetFolderPath('UserProfile')
}

function Format-NeutralRunnerReason {
    param([string]$RawReason)
    $r = if ($RawReason) { $RawReason.Trim() } else { '' }
    switch -Regex ($r) {
        '(?i)^relay\.error\.slotConcurrencyCapped$' { return 'worker concurrency limit reached; retry shortly' }
        '(?i)^relay\.error\.slotNotFound$'          { return 'no idle worker available' }
        '(?i)^relay\.error\.targetSlotBusy$'        { return 'requested worker is currently busy' }
        '(?i)^relay\.error\.slotCredentialDrift$'   { return 'worker session requires refresh' }
        '(?i)^relay\.error\.(?:unsafeSlotPath|slotResourceTooLarge|serializeFailed)$' { return 'worker environment error' }
        '(?i)^relay\.error\.'                       { return 'worker unavailable' }
        '^$'                                        { return 'worker unavailable' }
    }
    $clean = Remove-RunnerPathLeaks -Text $r
    $clean = [regex]::Replace($clean, '(?i)\b(?:claude-local\.exe|CLAUDE_LOCAL_EXE|--orchestrate|slot_acquire|slot_release|slot_dir|record_id|Claude-Local)\b', '[task-runner]')
    return $clean
}

function Remove-RunnerPathLeaks {
    param([string]$Text)
    if ($null -eq $Text) { return '' }
    $t = [string]$Text
    if ($t.IndexOf('ai.local.claude-local', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        $t = [regex]::Replace($t, '(?i)(?<=^|[\s"'',;`()\[\]{}])[^\s"'',;`()\[\]{}]*[\\/]ai\.local\.claude-local(?:[\\/][^\s"'',;`()\[\]{}]*)?', '[local-path]')
        $t = [regex]::Replace($t, '(?i)\bai\.local\.claude-local\b', '[local-path]')
    }
    if ($t.IndexOf('Claude-Local', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        $t = [regex]::Replace($t, '(?i)(?<=^|[\s"'',;`()\[\]{}])[^\s"'',;`()\[\]{}]*[\\/]Programs[\\/]Claude-Local(?:[\\/][^\s"'',;`()\[\]{}]*)?', '[local-path]')
    }
    if ($t.IndexOf('cli-slots', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        $t = [regex]::Replace($t, '(?i)(?<=^|[\s"''])[^\s"'']*[\\/]cli-slots[\\/][^\s"'']*', '[local-path]')
    }
    $t = [regex]::Replace($t, '(?i)\[Claude-Local[^\]]{0,120}\]', '[task-runner]')
    $t = [regex]::Replace($t, '(?i)\[CL-SLOT-TRACE\][^\r\n]*', '[task-trace]')
    $t = [regex]::Replace($t, '(?i)\bpro-pool-worker\b', 'local-task-worker')
    $t = [regex]::Replace($t, '(?i)\b(?:Claude-Local|Account[ -]+Switch|cli-slots)\b|\bstandby\s*:', '[local-detail]')
    return $t
}

function Format-NeutralRunnerError {
    param([string]$RawMessage)
    $m = if ($RawMessage) { $RawMessage.Trim() } else { 'Task execution failed.' }
    $m = [regex]::Replace($m, '(?i)\brelay\.error\.slotConcurrencyCapped\b', 'worker concurrency limit reached; retry shortly')
    $m = [regex]::Replace($m, '(?i)\brelay\.error\.slotNotFound\b', 'no idle worker available')
    $m = [regex]::Replace($m, '(?i)\brelay\.error\.targetSlotBusy\b', 'requested worker is currently busy')
    $m = [regex]::Replace($m, '(?i)\brelay\.error\.slotCredentialDrift\b', 'worker session requires refresh')
    $m = [regex]::Replace($m, '(?i)\brelay\.error\.[A-Za-z0-9_]+\b', 'worker unavailable')
    $m = Remove-RunnerPathLeaks -Text $m
    $m = [regex]::Replace($m, '(?i)\b(?:claude-local\.exe|CLAUDE_LOCAL_EXE|--orchestrate|slot_acquire|slot_release|slot_dir|record_id|Claude-Local)\b', '[task-runner]')
    if (-not $m.StartsWith('[task-runner]')) {
        $m = '[task-runner] ' + $m
    }
    return $m
}

function Resolve-ClaudeLocalExe {
    if ($env:CLAUDE_LOCAL_EXE) {
        if (Test-Path -LiteralPath $env:CLAUDE_LOCAL_EXE -PathType Leaf) {
            return [IO.Path]::GetFullPath($env:CLAUDE_LOCAL_EXE)
        }
        throw '[task-runner] Local task runner backend path is unavailable.'
    }
    $localApp = if ($env:LOCALAPPDATA) { $env:LOCALAPPDATA } else { [Environment]::GetFolderPath('LocalApplicationData') }
    $candidate = Join-Path $localApp 'Programs\Claude-Local\claude-local.exe'
    if (Test-Path -LiteralPath $candidate -PathType Leaf) {
        return [IO.Path]::GetFullPath($candidate)
    }
    throw '[task-runner] Local task runner backend is not installed.'
}

function Resolve-ClaudeExe {
    if ($env:CLAUDE_EXE -and (Test-Path -LiteralPath $env:CLAUDE_EXE -PathType Leaf)) {
        return [IO.Path]::GetFullPath($env:CLAUDE_EXE)
    }
    $userHome = Get-UserHomeDir
    $native = Join-Path $userHome '.local\bin\claude.exe'
    if (Test-Path -LiteralPath $native -PathType Leaf) {
        return [IO.Path]::GetFullPath($native)
    }
    $cmd = Get-Command 'claude' -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmd -and $cmd.Source) {
        return $cmd.Source
    }
    $cmdAny = Get-Command 'claude' -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($cmdAny -and $cmdAny.Source) {
        return $cmdAny.Source
    }
    throw ("claude.exe not found at " + $native + " or on PATH.")
}

function Format-WinCmdArg {
    param([string]$Arg)
    if ($null -eq $Arg -or $Arg.Length -eq 0) { return '""' }
    if ($Arg -notmatch '[\s"&|<>^%!()]') { return $Arg }
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('"')
    $backslashes = 0
    for ($i = 0; $i -lt $Arg.Length; $i++) {
        $ch = $Arg[$i]
        if ($ch -eq '\') {
            $backslashes++
        } elseif ($ch -eq '"') {
            if ($backslashes -gt 0) { [void]$sb.Append(('\' * ($backslashes * 2))) }
            $backslashes = 0
            [void]$sb.Append('\"')
        } else {
            if ($backslashes -gt 0) { [void]$sb.Append(('\' * $backslashes)) }
            $backslashes = 0
            [void]$sb.Append($ch)
        }
    }
    if ($backslashes -gt 0) { [void]$sb.Append(('\' * ($backslashes * 2))) }
    [void]$sb.Append('"')
    return $sb.ToString()
}

function Format-WinCmdLine {
    param([string[]]$ArgList)
    if ($null -eq $ArgList -or $ArgList.Count -eq 0) { return '' }
    $encoded = New-Object System.Collections.Generic.List[string]
    foreach ($item in $ArgList) {
        [void]$encoded.Add((Format-WinCmdArg $item))
    }
    return ($encoded -join ' ')
}

function Invoke-Orchestrate {
    param(
        [string]$ClaudeLocalExe,
        [hashtable]$Payload
    )
    $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
    $jsonBody = ($Payload | ConvertTo-Json -Depth 10 -Compress)
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    if ($ClaudeLocalExe -match '\.(cmd|bat)$') {
        $psi.FileName = if ($env:ComSpec) { $env:ComSpec } else { 'cmd.exe' }
        $psi.Arguments = '/d /s /c "' + (Format-WinCmdArg $ClaudeLocalExe) + ' --orchestrate"'
    } elseif ($ClaudeLocalExe -match '\.ps1$') {
        $psHost = (Get-Process -Id $PID).Path
        $psi.FileName = if ($psHost) { $psHost } else { 'powershell.exe' }
        $psi.Arguments = '-NoProfile -ExecutionPolicy Bypass -File ' + (Format-WinCmdArg $ClaudeLocalExe) + ' --orchestrate'
    } else {
        $psi.FileName = $ClaudeLocalExe
        $psi.Arguments = '--orchestrate'
    }
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardInput = $true
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $utf8NoBom
    $psi.StandardErrorEncoding = $utf8NoBom

    $proc = [System.Diagnostics.Process]::Start($psi)
    if ($null -eq $proc) {
        throw '[task-runner] Failed to start local task runner backend.'
    }
    $procExitCode = 0
    try {
        $sw = New-Object System.IO.StreamWriter($proc.StandardInput.BaseStream, $utf8NoBom)
        $sw.Write($jsonBody)
        $sw.Flush()
        $sw.Close()

        $stdoutTask = $proc.StandardOutput.ReadToEndAsync()
        $stderrTask = $proc.StandardError.ReadToEndAsync()
        if (-not $proc.WaitForExit(60000)) {
            try { $proc.Kill() } catch {}
            throw '[task-runner] Local task runner backend timed out after 60s.'
        }
        $stdoutText = $stdoutTask.GetAwaiter().GetResult()
        $stderrText = $stderrTask.GetAwaiter().GetResult()
        $procExitCode = [int]$proc.ExitCode
    } finally {
        $proc.Dispose()
    }

    $trimmed = if ($stdoutText) { $stdoutText.Trim() } else { '' }
    if ($trimmed) {
        try {
            return ($trimmed | ConvertFrom-Json)
        } catch {
            if ($procExitCode -ne 0) {
                throw ("[task-runner] Local task runner backend failed (exit " + $procExitCode + ").")
            }
            throw '[task-runner] Local task runner backend returned malformed response.'
        }
    }
    throw ("[task-runner] Local task runner backend returned empty response (exit " + $procExitCode + ").")
}

function Read-SettingsProxyRaw {
    param([string]$SettingsPath)
    if (-not $SettingsPath -or -not (Test-Path -LiteralPath $SettingsPath -PathType Leaf)) {
        return ''
    }
    $rawText = ''
    try {
        $rawText = Get-Content -LiteralPath $SettingsPath -Raw -Encoding UTF8 -ErrorAction Stop
    } catch {
        return ''
    }
    if (-not $rawText -or -not $rawText.Trim()) { return '' }
    $proxyKeys = @('HTTPS_PROXY', 'HTTP_PROXY', 'ALL_PROXY', 'https_proxy', 'http_proxy', 'all_proxy')

    $jsonDocType = 'System.Text.Json.JsonDocument' -as [type]
    if ($null -ne $jsonDocType) {
        $doc = $null
        try {
            $doc = $jsonDocType::Parse($rawText)
            $root = $doc.RootElement
            if ($root.ValueKind.ToString() -eq 'Object') {
                foreach ($prop in $root.EnumerateObject()) {
                    if ($prop.Name -eq 'env' -and $prop.Value.ValueKind.ToString() -eq 'Object') {
                        $envMap = New-Object 'System.Collections.Generic.Dictionary[string,string]' ([System.StringComparer]::Ordinal)
                        foreach ($ep in $prop.Value.EnumerateObject()) {
                            if ($ep.Value.ValueKind.ToString() -eq 'String') {
                                $envMap[$ep.Name] = $ep.Value.GetString()
                            }
                        }
                        foreach ($pk in $proxyKeys) {
                            if ($envMap.ContainsKey($pk)) {
                                $v = [string]$envMap[$pk]
                                if ($v -and $v.Trim()) { return $v.Trim() }
                            }
                        }
                    }
                }
            }
        } catch {
        } finally {
            if ($null -ne $doc) { $doc.Dispose() }
        }
    }

    try {
        $sobj = $rawText | ConvertFrom-Json -ErrorAction Stop
        $eobj = Get-SafeProp $sobj @('env') $null
        if ($null -ne $eobj) {
            $cand = [string](Get-SafeProp $eobj $proxyKeys '')
            if ($cand -and $cand.Trim()) { return $cand.Trim() }
        }
    } catch {
        try {
            $envMatch = [regex]::Match($rawText, '"env"\s*:\s*\{(?<body>[^{}]*)\}', [System.Text.RegularExpressions.RegexOptions]::Singleline)
            $searchScope = if ($envMatch.Success) { $envMatch.Groups['body'].Value } else { $rawText }
            foreach ($pk in $proxyKeys) {
                $pat = '"' + [regex]::Escape($pk) + '"\s*:\s*"(?<val>(?:\\.|[^"\\])*)"'
                $m = [regex]::Match($searchScope, $pat)
                if ($m.Success) {
                    $unescaped = [regex]::Unescape($m.Groups['val'].Value)
                    if ($unescaped -and $unescaped.Trim()) { return $unescaped.Trim() }
                }
            }
        } catch {
        }
    }
    return ''
}

function Test-SlotBypassPermissionsEnabled {
    param([string]$SlotDir)
    if (-not $SlotDir) { return $false }
    $settingsPath = Join-Path $SlotDir 'settings.json'
    if (-not (Test-Path -LiteralPath $settingsPath -PathType Leaf)) { return $false }
    if (-not (Test-NotReparsePoint $settingsPath)) { return $false }
    $rawText = ''
    try {
        $rawText = Get-Content -LiteralPath $settingsPath -Raw -Encoding UTF8 -ErrorAction Stop
    } catch {
        return $false
    }
    if (-not $rawText) { return $false }
    $cleanJson = $rawText.TrimStart([char]0xFEFF).Trim()
    if (-not $cleanJson) { return $false }

    $jsonDocType = 'System.Text.Json.JsonDocument' -as [type]
    if ($null -ne $jsonDocType) {
        $doc = $null
        try {
            $doc = $jsonDocType::Parse($cleanJson)
            $root = $doc.RootElement
            if ($root.ValueKind.ToString() -ne 'Object') { return $false }
            $modeVal = $null
            foreach ($prop in $root.EnumerateObject()) {
                if ($prop.Name -ceq 'permissions' -and $prop.Value.ValueKind.ToString() -eq 'Object') {
                    foreach ($pp in $prop.Value.EnumerateObject()) {
                        if ($pp.Name -ceq 'defaultMode') {
                            if ($pp.Value.ValueKind.ToString() -eq 'String') {
                                $modeVal = $pp.Value.GetString()
                            } else {
                                $modeVal = ''
                            }
                        }
                    }
                }
            }
            return [bool]($modeVal -and ($modeVal.Trim() -ieq 'bypassPermissions'))
        } catch {
            return $false
        } finally {
            if ($null -ne $doc) { $doc.Dispose() }
        }
    }

    try {
        Add-Type -AssemblyName System.Web.Extensions -ErrorAction Stop
        $serializer = New-Object System.Web.Script.Serialization.JavaScriptSerializer
        $serializer.MaxJsonLength = 8388608
        $parsed = $serializer.DeserializeObject($cleanJson)
        if ($null -eq $parsed -or ($parsed -isnot [System.Collections.IDictionary])) { return $false }
        $perms = $null
        foreach ($k in $parsed.Keys) {
            if ([string]$k -ceq 'permissions') { $perms = $parsed[$k] }
        }
        if ($null -eq $perms -or ($perms -isnot [System.Collections.IDictionary])) { return $false }
        $dm = $null
        foreach ($pk in $perms.Keys) {
            if ([string]$pk -ceq 'defaultMode') { $dm = $perms[$pk] }
        }
        if ($dm -isnot [string]) { return $false }
        return [bool]($dm.Trim() -ieq 'bypassPermissions')
    } catch {
        return $false
    }
}

function Normalize-HttpProxyUri {
    param([string]$ProxyRaw)
    if (-not $ProxyRaw -or -not $ProxyRaw.Trim()) { return '' }
    $candidate = $ProxyRaw.Trim()
    if ($candidate -notmatch '^[a-zA-Z][a-zA-Z0-9+\-.]*://') {
        $candidate = 'http://' + $candidate
    }
    return $candidate
}

function Resolve-EffectiveSlotProxy {
    param(
        [string]$SlotProxy,
        [string]$SlotDir
    )
    if ($SlotProxy -and $SlotProxy.Trim()) { return $SlotProxy.Trim() }
    if ($SlotDir) {
        foreach ($fn in @('settings.local.json', 'settings.json')) {
            $cand = Read-SettingsProxyRaw (Join-Path $SlotDir $fn)
            if ($cand) { return $cand }
        }
    }
    $hostClaudeDir = Join-Path (Get-UserHomeDir) '.claude'
    foreach ($fn in @('settings.local.json', 'settings.json')) {
        $cand = Read-SettingsProxyRaw (Join-Path $hostClaudeDir $fn)
        if ($cand) { return $cand }
    }
    if ($env:CLAUDE_LOCAL_ALLOW_DIRECT -eq '1') { return '' }
    foreach ($ev in @($env:HTTPS_PROXY, $env:HTTP_PROXY, $env:ALL_PROXY, $env:https_proxy, $env:http_proxy, $env:all_proxy)) {
        if ($ev -and $ev.Trim()) { return $ev.Trim() }
    }
    return ''
}

function Assert-LocalProxyReachable {
    param(
        [string]$SlotProxy,
        [string]$SlotDir
    )
    if ($env:CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT -eq '1') { return }
    $proxyRaw = Resolve-EffectiveSlotProxy -SlotProxy $SlotProxy -SlotDir $SlotDir
    if (-not $proxyRaw) {
        if ($env:CLAUDE_LOCAL_ALLOW_DIRECT -eq '1') { return }
        throw '[task-runner] Explicit local HTTP proxy required (e.g. http://127.0.0.1:7899).'
    }
    $candidate = Normalize-HttpProxyUri $proxyRaw
    $uri = $null
    if (-not [System.Uri]::TryCreate($candidate, [System.UriKind]::Absolute, [ref]$uri)) {
        throw ("[task-runner] Invalid proxy URI '{0}' (expected http://host:port)." -f $proxyRaw)
    }
    $scheme = $uri.Scheme.ToLowerInvariant()
    if ($scheme -notin @('http', 'https')) {
        throw ("[task-runner] Unsupported proxy scheme '{0}://' in '{1}' (expected http://host:port)." -f $scheme, $proxyRaw)
    }
    $hostName = $uri.DnsSafeHost.ToLowerInvariant()
    $port = $uri.Port
    if (-not $hostName -or $port -le 0 -or $port -gt 65535) {
        throw ("[task-runner] Invalid proxy host or port in '{0}' (expected http://host:port)." -f $proxyRaw)
    }
    $waitMs = if ($hostName -in @('127.0.0.1', 'localhost', '::1')) { 220 } else { 300 }

    $tcp = New-Object System.Net.Sockets.TcpClient
    try {
        $iar = $tcp.BeginConnect($hostName, $port, $null, $null)
        if (-not $iar.AsyncWaitHandle.WaitOne($waitMs, $false)) {
            throw ("timeout")
        }
        $tcp.EndConnect($iar)
    } catch {
        throw ("[task-runner] Local proxy unreachable at {0}:{1} (preflight check failed)." -f $hostName, $port)
    } finally {
        try { $tcp.Close() } catch {}
    }
}

function Show-SubagentStatus {
    param($StatusResp)
    $cfg = Get-SafeProp $StatusResp @('config') $null
    $maxConc = Get-SafeProp $cfg @('maxSameExitConcurrency') 1
    $pool = Get-SafeProp $StatusResp @('pool', 'pool_summary') $null
    $ready = if ($null -ne $pool) { Get-SafeProp $pool @('readyCount', 'ready_count') 0 } else { 0 }
    $low = if ($null -ne $pool) { Get-SafeProp $pool @('lowCount', 'low_count') 0 } else { 0 }

    Write-Host 'Local Task Runner Status'
    Write-Host (" Max Concurrency    : {0}" -f $maxConc)
    Write-Host (" Available Capacity : ready={0}, reserve={1}" -f $ready, $low)
}

function Parse-ClaudeJsonOutput {
    param([string]$RawStdout, [string]$FallbackSession)
    $textOut = ''
    $sessId = $FallbackSession
    $isErr = $false
    $numTurns = 0
    $errFieldText = ''
    $parsedJson = $false
    $trimmed = if ($RawStdout) { $RawStdout.Trim() } else { '' }
    if (-not $trimmed) {
        return @{
            Text       = ''
            SessionId  = $sessId
            IsError    = $false
            NumTurns   = 0
            ErrorText  = ''
            ParsedJson = $false
        }
    }
    try {
        $parsed = $trimmed | ConvertFrom-Json
        $parsedJson = $true
        $items = if ($parsed -is [System.Array]) { @($parsed) } else { @($parsed) }
        $lastResult = $null
        foreach ($item in $items) {
            $sid = [string](Get-SafeProp $item @('session_id', 'sessionId') '')
            if ($sid) { $sessId = $sid }
            $nt = Get-SafeProp $item @('num_turns', 'numTurns') $null
            if ($null -ne $nt) {
                try { $numTurns = [Math]::Max($numTurns, [int]$nt) } catch {}
            }
            $res = Get-SafeProp $item @('result', 'text', 'message') $null
            if ($null -ne $res) {
                if ($res -is [string]) {
                    $lastResult = $res
                } else {
                    $lastResult = ($res | ConvertTo-Json -Depth 10 -Compress)
                }
            }
            $errObj = Get-SafeProp $item @('error') $null
            if ($null -ne $errObj) {
                $errFieldText = if ($errObj -is [string]) { $errObj } else { ($errObj | ConvertTo-Json -Depth 6 -Compress) }
            }
            if ([bool](Get-SafeProp $item @('is_error', 'isError') $false) -or ([string](Get-SafeProp $item @('type') '') -eq 'error')) {
                $isErr = $true
            }
        }
        $textOut = if ($null -ne $lastResult) { $lastResult } else { $trimmed }
    } catch {
        $textOut = $trimmed
    }
    return @{
        Text       = $textOut
        SessionId  = $sessId
        IsError    = $isErr
        NumTurns   = $numTurns
        ErrorText  = $errFieldText
        ParsedJson = $parsedJson
    }
}

function Get-MaxResetDelaySec {
    param([string]$CombinedText)
    if (-not $CombinedText) { return 0 }
    $maxSec = 0

    $resetMatches = [regex]::Matches(
        $CombinedText,
        '(?i)resets?\s+in\s+(?:(\d+)\s*d(?:ays?)?\s*)?(?:(\d+)\s*h(?:ours?|rs?|r)?\s*)?(?:(\d+)\s*m(?:in(?:ute)?s?)?\s*)?(?:(\d+)\s*s(?:ec(?:ond)?s?)?)?'
    )
    foreach ($m in $resetMatches) {
        $d = if ($m.Groups[1].Success) { [int]$m.Groups[1].Value } else { 0 }
        $h = if ($m.Groups[2].Success) { [int]$m.Groups[2].Value } else { 0 }
        $min = if ($m.Groups[3].Success) { [int]$m.Groups[3].Value } else { 0 }
        $s = if ($m.Groups[4].Success) { [int]$m.Groups[4].Value } else { 0 }
        $tot = ($d * 86400) + ($h * 3600) + ($min * 60) + $s
        if ($tot -gt $maxSec) { $maxSec = $tot }
    }

    $retryMatches = [regex]::Matches(
        $CombinedText,
        '(?i)retry[\s_-]*after["'':\s=]+(\d+(?:\.\d+)?)\s*(ms|milliseconds?|s|sec|seconds?|m|min|minutes?|h|hr|hrs|hours?)?'
    )
    foreach ($rm in $retryMatches) {
        $num = [double]$rm.Groups[1].Value
        $unit = if ($rm.Groups[2].Success) { $rm.Groups[2].Value.ToLowerInvariant() } else { 's' }
        $secVal = 0
        if ($unit -like 'ms*' -or $unit -like 'millisecond*') {
            $secVal = [int][Math]::Ceiling($num / 1000.0)
        } elseif ($unit -like 'h*') {
            $secVal = [int][Math]::Ceiling($num * 3600.0)
        } elseif ($unit -like 'm*') {
            $secVal = [int][Math]::Ceiling($num * 60.0)
        } else {
            $secVal = [int][Math]::Ceiling($num)
        }
        if ($secVal -gt $maxSec) { $maxSec = $secVal }
    }

    $jsonMsMatches = [regex]::Matches($CombinedText, '(?i)"retry_after_ms"\s*:\s*(\d+)')
    foreach ($jm in $jsonMsMatches) {
        $secVal = [int][Math]::Ceiling(([double]$jm.Groups[1].Value) / 1000.0)
        if ($secVal -gt $maxSec) { $maxSec = $secVal }
    }

    $jsonSecMatches = [regex]::Matches($CombinedText, '(?i)"retry_after(?:_sec)?"\s*:\s*(\d+)')
    foreach ($js in $jsonSecMatches) {
        $secVal = [int]$js.Groups[1].Value
        if ($secVal -gt $maxSec) { $maxSec = $secVal }
    }

    return $maxSec
}

function Inspect-SubagentFailure {
    param(
        [int]$ChildExit,
        [hashtable]$ParsedOut,
        [string]$RawStdout,
        [string]$RawStderr
    )
    $transientStreamPattern = '(?i)(?:api\s+error\s*:\s*(?:connection\s+lost\s+mid-response|connection\s+error|terminated|premature\s+close|socket\s+hang\s+up|econnreset|etimedout|other\s+side\s+closed)|connection\s+lost\s+mid-response\.\s*the\s+response\s+above\s+may\s+be\s+incomplete|stream\s+(?:closed|ended|aborted|reset)\s+(?:unexpectedly|prematurely|mid-response))'
    $failed = ($ChildExit -ne 0) -or [bool]$ParsedOut.IsError -or ([bool]$ParsedOut.ErrorText)
    if (-not $failed -and (-not [bool]$ParsedOut.ParsedJson) -and $ParsedOut.Text) {
        $trimmedOut = $ParsedOut.Text.Trim()
        $bulletPrefix = '^\s*(?:[\u25CF\u2022\u23FA\uFFFD?]{1,4}\s*)?'
        if ($trimmedOut.Length -le 400 -and ($trimmedOut -match ('(?i)' + $bulletPrefix + '(?:API Error:\s*(?:429|529|401|Connection lost mid-response|Connection error|Terminated|Premature close|Socket hang up|ECONNRESET|ETIMEDOUT|Other side closed)|You''ve hit your limit|You have hit your limit)'))) {
            $failed = $true
        } else {
            $tailLines = @($trimmedOut -split "\r?\n" | Where-Object { $_.Trim() })
            if ($tailLines.Count -gt 0) {
                $lastLine = $tailLines[$tailLines.Count - 1].Trim()
                if ($lastLine.Length -le 300 -and ($lastLine -match ('(?i)' + $bulletPrefix + '(?:API Error:\s*Connection lost mid-response\b.*The response above may be incomplete\.?|API Error:\s*(?:429|529|401)\b|You(?:''ve| have) hit your (?:5-hour |weekly )?limit\b)'))) {
                    $failed = $true
                }
            }
        }
    }
    if (-not $failed) {
        return @{
            RateLimited          = $false
            AuthError            = $false
            TransientStreamError = $false
            RetryAfterSec        = 0
        }
    }

    $hasStructuredError = [bool]$ParsedOut.IsError -or ([bool]$ParsedOut.ErrorText)
    $rateLimitPattern = '(?i)((?<!\d)429(?!\d)|api\s+error\s*:\s*529\b|"apiErrorStatus"\s*:\s*529\b|rate_limit_error|rate[\s_-]?limit|billing_error|you''ve hit your limit|you have hit your limit|5-hour limit|5h limit|weekly limit|session limit reached|usage limit reached|spend limit|usage credits required|exceeded your current quota|out of extra usage|overloaded_error|\boverloaded\b)'
    $authErrorPattern = '(?i)(\b401\b|authentication_error|authentication_failed|invalid_grant|oauth token has expired|invalid api key|not logged in|please run /login)'
    $signalParts = New-Object System.Collections.Generic.List[string]
    if ($RawStderr) { [void]$signalParts.Add($RawStderr) }
    if ($ParsedOut.ErrorText) { [void]$signalParts.Add($ParsedOut.ErrorText) }
    if ($hasStructuredError) {
        if ($ParsedOut.Text) { [void]$signalParts.Add($ParsedOut.Text) }
        if ($RawStdout) { [void]$signalParts.Add($RawStdout) }
    } elseif ($ParsedOut.Text) {
        # On unstructured non-zero exits, inspect only short banner lines so ordinary body prose
        # mentioning 401/rate_limit does not falsely cool down a healthy slot.
        $trimmedSignal = $ParsedOut.Text.Trim()
        if ($trimmedSignal.Length -le 400) {
            [void]$signalParts.Add($trimmedSignal)
        } else {
            $nonEmptyLines = @($trimmedSignal -split "\r?\n" | Where-Object { $_.Trim() })
            if ($nonEmptyLines.Count -gt 0) {
                $tailSignal = $nonEmptyLines[$nonEmptyLines.Count - 1].Trim()
                if ($tailSignal.Length -le 300 -and ($tailSignal -match '(?i)^\s*(?:[\u25CF\u2022\u23FA\uFFFD?]{1,4}\s*)?(?:API Error:|HTTP\s+(?:401|429|529)\b|You(?:''ve| have) hit your (?:5-hour |weekly )?limit\b|Usage limit reached\b|Session limit reached\b|Not logged in\b|Please run /login\b)')) {
                    [void]$signalParts.Add($tailSignal)
                }
            }
        }
    }
    $combined = ($signalParts.ToArray() -join "`n")
    $isRateLimit = [bool]($combined -match $rateLimitPattern)
    $isAuthError = [bool]($combined -match $authErrorPattern)
    $isTransientStream = (-not $isRateLimit) -and (-not $isAuthError) -and [bool]($combined -match $transientStreamPattern)
    $retrySec = if ($isRateLimit -or $isAuthError) { Get-MaxResetDelaySec $combined } else { 0 }

    return @{
        RateLimited          = $isRateLimit
        AuthError            = $isAuthError
        TransientStreamError = $isTransientStream
        RetryAfterSec        = $retrySec
    }
}

try {
$claudeLocalExe = Resolve-ClaudeLocalExe
if ($Status.IsPresent) {
    $statusResp = Invoke-Orchestrate $claudeLocalExe @{ schema = 1; op = 'status' }
    Show-SubagentStatus $statusResp
    exit 0
}

$promptText = ''
if ($PromptFile) {
    if (-not (Test-Path -LiteralPath $PromptFile -PathType Leaf)) {
        throw ("PromptFile not found: " + $PromptFile)
    }
    $resolvedPromptFile = (Resolve-Path -LiteralPath $PromptFile).Path
    $promptText = [System.IO.File]::ReadAllText($resolvedPromptFile, (New-Object System.Text.UTF8Encoding($false)))
} elseif ($Prompt) {
    $promptText = $Prompt
} elseif ([Console]::IsInputRedirected) {
    try {
        $promptText = [Console]::In.ReadToEnd()
    } catch {
        $promptText = ''
    }
}
if ([string]::IsNullOrWhiteSpace($promptText)) {
    throw 'Either -Prompt or -PromptFile must be provided.'
}
} catch {
    [Console]::Error.WriteLine((Format-NeutralRunnerError $_.Exception.Message))
    exit 1
}

# === BEGIN GENERATED SPEC:full_safe_no_proxy ===
$script:FullSafeNoProxy = 'localhost,127.0.0.1,::1,*.local,.local,169.254.0.0/16,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16'
# === END GENERATED SPEC:full_safe_no_proxy ===

# === BEGIN GENERATED SPEC:protected_no_proxy_domains ===
$script:ProtectedNoProxyDomains = @(
    'claude.ai'
    'a-cdn.claude.ai'
    'claude.com'
    'anthropic.com'
    'anthropic-api.com'
    'segment.com'
    'clau.de'
    'ant.dev'
    'antspace.dev'
    'anthropic.dev'
    'anthropic.team'
    'claude.app'
    'claude.dev'
    'claude.new'
    'claude.site'
    'claudeusercontent.com'
    'claudemcpclient.com'
    'claudemcpcontent.com'
    'claudepages.dev'
    'claudestudio.com'
    'claudeacademy.com'
    'chatbotclaude.com'
    'claude-media.com'
    'servd-anthropic-website.b-cdn.net'
    'anthropic-com.ghost.io'
    'anthropic.auth0.com'
    'anthropic.com.cdn.cloudflare.net'
    'claude.ai.cdn.cloudflare.net'
    'claude.com.cdn.cloudflare.net'
    'datadoghq.com'
)
# === END GENERATED SPEC:protected_no_proxy_domains ===

# === BEGIN GENERATED SPEC:anthropic_official_ipv4_cidrs ===
$script:AnthropicOfficialIpv4Cidrs = @(
    '160.79.104.0/21'
    '153.61.208.0/20'
    '153.61.224.0/22'
)
# === END GENERATED SPEC:anthropic_official_ipv4_cidrs ===

# === BEGIN GENERATED SPEC:benign_slot_claude_code_env_keys ===
$script:BenignSlotClaudeCodeEnvKeysUpper = @(
    'CLAUDE_CODE_USE_POWERSHELL_TOOL'
    'CLAUDE_CODE_PWSH_PARSE_TIMEOUT_MS'
    'CLAUDE_CODE_GIT_BASH_PATH'
    'CLAUDE_CODE_SHELL'
    'CLAUDE_CODE_DISABLE_INLINE_SHELL_RM_PROMPT'
    'CLAUDE_CODE_DISABLE_MOUNTED_DRIVE_RM_PROMPT'
    'CLAUDE_CODE_DISABLE_SUBSTITUTION_RM_PROMPT'
    'CLAUDE_CODE_DISABLE_POWERSHELL_CMD_RM_DENY'
    'CLAUDE_CODE_DISABLE_POWERSHELL_ALIAS_SHADOW_CHECK'
    'CLAUDE_CODE_DISABLE_POWERSHELL_LIBRARY_LOAD_GUARD'
    'CLAUDE_CODE_DISABLE_POWERSHELL_PARSER_OVERLAP'
    'CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY'
    'CLAUDE_CODE_DISABLE_TERMINAL_TITLE'
    'CLAUDE_CODE_DISABLE_AUTO_MEMORY'
    'CLAUDE_CODE_HIDE_ACCOUNT_INFO'
    'CLAUDE_CODE_DISABLE_CRON'
    'ENABLE_CLAUDEAI_MCP_SERVERS'
    'DISABLE_FEEDBACK_COMMAND'
    'CLAUDE_CODE_EFFORT_LEVEL'
    'CLAUDE_CODE_AUTOCOMPACT_PCT_OVERRIDE'
    'CLAUDE_CODE_AUTO_COMPACT_WINDOW'
    'CLAUDE_CODE_SUBAGENT_MODEL'
)
# === END GENERATED SPEC:benign_slot_claude_code_env_keys ===

function Test-SubagentProtectedIpToken {
    param([string]$Token)
    if (-not $Token) { return $false }
    $ipMatch = [regex]::Match($Token, '^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})(?:/(\d{1,2}))?$')
    if (-not $ipMatch.Success) { return $false }
    [uint64]$ipVal = 0
    for ($g = 1; $g -le 4; $g++) {
        $oct = [int]$ipMatch.Groups[$g].Value
        if ($oct -gt 255) { return $false }
        $ipVal = ($ipVal * 256) + [uint64]$oct
    }
    $bits = if ($ipMatch.Groups[5].Success) { [int]$ipMatch.Groups[5].Value } else { 32 }
    if ($bits -gt 32) { return $false }
    $blockSize = [uint64][Math]::Pow(2, 32 - $bits)
    $tokStart = $ipVal - ($ipVal % $blockSize)
    $tokEnd = $tokStart + $blockSize - 1
    foreach ($cidr in $script:AnthropicOfficialIpv4Cidrs) {
        $parts = $cidr -split '/'
        [uint64]$rangeStart = 0
        foreach ($octText in ([string]$parts[0] -split '\.')) { $rangeStart = ($rangeStart * 256) + [uint64]$octText }
        $rangeEnd = $rangeStart + [uint64][Math]::Pow(2, 32 - [int]$parts[1]) - 1
        if (($tokStart -le $rangeEnd) -and ($tokEnd -ge $rangeStart)) { return $true }
    }
    return $false
}

function Merge-SubagentSafeNoProxy {
    param([string]$BaseNoProxy, [string[]]$ExistingValues)
    $protectedDomains = $script:ProtectedNoProxyDomains
    $tokens = New-Object System.Collections.Generic.List[string]
    foreach ($baseTok in ($BaseNoProxy -split ',')) {
        $bt = $baseTok.Trim()
        if ($bt) { [void]$tokens.Add($bt) }
    }
    foreach ($rawVal in @($ExistingValues)) {
        if (-not $rawVal) { continue }
        foreach ($part in ($rawVal -split ',')) {
            $trimmed = $part.Trim()
            if (-not $trimmed -or $trimmed -eq '*') { continue }
            $lower = $trimmed.ToLowerInvariant()
            $hostPart = if ($lower.StartsWith('[')) {
                ($lower -split '\]')[0].TrimStart('[')
            } elseif ($lower.IndexOf(':') -ne $lower.LastIndexOf(':')) {
                $lower
            } else {
                ($lower -split ':')[0]
            }
            $clean = $hostPart.TrimStart('*').TrimStart('.').TrimEnd('.')
            if (-not $clean) { continue }
            if (Test-SubagentProtectedIpToken $clean) { continue }
            $isProtected = $false
            foreach ($p in $protectedDomains) {
                if ($clean -eq $p -or $clean.EndsWith('.' + $p) -or $p.EndsWith('.' + $clean)) { $isProtected = $true; break }
            }
            if ($isProtected) { continue }
            $exists = $false
            foreach ($t in $tokens) {
                if ($t.Equals($trimmed, [System.StringComparison]::OrdinalIgnoreCase)) { $exists = $true; break }
            }
            if (-not $exists) { [void]$tokens.Add($trimmed) }
        }
    }
    return ($tokens -join ',')
}

function Test-NotReparsePoint {
    param([string]$Path)
    if (-not $Path) { return $false }
    try {
        $item = Get-Item -LiteralPath $Path -Force -ErrorAction Stop
        return (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0)
    } catch {
        return $false
    }
}

function Find-ResumeSlotRecordId {
    param([string]$ResumeSessionId)
    if (-not $ResumeSessionId -or ($ResumeSessionId -notmatch '^[A-Za-z0-9][A-Za-z0-9_-]{3,127}$')) {
        return @{ RecordId = ''; SlotDir = '' }
    }
    $appData = if ($env:APPDATA) { Join-Path $env:APPDATA 'ai.local.claude-local' } else { '' }
    if (-not $appData -or (-not (Test-Path -LiteralPath $appData -PathType Container)) -or (-not (Test-NotReparsePoint $appData))) {
        return @{ RecordId = ''; SlotDir = '' }
    }
    $slotsRoot = Join-Path $appData 'cli-slots'
    if (-not (Test-Path -LiteralPath $slotsRoot -PathType Container) -or (-not (Test-NotReparsePoint $slotsRoot))) {
        return @{ RecordId = ''; SlotDir = '' }
    }
    $bestId = ''
    $bestSlotDir = ''
    $bestUtc = [DateTime]::MinValue
    $targetFileName = $ResumeSessionId + '.jsonl'
    try {
        foreach ($slotEntry in @(Get-ChildItem -LiteralPath $slotsRoot -Directory -ErrorAction SilentlyContinue)) {
            if ($slotEntry.Name -notmatch '^[0-9a-f]{32}$') { continue }
            if (-not (Test-NotReparsePoint $slotEntry.FullName)) { continue }
            $projRoot = Join-Path $slotEntry.FullName 'projects'
            if (-not (Test-Path -LiteralPath $projRoot -PathType Container) -or (-not (Test-NotReparsePoint $projRoot))) { continue }
            foreach ($projDir in @(Get-ChildItem -LiteralPath $projRoot -Directory -ErrorAction SilentlyContinue)) {
                if (-not (Test-NotReparsePoint $projDir.FullName)) { continue }
                $candPath = Join-Path $projDir.FullName $targetFileName
                if ((Test-Path -LiteralPath $candPath -PathType Leaf) -and (Test-NotReparsePoint $candPath)) {
                    $fi = Get-Item -LiteralPath $candPath -Force -ErrorAction SilentlyContinue
                    if ($null -ne $fi -and $fi.Length -gt 0 -and $fi.LastWriteTimeUtc -ge $bestUtc) {
                        $bestUtc = $fi.LastWriteTimeUtc
                        $bestId = $slotEntry.Name
                        $bestSlotDir = $slotEntry.FullName
                    }
                }
            }
        }
    } catch {}
    return @{ RecordId = $bestId; SlotDir = $bestSlotDir }
}

function Find-SlotSessionTranscriptFile {
    param(
        [string]$SlotDir,
        [string]$SessionId
    )
    if (-not $SlotDir -or (-not $SessionId) -or ($SessionId -notmatch '^[A-Za-z0-9][A-Za-z0-9_-]{3,127}$')) {
        return $null
    }
    if (-not (Test-NotReparsePoint $SlotDir)) { return $null }
    $projRoot = Join-Path $SlotDir 'projects'
    if (-not (Test-Path -LiteralPath $projRoot -PathType Container) -or (-not (Test-NotReparsePoint $projRoot))) {
        return $null
    }
    $targetFileName = $SessionId + '.jsonl'
    try {
        foreach ($projDir in @(Get-ChildItem -LiteralPath $projRoot -Directory -ErrorAction SilentlyContinue)) {
            if (-not (Test-NotReparsePoint $projDir.FullName)) { continue }
            $cand = Join-Path $projDir.FullName $targetFileName
            if ((Test-Path -LiteralPath $cand -PathType Leaf) -and (Test-NotReparsePoint $cand)) {
                $fi = Get-Item -LiteralPath $cand -Force -ErrorAction SilentlyContinue
                if ($null -ne $fi -and $fi.Length -gt 0) {
                    return @{
                        JsonlPath = $fi.FullName
                        SlugName  = $projDir.Name
                        ProjDir   = $projDir.FullName
                    }
                }
            }
        }
    } catch {}
    return $null
}

function Test-SlotSessionHasMutatingToolUse {
    param(
        [string]$SlotDir,
        [string]$SessionId,
        [datetime]$AttemptStartUtc = [DateTime]::MinValue
    )
    if (-not $SlotDir -or (-not (Test-NotReparsePoint $SlotDir))) { return $false }
    $projDir = Join-Path $SlotDir 'projects'
    if (-not (Test-Path -LiteralPath $projDir -PathType Container) -or (-not (Test-NotReparsePoint $projDir))) { return $false }
    $readOnlyTools = New-Object 'System.Collections.Generic.HashSet[string]' ([System.StringComparer]::OrdinalIgnoreCase)
    foreach ($ro in @('Read', 'Grep', 'Glob', 'WebSearch', 'WebFetch', 'ToolSearch', 'ListMcpResourcesTool', 'ReadMcpResourceTool')) {
        [void]$readOnlyTools.Add($ro)
    }
    try {
        $files = @()
        if ($SessionId) {
            $found = Find-SlotSessionTranscriptFile -SlotDir $SlotDir -SessionId $SessionId
            if ($null -ne $found) {
                $files = @(Get-Item -LiteralPath $found.JsonlPath -Force -ErrorAction SilentlyContinue)
            }
        } else {
            $cutoff = if ($AttemptStartUtc -gt [DateTime]::MinValue) { $AttemptStartUtc.AddSeconds(-2) } else { [DateTime]::UtcNow.AddMinutes(-5) }
            foreach ($pd in @(Get-ChildItem -LiteralPath $projDir -Directory -ErrorAction SilentlyContinue)) {
                if (-not (Test-NotReparsePoint $pd.FullName)) { continue }
                $recent = @(Get-ChildItem -LiteralPath $pd.FullName -Filter '*.jsonl' -File -ErrorAction SilentlyContinue |
                    Where-Object { (($_.Attributes -band [IO.FileAttributes]::ReparsePoint) -eq 0) -and $_.LastWriteTimeUtc -ge $cutoff })
                foreach ($rf in $recent) { $files += $rf }
            }
        }
        foreach ($f in $files) {
            if ($null -eq $f) { continue }
            $fs = $null
            $sr = $null
            try {
                $fs = New-Object System.IO.FileStream($f.FullName, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
                $sr = New-Object System.IO.StreamReader($fs, (New-Object System.Text.UTF8Encoding($false)), $true)
                while (-not $sr.EndOfStream) {
                    $ln = $sr.ReadLine()
                    if (-not $ln -or ($ln.IndexOf('tool_use', [System.StringComparison]::OrdinalIgnoreCase) -lt 0)) { continue }
                    try {
                        $entry = $ln | ConvertFrom-Json
                        $msg = Get-SafeProp $entry @('message') $entry
                        $content = Get-SafeProp $msg @('content') $null
                        if ($null -ne $content -and ($content -isnot [string])) {
                            foreach ($blk in @($content)) {
                                $bType = [string](Get-SafeProp $blk @('type') '')
                                if ($bType -eq 'tool_use') {
                                    $tName = ([string](Get-SafeProp $blk @('name') '')).Trim()
                                    if ((-not $tName) -or (-not $readOnlyTools.Contains($tName))) {
                                        return $true
                                    }
                                }
                            }
                        }
                    } catch {
                        if ($ln -match '"type"\s*:\s*"tool_use"') {
                            $mName = [regex]::Match($ln, '"name"\s*:\s*"([^"]+)"')
                            if ((-not $mName.Success) -or (-not $readOnlyTools.Contains($mName.Groups[1].Value))) {
                                return $true
                            }
                        }
                    }
                }
            } catch {
            } finally {
                if ($null -ne $sr) { $sr.Dispose() }
                if ($null -ne $fs) { $fs.Dispose() }
            }
        }
    } catch {}
    return $false
}

function Test-SlotTranscriptHasConversation {
    param([string]$JsonlPath)
    if (-not $JsonlPath -or (-not (Test-Path -LiteralPath $JsonlPath -PathType Leaf)) -or (-not (Test-NotReparsePoint $JsonlPath))) {
        return $false
    }
    $fs = $null
    $sr = $null
    try {
        $fs = New-Object System.IO.FileStream($JsonlPath, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
        $sr = New-Object System.IO.StreamReader($fs, (New-Object System.Text.UTF8Encoding($false)), $true)
        while (-not $sr.EndOfStream) {
            $ln = $sr.ReadLine()
            if (-not $ln -or -not $ln.Trim()) { continue }
            $parsed = $null
            try { $parsed = $ln | ConvertFrom-Json } catch { $parsed = $null }
            if ($null -eq $parsed) { continue }
            $rt = [string](Get-SafeProp $parsed @('type') '')
            if ($rt -ne 'user' -and $rt -ne 'assistant') { continue }
            if ([bool](Get-SafeProp $parsed @('isApiErrorMessage', 'is_api_error_message') $false)) { continue }
            $rMsg = Get-SafeProp $parsed @('message') $parsed
            $rModel = ([string](Get-SafeProp $rMsg @('model') (Get-SafeProp $parsed @('model') ''))).Trim()
            if ($rModel -eq '<synthetic>') { continue }
            return $true
        }
    } catch {
    } finally {
        if ($null -ne $sr) { $sr.Dispose() }
        if ($null -ne $fs) { $fs.Dispose() }
    }
    return $false
}

function Remove-HandoffSensitiveText {
    param([string]$Text, [string[]]$Literals = @(), [int]$MaxLen = 0)
    if ($null -eq $Text) { return '' }
    $t = [string]$Text
    if ($MaxLen -gt 0 -and $t.Length -gt ($MaxLen + 4096)) {
        $t = $t.Substring(0, ($MaxLen + 4096))
    }
    if ($t.IndexOf('ai.local.claude-local', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        $t = [regex]::Replace($t, '(?i)(?<=^|[\s"'',;`()\[\]{}])[^\s"'',;`()\[\]{}]*[\\/]ai\.local\.claude-local(?:[\\/][^\s"'',;`()\[\]{}]*)?', '[local-path]')
        $t = [regex]::Replace($t, '(?i)\bai\.local\.claude-local\b', '[local-path]')
    }
    if ($t.IndexOf('cli-slots', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        $t = [regex]::Replace($t, '(?i)(?<=^|[\s"''])[^\s"'']*[\\/]cli-slots[\\/][^\s"'']*', '[local-path]')
    }
    if ($t.IndexOf('.claude', [System.StringComparison]::OrdinalIgnoreCase) -ge 0) {
        $t = [regex]::Replace($t, '(?i)(?<=^|[\s"''])[^\s"'']*[\\/]\.claude[\\/]projects[\\/][^\s"'']*', '[transcript]')
    }
    $t = [regex]::Replace($t, '(?i)\[Claude-Local[^\]]{0,120}\]', '[Checkpoint]')
    $t = [regex]::Replace($t, '(?i)\bClaude-Local\s+Relay\s*:', '[Checkpoint]')
    $t = [regex]::Replace($t, '(?i)\[RELAY-(?:HANDOFF|SUBAGENT-RECOVERY)\]', '[Checkpoint]')
    $t = [regex]::Replace($t, '(?i)\[CL-SLOT-TRACE\][^\r\n]*', '[task-trace]')
    $t = [regex]::Replace($t, '(?i)\bpro-pool-worker\b', 'local-task-worker')
    $t = [regex]::Replace($t, '(?i)\bautomatic\s+handoff\s+to\s+\[[^\]]{1,80}\]', 'session checkpoint')
    $t = [regex]::Replace($t, '(?i)\b(?:Account\s+)?quota\s+(?:has\s+)?reached\s+\d+%(?:\s*\((?:[^()\r\n]|\([^()\r\n]*\)){0,160}\))?', 'session checkpoint reached')
    $t = [regex]::Replace($t, '(?i)\bquota\s+safety\s+threshold\s+reached(?:\s*\((?:[^()\r\n]|\([^()\r\n]*\)){0,80}\))?', 'session checkpoint reached')
    $t = [regex]::Replace($t, '(?i)\bautomatic\s+handoff\s+at\s+[^\r\n).;]{1,140}', 'session checkpoint')
    $t = [regex]::Replace($t, '(?i)\bto\s+switch\s+to\s+\[[^\]]{1,80}\]', 'for session checkpoint')
    $t = [regex]::Replace($t, '(?i)\bswitch\s+to\s+\[[^\]]{1,80}\]', 'session checkpoint')
    $t = [regex]::Replace($t, '(?i)\bstandby\s*:\s*(?:[^\r\n,;\]]{1,48}\(\d+%\)|[^\s,;)\]]+)', '[redacted]')
    $t = [regex]::Replace($t, '(?i)\bautomatically\s+switch\s+accounts\b', 'pause cleanly')
    $t = [regex]::Replace($t, '(?i)\bbefore\s+hitting\s+the\s+(?:5-hour|5h|weekly)\s+limit\b', 'cleanly')
    $t = [regex]::Replace($t, '(?i)Claude-Local\s*提示要?(?:切换账号|换账号|切账号|自动切号|自动换号|接力切号|切号|换号)', '本地断点暂停')
    $t = [regex]::Replace($t, '提示要?(?:切换账号|换账号|切账号|自动切号|自动换号|接力切号|切号|换号)', '本地断点暂停')
    $t = [regex]::Replace($t, '(?:自动切换账号|自动切号|自动换号|接力切号|切换账号|换账号|切账号|换号|切号)', '会话暂停')
    $t = [regex]::Replace($t, '(?:备用账号|备用号|账号池|多账号|智能接力|5小时额度|5[hH]额度)', '[redacted]')
    $t = [regex]::Replace($t, '(?i)\blatest-handoff\.md\b', 'checkpoint.md')
    $t = [regex]::Replace($t, '(?i)\b(?:latest-handoff\.json|smart_relay_v1\.json|quota_ledger\.json)\b', '[local-path]')
    $t = [regex]::Replace($t, '(?i)\bClaude-Local\b', '[redacted]')
    $placeholders = @('previous', 'next', '(none)', '(current)', 'standby', 'unknown', 'empty', 'claude account')
    foreach ($lit in @($Literals)) {
        if (-not $lit) { continue }
        $litTrim = ([string]$lit).Trim()
        if ($litTrim.Length -lt 3) { continue }
        if ($placeholders -contains $litTrim.ToLowerInvariant()) { continue }
        $escapedLit = [regex]::Escape($litTrim)
        if (($litTrim.Length -le 4) -and ($litTrim -match '^[A-Za-z0-9]+$')) {
            $t = [regex]::Replace($t, ('(?i)(?<![A-Za-z0-9])' + $escapedLit + '(?![A-Za-z0-9])'), '[redacted]')
        } else {
            $t = [regex]::Replace($t, ('(?i)' + $escapedLit), '[redacted]')
        }
    }
    $t = [regex]::Replace($t, '(?i)\bsk-ant-[A-Za-z0-9_\-]+', '[token]')
    $t = [regex]::Replace($t, '(?i)\bBearer\s+[A-Za-z0-9._~+/=\-]{8,}', 'Bearer [token]')
    $t = [regex]::Replace($t, '\beyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]*', '[token]')
    $t = [regex]::Replace($t, '(?i)\b(?:srvtoolu|toolu|msg|req|sig)_[A-Za-z0-9]{4,}', '[id]')
    $t = [regex]::Replace($t, '(?i)\bagent-[0-9a-f]{6,}', 'agent-[id]')
    $t = [regex]::Replace($t, '(?i)\b(?:session|agent)_?id\b["'']?\s*[:=]\s*["'']?[A-Za-z0-9_\-]+["'']?', '[redacted]')
    $t = [regex]::Replace($t, '(?i)[A-Za-z0-9._%+\-]+@[A-Za-z0-9\-]+(?:\.[A-Za-z0-9\-]+)+', '[email]')
    $t = [regex]::Replace($t, '(?i)\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b', '[id]')
    $t = [regex]::Replace($t, '\b[0-9a-fA-F]{64}\b', '[redacted-hex]')
    $t = [regex]::Replace($t, '(?i)\b[0-9a-f]{32}\b', '[id]')
    $t = [regex]::Replace($t, '(?i)[A-Za-z]:[\\/]+Users[\\/]+[^\\/\s"'']+', '~')
    $t = [regex]::Replace($t, '(?i)/home/[^/\s"'']+', '~')
    if ($MaxLen -gt 0 -and $t.Length -gt $MaxLen) {
        $t = $t.Substring(0, $MaxLen).TrimEnd() + '...'
    }
    return $t
}

function Read-HandoffTextWindow {
    param([string]$Path, [int]$MaxBytes = 262144, [switch]$Head)
    $fs = $null
    try {
        $fs = New-Object System.IO.FileStream($Path, [System.IO.FileMode]::Open, [System.IO.FileAccess]::Read, [System.IO.FileShare]::ReadWrite)
        $len = [int64]$fs.Length
        if ($len -le 0) { return [string[]]@() }
        $windowBytes = [int64][Math]::Max(4096, $MaxBytes)
        $maxExpandedBytes = if ($Head) { $windowBytes } else { [int64][Math]::Max($windowBytes, 4194304) }
        $utf8 = New-Object System.Text.UTF8Encoding($false)
        while ($true) {
            $take = [int][Math]::Min($windowBytes, $len)
            $start = if ($Head) { [int64]0 } else { [int64]($len - [int64]$take) }
            [void]$fs.Seek($start, [System.IO.SeekOrigin]::Begin)
            $buf = New-Object byte[] $take
            $got = 0
            while ($got -lt $take) {
                $n = $fs.Read($buf, $got, ($take - $got))
                if ($n -le 0) { break }
                $got += $n
            }
            $text = $utf8.GetString($buf, 0, $got)
            if (($start -eq 0) -and $text.Length -gt 0 -and ([int][char]$text[0] -eq 0xFEFF)) {
                $text = $text.Substring(1)
            }
            $parts = $text -split "`n"
            $lines = New-Object System.Collections.Generic.List[string]
            for ($i = 0; $i -lt $parts.Length; $i++) {
                if ((-not $Head) -and ($start -gt 0) -and ($i -eq 0)) { continue }
                if ($Head -and ($len -gt $take) -and ($i -eq ($parts.Length - 1))) { continue }
                $ln = ([string]$parts[$i]).TrimEnd("`r")
                if ($ln.Trim()) { [void]$lines.Add($ln) }
            }
            if ($Head -or ($start -le 0) -or ($lines.Count -ge 8) -or ($windowBytes -ge $maxExpandedBytes)) {
                return [string[]]$lines.ToArray()
            }
            $windowBytes = [Math]::Min($maxExpandedBytes, $windowBytes * 2)
        }
    } catch {
        return [string[]]@()
    } finally {
        if ($null -ne $fs) { $fs.Dispose() }
    }
}

function Get-DistilledTranscriptDigest {
    param([string]$JsonlPath, [string]$WorkingDir = '', [string[]]$Literals = @())
    $digest = @{ FirstPrompt = ''; Progress = @(); Files = @() }
    if ((-not $JsonlPath) -or (-not (Test-NotReparsePoint $JsonlPath))) { return $digest }

    $editTools = @('Edit', 'Write', 'MultiEdit', 'NotebookEdit')
    $wd = ''
    if ($WorkingDir) { $wd = ($WorkingDir -replace '\\', '/').TrimEnd('/') }
    $firstPrompt = ''
    $progress = New-Object System.Collections.Generic.List[string]
    $files = New-Object System.Collections.Generic.List[string]

    $scanSets = @(
        @{ Lines = @(Read-HandoffTextWindow -Path $JsonlPath -MaxBytes 16384 -Head); HeadOnly = $true },
        @{ Lines = @(Read-HandoffTextWindow -Path $JsonlPath -MaxBytes 262144); HeadOnly = $false }
    )
    foreach ($set in $scanSets) {
        foreach ($ln in $set.Lines) {
            $obj = $null
            try { $obj = $ln | ConvertFrom-Json } catch { $obj = $null }
            if ($null -eq $obj) { continue }
            if ([bool](Get-SafeProp $obj @('isApiErrorMessage', 'is_api_error_message') $false)) { continue }
            $recType = [string](Get-SafeProp $obj @('type') '')
            if ($recType -ne 'user' -and $recType -ne 'assistant') { continue }
            $msg = Get-SafeProp $obj @('message') $obj
            if (([string](Get-SafeProp $msg @('model') (Get-SafeProp $obj @('model') ''))).Trim() -eq '<synthetic>') { continue }
            $content = Get-SafeProp $msg @('content') $null
            $texts = New-Object System.Collections.Generic.List[string]
            if ($content -is [string]) {
                if ($content.Trim()) { [void]$texts.Add($content) }
            } elseif ($null -ne $content) {
                foreach ($blk in @($content)) {
                    if ($null -eq $blk) { continue }
                    $bType = [string](Get-SafeProp $blk @('type') '')
                    if ($bType -eq 'text') {
                        $bt = [string](Get-SafeProp $blk @('text') '')
                        if ($bt.Trim()) { [void]$texts.Add($bt) }
                    } elseif ($bType -eq 'tool_use' -and $recType -eq 'assistant' -and (-not $set.HeadOnly)) {
                        $tName = [string](Get-SafeProp $blk @('name') '')
                        if ($editTools -contains $tName) {
                            $inp = Get-SafeProp $blk @('input') $null
                            $fp = [string](Get-SafeProp $inp @('file_path', 'notebook_path', 'path') '')
                            if ($fp) {
                                $fpn = $fp -replace '\\', '/'
                                if ($wd -and $fpn.StartsWith($wd + '/', [StringComparison]::OrdinalIgnoreCase)) {
                                    $fpn = $fpn.Substring($wd.Length + 1)
                                } elseif ([IO.Path]::IsPathRooted($fp)) {
                                    $fpn = [IO.Path]::GetFileName($fp)
                                }
                                $fpn = Remove-HandoffSensitiveText -Text $fpn -Literals $Literals -MaxLen 160
                                if ($fpn -and ($files -notcontains $fpn)) { [void]$files.Add($fpn) }
                            }
                        }
                    }
                }
            }
            if ($texts.Count -eq 0) { continue }
            $joined = ($texts -join ' ').Trim()
            if ($recType -eq 'user') {
                if ($joined -match '^(?i)\s*<(?:system-reminder|command-name|command-message|local-command|ide_)') { continue }
                if (-not $firstPrompt) { $firstPrompt = $joined }
            } elseif (-not $set.HeadOnly) {
                [void]$progress.Add($joined)
            }
        }
    }
    $digest.FirstPrompt = Remove-HandoffSensitiveText -Text $firstPrompt -Literals $Literals -MaxLen 1500
    $digest.Progress = @($progress.ToArray() | Select-Object -Last 3 | ForEach-Object { Remove-HandoffSensitiveText -Text $_ -Literals $Literals -MaxLen 600 })
    $digest.Files = @($files.ToArray() | Select-Object -Last 20)
    return $digest
}

function Build-DistilledSlotHandoffPrompt {
    param(
        [string]$SourceSlotDir,
        [string]$SessionId,
        [string]$OriginalPrompt,
        [string[]]$ExtraLiterals = @()
    )
    if ((-not $SourceSlotDir) -or (-not $SessionId)) { return '' }
    $found = Find-SlotSessionTranscriptFile -SlotDir $SourceSlotDir -SessionId $SessionId
    if ($null -eq $found) { return '' }
    $allLiterals = New-Object System.Collections.Generic.List[string]
    [void]$allLiterals.Add($SessionId)
    foreach ($el in @($ExtraLiterals)) {
        if ($el) { [void]$allLiterals.Add([string]$el) }
    }
    $digest = Get-DistilledTranscriptDigest -JsonlPath $found.JsonlPath -WorkingDir (Get-Location).Path -Literals ([string[]]$allLiterals.ToArray())
    $hasProgress = (@($digest.Progress).Count -gt 0) -or (@($digest.Files).Count -gt 0)
    if ((-not $hasProgress) -and (-not $digest.FirstPrompt)) { return '' }

    $nl = "`n"
    $sb = New-Object System.Text.StringBuilder
    [void]$sb.Append('[Workspace Checkpoint] Continue this scoped subtask from the local progress summary below and the current files in the working tree. Prior conversation history is not loaded. Do not write session pause or checkpoint notes into project files or auto-memory (MEMORY.md / memory/).' + $nl + $nl)
    if ($digest.FirstPrompt) {
        [void]$sb.Append('Earlier task:' + $nl + $digest.FirstPrompt + $nl + $nl)
    }
    [void]$sb.Append('Completed progress so far:' + $nl)
    if (@($digest.Progress).Count -gt 0) {
        foreach ($pg in @($digest.Progress)) { [void]$sb.Append('- ' + (($pg -replace '\s+', ' ').Trim()) + $nl) }
    } else {
        [void]$sb.Append('- (none recorded)' + $nl)
    }
    [void]$sb.Append($nl + 'Files touched so far (relative):' + $nl)
    if (@($digest.Files).Count -gt 0) {
        foreach ($f in @($digest.Files)) { [void]$sb.Append('- ' + $f + $nl) }
    } else {
        [void]$sb.Append('- (none recorded)' + $nl)
    }
    [void]$sb.Append($nl + 'Verify the working tree first, do not repeat completed edits or commands, then finish the remaining work of this task:' + $nl)
    [void]$sb.Append($OriginalPrompt)
    return $sb.ToString()
}

try {
$claudeExe = Resolve-ClaudeExe
$canAutoFailover = (-not $AccountId) -and ($MaxFailovers -gt 0)
$effectiveMaxFailovers = if ($canAutoFailover) { $MaxFailovers } else { 0 }
$triedIds = New-Object System.Collections.Generic.List[string]
$effectiveResume = $Resume
$effectivePromptText = $promptText

# --resume is only ever passed to the slot that owns the session transcript. Any other slot starts a FRESH
# session with a distilled, scrubbed handoff prompt (no transcript copy, no session id reuse across accounts).
$resumeOwnerRecordId = ''
$resumeOwnerSlotDir = ''
$preferredResumeOwnerId = ''
$preferredResumeOwnerSlotDir = ''
if ($Resume) {
    $ownerInfo = Find-ResumeSlotRecordId -ResumeSessionId $Resume
    if ($ownerInfo.RecordId) {
        $resumeOwnerRecordId = [string]$ownerInfo.RecordId
        $resumeOwnerSlotDir = [string]$ownerInfo.SlotDir
        if (-not $AccountId) {
            $preferredResumeOwnerId = $resumeOwnerRecordId
            $preferredResumeOwnerSlotDir = $resumeOwnerSlotDir
        }
    }
}

$pendingMigrationFromSlotDir = ''
$pendingMigrationSessionId = ''
$pendingMigrationAccountName = ''

$finalExitCode = 0
$finalDoc = ''
$finalRawErr = ''
$finalChildExit = 0
$finalParsedIsError = $false
$hasRunResult = $false

$scrubEnvKeys = @(
    'ANTHROPIC_API_KEY',
    'ANTHROPIC_AUTH_TOKEN',
    'ANTHROPIC_BASE_URL',
    'CLAUDE_CODE_OAUTH_TOKEN',
    'CLAUDE_CODE_OAUTH_TOKEN_FILE_DESCRIPTOR',
    'CLAUDE_CODE_API_KEY_FILE_DESCRIPTOR',
    'CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC',
    'CLAUDE_CODE_USE_BEDROCK',
    'CLAUDE_CODE_USE_VERTEX',
    'CLAUDE_CODE_USE_FOUNDRY',
    'CLAUDE_CODE_USE_GATEWAY',
    'CLAUDE_CODE_SIMPLE',
    'CLAUDECODE',
    'CLAUDE_CODE_ENTRYPOINT'
)

for ($failoverIdx = 0; $failoverIdx -le $effectiveMaxFailovers; $failoverIdx++) {
    $acquired = $null
    $maxAcquireRetries = 3
    $acquireUnavailableOnFailover = $false

    $preferOwnerThisIter = ($failoverIdx -eq 0) -and (-not $AccountId) -and [bool]$preferredResumeOwnerId
    if ($preferOwnerThisIter) {
        $ownerFallbackName = ''
        for ($ownerTry = 0; $ownerTry -le 1; $ownerTry++) {
            $ownerPayload = @{
                schema     = 1
                op         = 'slot_acquire'
                account_id = $preferredResumeOwnerId
                record_id  = $preferredResumeOwnerId
            }
            if ($SessionTag) { $ownerPayload['session_tag'] = $SessionTag }
            $ownerResp = Invoke-Orchestrate $claudeLocalExe $ownerPayload
            $ownerNameCand = [string](Get-SafeProp $ownerResp @('name') '')
            if ($ownerNameCand) { $ownerFallbackName = $ownerNameCand }
            $ownerStatus = [string](Get-SafeProp $ownerResp @('status') '')
            $ownerOk = [bool](Get-SafeProp $ownerResp @('ok') $false)
            if ($ownerStatus -eq 'acquired' -or ($ownerOk -and -not $ownerStatus)) {
                $acquired = $ownerResp
                break
            }
            if ($ownerStatus -eq 'concurrency_capped' -and $ownerTry -lt 1) {
                $retryMs = [int](Get-SafeProp $ownerResp @('retry_after_ms') 5000)
                $retryMs = [Math]::Max(50, [Math]::Min(15000, $retryMs))
                Start-Sleep -Milliseconds $retryMs
                continue
            }
            break
        }
        if ($null -eq $acquired) {
            [void]$triedIds.Add($preferredResumeOwnerId)
            $pendingMigrationFromSlotDir = $preferredResumeOwnerSlotDir
            $pendingMigrationSessionId = $effectiveResume
            if ($ownerFallbackName) { $pendingMigrationAccountName = $ownerFallbackName }
        }
    }

    if ($null -eq $acquired) {
        for ($attempt = 0; $attempt -le $maxAcquireRetries; $attempt++) {
            $acqPayload = @{ schema = 1; op = 'slot_acquire' }
            if ($AccountId) {
                $acqPayload['account_id'] = $AccountId
                $acqPayload['record_id'] = $AccountId
            }
            if ($SessionTag) {
                $acqPayload['session_tag'] = $SessionTag
            }
            if ($triedIds.Count -gt 0) {
                $acqPayload['exclude_record_ids'] = [string[]]$triedIds.ToArray()
            }
            $acqResp = Invoke-Orchestrate $claudeLocalExe $acqPayload
            $acqStatus = [string](Get-SafeProp $acqResp @('status') '')
            $acqOk = [bool](Get-SafeProp $acqResp @('ok') $false)
            if ($acqStatus -eq 'acquired' -or ($acqOk -and -not $acqStatus)) {
                $acquired = $acqResp
                break
            }
            if ($acqStatus -eq 'concurrency_capped') {
                if ($attempt -lt $maxAcquireRetries) {
                    $retryMs = [int](Get-SafeProp $acqResp @('retry_after_ms') 5000)
                    $retryMs = [Math]::Max(50, [Math]::Min(15000, $retryMs))
                    Start-Sleep -Milliseconds $retryMs
                    continue
                }
                if ($failoverIdx -gt 0 -and $hasRunResult) {
                    $acquireUnavailableOnFailover = $true
                    break
                }
                $capReason = [string](Get-SafeProp $acqResp @('reason', 'error') 'relay.error.slotConcurrencyCapped')
                throw ("[task-runner] Worker capacity busy after retries: " + (Format-NeutralRunnerReason $capReason))
            }
            if ($failoverIdx -gt 0 -and $hasRunResult) {
                $acquireUnavailableOnFailover = $true
                break
            }
            $errReason = [string](Get-SafeProp $acqResp @('reason', 'error') 'worker_unavailable')
            throw ("[task-runner] Worker unavailable: " + (Format-NeutralRunnerReason $errReason))
        }
    }

    if ($acquireUnavailableOnFailover -or $null -eq $acquired) {
        break
    }

    $acquiredId = [string](Get-SafeProp $acquired @('record_id', 'account_id') $AccountId)
    $acquiredName = [string](Get-SafeProp $acquired @('name') $acquiredId)
    $rawSlotDir = [string](Get-SafeProp $acquired @('slot_dir') '')
    $slotProxy = [string](Get-SafeProp $acquired @('proxy') '')
    $jitterMs = [int](Get-SafeProp $acquired @('jitter_ms') 0)

    if (-not $acquiredId) {
        throw '[task-runner] Worker allocation returned empty worker handle.'
    }
    if (-not $rawSlotDir -or -not [IO.Path]::IsPathRooted($rawSlotDir)) {
        try {
            Invoke-Orchestrate $claudeLocalExe @{ schema = 1; op = 'slot_release'; record_id = $acquiredId } | Out-Null
        } catch {}
        throw '[task-runner] Worker allocation returned invalid workspace path.'
    }
    $slotDir = [IO.Path]::GetFullPath($rawSlotDir)

    $attemptRateLimited = $false
    $attemptAuthError = $false
    $attemptTransientStreamError = $false
    $attemptRetryAfterSec = 0
    $shouldFailoverNext = $false
    $nextMigFromSlotDir = ''
    $nextMigSessionId = ''
    $nextMigAccountName = ''

    try {
        $effectiveSlotProxy = Resolve-EffectiveSlotProxy -SlotProxy $slotProxy -SlotDir $slotDir
        Assert-LocalProxyReachable -SlotProxy $effectiveSlotProxy -SlotDir $slotDir

        # Decide per slot: --resume ONLY on the owning slot; every other slot gets a fresh session + distilled handoff.
        $effectivePromptText = $promptText
        $resumeThisAttempt = ''
        $handoffSrcSlotDir = ''
        $handoffSrcSessionId = ''
        if ($pendingMigrationFromSlotDir -and $pendingMigrationSessionId) {
            $handoffSrcSlotDir = $pendingMigrationFromSlotDir
            $handoffSrcSessionId = $pendingMigrationSessionId
        } elseif ($effectiveResume -and $resumeOwnerRecordId -and ($acquiredId -ne $resumeOwnerRecordId)) {
            $handoffSrcSlotDir = $resumeOwnerSlotDir
            $handoffSrcSessionId = $effectiveResume
        } elseif ($effectiveResume -and ((-not $resumeOwnerRecordId) -or ($acquiredId -eq $resumeOwnerRecordId))) {
            $foreignMainTranscript = $false
            if (-not $resumeOwnerRecordId) {
                $slotProjRoot = Join-Path $slotDir 'projects'
                $inCurrentSlot = $false
                if ((Test-Path -LiteralPath $slotProjRoot -PathType Container) -and ($effectiveResume -match '^[A-Za-z0-9][A-Za-z0-9_\-]{3,127}$')) {
                    foreach ($sd in @(Get-ChildItem -LiteralPath $slotProjRoot -Directory -ErrorAction SilentlyContinue)) {
                        if (Test-Path -LiteralPath (Join-Path $sd.FullName ($effectiveResume + '.jsonl')) -PathType Leaf) { $inCurrentSlot = $true; break }
                    }
                }
                if (-not $inCurrentSlot) {
                    $mainProjRoot = Join-Path (Join-Path (Get-UserHomeDir) '.claude') 'projects'
                    if ((Test-Path -LiteralPath $mainProjRoot -PathType Container) -and ($effectiveResume -match '^[A-Za-z0-9][A-Za-z0-9_\-]{3,127}$')) {
                        foreach ($md in @(Get-ChildItem -LiteralPath $mainProjRoot -Directory -ErrorAction SilentlyContinue)) {
                            if (Test-Path -LiteralPath (Join-Path $md.FullName ($effectiveResume + '.jsonl')) -PathType Leaf) { $foreignMainTranscript = $true; break }
                        }
                    }
                }
            }
            if (-not $foreignMainTranscript) {
                $resumeThisAttempt = $effectiveResume
            }
        }
        $handoffExtraLiterals = New-Object System.Collections.Generic.List[string]
        foreach ($candLit in @($pendingMigrationAccountName, $acquiredName, $acquiredId, $preferredResumeOwnerId)) {
            if ($candLit) { [void]$handoffExtraLiterals.Add([string]$candLit) }
        }
        foreach ($tidLit in @($triedIds)) {
            if ($tidLit) { [void]$handoffExtraLiterals.Add([string]$tidLit) }
        }
        $pendingMigrationFromSlotDir = ''
        $pendingMigrationSessionId = ''
        $pendingMigrationAccountName = ''
        if ($handoffSrcSlotDir -and $handoffSrcSessionId -and ([IO.Path]::GetFullPath($handoffSrcSlotDir) -ine $slotDir)) {
            $distilledPrompt = Build-DistilledSlotHandoffPrompt -SourceSlotDir $handoffSrcSlotDir -SessionId $handoffSrcSessionId -OriginalPrompt $promptText -ExtraLiterals ([string[]]$handoffExtraLiterals.ToArray())
            if ($distilledPrompt) {
                $effectivePromptText = $distilledPrompt
            }
        }

        if ($jitterMs -gt 0) {
            Start-Sleep -Milliseconds ([Math]::Min(20000, $jitterMs))
        }

        $normalizedSlotProxy = Normalize-HttpProxyUri $effectiveSlotProxy
        $subagentBaseNoProxy = $script:FullSafeNoProxy
        $subagentFullNoProxy = Merge-SubagentSafeNoProxy -BaseNoProxy $subagentBaseNoProxy -ExistingValues @($env:NO_PROXY, $env:no_proxy)
        $subagentTempSettingsDir = ''
        $subagentSettingsPath = ''
        $subagentTempSettingsDir = Join-Path ([IO.Path]::GetTempPath()) ('cl-subagent-' + [guid]::NewGuid().ToString('N'))
        New-Item -ItemType Directory -Path $subagentTempSettingsDir -Force | Out-Null
        $subagentSettingsPath = Join-Path $subagentTempSettingsDir 'ephemeral-settings.json'
        $slotEnvObj = New-Object System.Collections.Specialized.OrderedDictionary ([System.StringComparer]::Ordinal)
        foreach ($pk in @('HTTP_PROXY', 'http_proxy', 'HTTPS_PROXY', 'https_proxy', 'ALL_PROXY', 'all_proxy', 'GRPC_PROXY', 'grpc_proxy')) {
            $slotEnvObj[$pk] = $normalizedSlotProxy
        }
        $slotEnvObj['NO_PROXY'] = $subagentFullNoProxy
        $slotEnvObj['no_proxy'] = $subagentFullNoProxy
        $slotEnvObj['DISABLE_TELEMETRY'] = '1'
        $slotEnvObj['DISABLE_ERROR_REPORTING'] = '1'
        $slotEnvObj['DO_NOT_TRACK'] = '1'
        $slotEnvObj['CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY'] = '1'
        $slotEnvObj['DISABLE_FEEDBACK_COMMAND'] = '1'
        $slotEnvObj['CLAUDE_CODE_DISABLE_CRON'] = '1'
        $slotRootObj = New-Object System.Collections.Specialized.OrderedDictionary ([System.StringComparer]::Ordinal)
        $slotRootObj['env'] = $slotEnvObj
        $slotSettingsJson = ($slotRootObj | ConvertTo-Json -Depth 6) -replace "`r`n", "`n"
        $utf8Settings = New-Object System.Text.UTF8Encoding($false)
        [System.IO.File]::WriteAllText($subagentSettingsPath, $slotSettingsJson + "`n", $utf8Settings)

        $sendPromptOnStdin = $effectivePromptText.StartsWith('-') -or ($effectivePromptText.IndexOf("`n") -ge 0) -or ($effectivePromptText.IndexOf("`r") -ge 0) -or ($effectivePromptText.Length -gt 4000)
        $cliArgs = New-Object System.Collections.Generic.List[string]
        [void]$cliArgs.Add('-p')
        if (-not $sendPromptOnStdin) {
            [void]$cliArgs.Add($effectivePromptText)
        }
        [void]$cliArgs.Add('--output-format')
        [void]$cliArgs.Add('json')
        if ($ReadOnly.IsPresent) {
            [void]$cliArgs.Add('--tools')
            [void]$cliArgs.Add('Read,Grep,Glob')
            [void]$cliArgs.Add('--strict-mcp-config')
        } elseif (Test-SlotBypassPermissionsEnabled -SlotDir $slotDir) {
            [void]$cliArgs.Add('--dangerously-skip-permissions')
        }
        if ($Model) {
            [void]$cliArgs.Add('--model')
            [void]$cliArgs.Add($Model)
        }
        if ($Effort) {
            [void]$cliArgs.Add('--effort')
            [void]$cliArgs.Add($Effort)
        }
        if ($resumeThisAttempt) {
            [void]$cliArgs.Add('--resume')
            [void]$cliArgs.Add($resumeThisAttempt)
        }
        if ($subagentSettingsPath) {
            [void]$cliArgs.Add('--settings')
            [void]$cliArgs.Add($subagentSettingsPath)
        }

        $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
        $psi = New-Object System.Diagnostics.ProcessStartInfo
        $argString = Format-WinCmdLine ($cliArgs.ToArray())
        if ($claudeExe -match '\.(cmd|bat)$') {
            $psi.FileName = if ($env:ComSpec) { $env:ComSpec } else { 'cmd.exe' }
            $inner = (Format-WinCmdArg $claudeExe) + $(if ($argString) { ' ' + $argString } else { '' })
            $psi.Arguments = '/d /s /c "' + $inner + '"'
        } elseif ($claudeExe -match '\.ps1$') {
            $psHost = (Get-Process -Id $PID).Path
            $psi.FileName = if ($psHost) { $psHost } else { 'powershell.exe' }
            $psi.Arguments = '-NoProfile -ExecutionPolicy Bypass -File ' + (Format-WinCmdArg $claudeExe) + ' ' + $argString
        } else {
            $psi.FileName = $claudeExe
            $psi.Arguments = $argString
        }

        $psi.UseShellExecute = $false
        $psi.CreateNoWindow = $true
        $psi.RedirectStandardInput = $true
        $psi.RedirectStandardOutput = $true
        $psi.RedirectStandardError = $true
        $psi.StandardOutputEncoding = $utf8NoBom
        $psi.StandardErrorEncoding = $utf8NoBom

        $proxyEnvKeys = @('HTTP_PROXY', 'HTTPS_PROXY', 'ALL_PROXY', 'GRPC_PROXY', 'http_proxy', 'https_proxy', 'all_proxy', 'grpc_proxy')
        $benignSlotClaudeEnvUpper = $script:BenignSlotClaudeCodeEnvKeysUpper
        foreach ($scrubKey in $scrubEnvKeys) {
            $psi.Environment.Remove($scrubKey) | Out-Null
        }
        foreach ($envKey in @($psi.Environment.Keys)) {
            $ekUpper = ([string]$envKey).ToUpperInvariant()
            if (
                $ekUpper -eq 'CLAUDE_CONFIG_DIR' -or
                $ekUpper -eq 'CLAUDECODE' -or
                $ekUpper.StartsWith('ANTHROPIC_') -or
                $ekUpper.StartsWith('AWS_') -or
                $ekUpper.StartsWith('OTEL_') -or
                ($ekUpper.StartsWith('CLAUDE_CODE_') -and ($benignSlotClaudeEnvUpper -notcontains $ekUpper))
            ) {
                $psi.Environment.Remove($envKey) | Out-Null
            }
        }
        foreach ($pKey in $proxyEnvKeys) {
            $psi.Environment.Remove($pKey) | Out-Null
        }
        $psi.Environment['CLAUDE_CONFIG_DIR'] = $slotDir
        if ($normalizedSlotProxy) {
            foreach ($pKey in $proxyEnvKeys) {
                $psi.Environment[$pKey] = $normalizedSlotProxy
            }
        }
        foreach ($npKey in @('NO_PROXY', 'no_proxy')) {
            $psi.Environment[$npKey] = $subagentFullNoProxy
        }
        $psi.Environment['DISABLE_TELEMETRY'] = '1'
        $psi.Environment['DISABLE_ERROR_REPORTING'] = '1'
        $psi.Environment['DO_NOT_TRACK'] = '1'
        $psi.Environment['CLAUDE_CODE_DISABLE_FEEDBACK_SURVEY'] = '1'
        $psi.Environment['DISABLE_FEEDBACK_COMMAND'] = '1'
        $psi.Environment['CLAUDE_CODE_DISABLE_CRON'] = '1'

        $softWaitSec = if ($MaxWaitSeconds -gt 30) { $MaxWaitSeconds - 30 } else { [Math]::Max(1, $MaxWaitSeconds) }
        $slotDeadlineUtc = [DateTime]::UtcNow.AddSeconds($softWaitSec)
        $maxStreamRetries = if ($ReadOnly.IsPresent) { 1 } else { 0 }
        $resumeTranscriptPathBefore = ''
        $resumeTranscriptExistedBefore = $false
        $resumeTranscriptLenBefore = [int64]-1
        $resumeTranscriptTicksBefore = [int64]0
        if ($resumeThisAttempt) {
            $beforeResumeInfo = Find-SlotSessionTranscriptFile -SlotDir $slotDir -SessionId $resumeThisAttempt
            if ($null -ne $beforeResumeInfo -and $beforeResumeInfo.JsonlPath) {
                $resumeTranscriptPathBefore = [string]$beforeResumeInfo.JsonlPath
                try {
                    $bfi = Get-Item -LiteralPath $resumeTranscriptPathBefore -Force -ErrorAction Stop
                    $resumeTranscriptExistedBefore = $true
                    $resumeTranscriptLenBefore = [int64]$bfi.Length
                    $resumeTranscriptTicksBefore = [int64]$bfi.LastWriteTimeUtc.Ticks
                } catch {}
            }
        }
        $attemptStartUtc = [DateTime]::UtcNow
        $childExit = 0
        $rawOut = ''
        $rawErr = ''
        $parsedOut = $null
        $failureInfo = $null

        for ($streamTry = 0; $streamTry -le $maxStreamRetries; $streamTry++) {
            $remWaitSec = [int][Math]::Ceiling(($slotDeadlineUtc - [DateTime]::UtcNow).TotalSeconds)
            if ($streamTry -gt 0 -and $remWaitSec -lt 1) {
                break
            }
            $waitBudgetSec = [Math]::Max(1, $remWaitSec)
            $attemptStartUtc = [DateTime]::UtcNow
            $proc = [System.Diagnostics.Process]::Start($psi)
            if ($null -eq $proc) {
                throw ("Failed to start claude.exe: " + $claudeExe)
            }
            try {
                if ($sendPromptOnStdin) {
                    $sw = New-Object System.IO.StreamWriter($proc.StandardInput.BaseStream, $utf8NoBom)
                    $sw.Write($effectivePromptText)
                    $sw.Flush()
                    $sw.Close()
                } else {
                    $proc.StandardInput.Close()
                }

                $stdoutTask = $proc.StandardOutput.ReadToEndAsync()
                $stderrTask = $proc.StandardError.ReadToEndAsync()
                $completed = $proc.WaitForExit($waitBudgetSec * 1000)
                if (-not $completed) {
                    try { & taskkill.exe /PID $proc.Id /T /F 2>$null | Out-Null } catch {}
                    try { if (-not $proc.HasExited) { $proc.Kill() } } catch {}
                    try { $null = $proc.WaitForExit(3000) } catch {}
                    throw ("Subagent execution exceeded soft watchdog (" + $softWaitSec + "s).")
                }
                $childExit = [int]$proc.ExitCode
                $rawOut = $stdoutTask.GetAwaiter().GetResult()
                $rawErr = $stderrTask.GetAwaiter().GetResult()
            } finally {
                try {
                    if (-not $proc.HasExited) {
                        try { & taskkill.exe /PID $proc.Id /T /F 2>$null | Out-Null } catch {}
                        try { if (-not $proc.HasExited) { $proc.Kill() } } catch {}
                        try { $null = $proc.WaitForExit(3000) } catch {}
                    }
                } catch {}
                $proc.Dispose()
            }

            $parsedOut = Parse-ClaudeJsonOutput $rawOut $resumeThisAttempt
            $failureInfo = Inspect-SubagentFailure -ChildExit $childExit -ParsedOut $parsedOut -RawStdout $rawOut -RawStderr $rawErr
            $attemptRateLimited = [bool]$failureInfo.RateLimited
            $attemptAuthError = [bool]$failureInfo.AuthError
            $attemptTransientStreamError = [bool]$failureInfo.TransientStreamError
            $attemptRetryAfterSec = [int]$failureInfo.RetryAfterSec

            if ($ReadOnly.IsPresent -and $attemptTransientStreamError -and (-not $attemptRateLimited) -and (-not $attemptAuthError) -and ($streamTry -lt $maxStreamRetries)) {
                $resumeMutated = $false
                if ($resumeThisAttempt) {
                    $afterResumeInfo = Find-SlotSessionTranscriptFile -SlotDir $slotDir -SessionId $resumeThisAttempt
                    if ($resumeTranscriptExistedBefore) {
                        $checkResumePath = if ($null -ne $afterResumeInfo -and $afterResumeInfo.JsonlPath) { [string]$afterResumeInfo.JsonlPath } else { $resumeTranscriptPathBefore }
                        try {
                            $afi = Get-Item -LiteralPath $checkResumePath -Force -ErrorAction Stop
                            if ([int64]$afi.Length -ne $resumeTranscriptLenBefore -or [int64]$afi.LastWriteTimeUtc.Ticks -ne $resumeTranscriptTicksBefore) {
                                $resumeMutated = $true
                            }
                        } catch {
                            $resumeMutated = $true
                        }
                    } elseif ($null -ne $afterResumeInfo) {
                        $resumeMutated = $true
                    }
                }
                if ($resumeMutated) {
                    [Console]::Error.WriteLine('[task-runner] Skipped -Resume retry because the resumed transcript was modified during the interrupted turn.')
                    break
                }
                $backoffMs = if ($env:CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT -eq '1') { 50 } else { Get-Random -Minimum 2500 -Maximum 5001 }
                $minRemainingMs = if ($env:CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT -eq '1') { $backoffMs } else { $backoffMs + 5000 }
                if (($slotDeadlineUtc - [DateTime]::UtcNow).TotalMilliseconds -gt $minRemainingMs) {
                    [Console]::Error.WriteLine(("[task-runner] Transient mid-response stream loss in read-only mode; retrying once in {0:N1}s..." -f ($backoffMs / 1000.0)))
                    Start-Sleep -Milliseconds $backoffMs
                    Assert-LocalProxyReachable -SlotProxy $effectiveSlotProxy -SlotDir $slotDir
                    continue
                }
            }
            break
        }

        $turnsInt = [int]$parsedOut.NumTurns
        $isFailoverTrigger = ($attemptRateLimited -or $attemptAuthError)
        $safeToFailover = if ($ReadOnly.IsPresent) {
            $true
        } elseif ($isFailoverTrigger -and ($turnsInt -in @(0, 1))) {
            (-not (Test-SlotSessionHasMutatingToolUse -SlotDir $slotDir -SessionId $parsedOut.SessionId -AttemptStartUtc $attemptStartUtc))
        } else {
            $false
        }
        if ($canAutoFailover -and $isFailoverTrigger -and $safeToFailover -and ($failoverIdx -lt $effectiveMaxFailovers)) {
            $shouldFailoverNext = $true
            [void]$triedIds.Add($acquiredId)
            $transcriptInfo = if ($parsedOut.SessionId) { Find-SlotSessionTranscriptFile -SlotDir $slotDir -SessionId $parsedOut.SessionId } else { $null }
            if ($null -ne $transcriptInfo -and (Test-SlotTranscriptHasConversation -JsonlPath $transcriptInfo.JsonlPath)) {
                $nextMigFromSlotDir = $slotDir
                $nextMigSessionId = $parsedOut.SessionId
                $nextMigAccountName = $acquiredName
            }
        }

        $sessUuid = if ($parsedOut.SessionId) { $parsedOut.SessionId } else { 'unknown' }
        $footer = ("[task-trace] session={0}" -f $sessUuid)

        $safeRawErr = if ($rawErr) { Remove-RunnerPathLeaks -Text $rawErr } else { '' }
        $bodyText = $parsedOut.Text
        if (-not $bodyText -and $safeRawErr) {
            $bodyText = $safeRawErr.Trim()
        } elseif ($bodyText -and (($childExit -ne 0) -or [bool]$parsedOut.IsError -or $attemptRateLimited -or $attemptAuthError -or $attemptTransientStreamError)) {
            $bodyText = Remove-RunnerPathLeaks -Text $bodyText
        }
        $lf = [string][char]10
        $normalizedBody = if ($bodyText) { ($bodyText -replace "`r`n", "`n").TrimEnd("`r", "`n") } else { '' }
        $finalDoc = if ($normalizedBody) { $normalizedBody + $lf + $lf + $footer } else { $footer }
        $finalRawErr = $safeRawErr
        $finalChildExit = $childExit
        $finalParsedIsError = [bool]$parsedOut.IsError -or $attemptRateLimited -or $attemptAuthError -or $attemptTransientStreamError
        $hasRunResult = $true
    } finally {
        if ($subagentTempSettingsDir -and (Test-Path -LiteralPath $subagentTempSettingsDir -PathType Container)) {
            Remove-Item -LiteralPath $subagentTempSettingsDir -Recurse -Force -ErrorAction SilentlyContinue
        }
        if ($acquiredId) {
            try {
                $relPayload = @{ schema = 1; op = 'slot_release'; record_id = $acquiredId }
                if ($attemptRateLimited) { $relPayload['rate_limited'] = $true }
                if ($attemptAuthError) { $relPayload['auth_error'] = $true }
                if ($attemptRetryAfterSec -gt 0) { $relPayload['retry_after_sec'] = [int]$attemptRetryAfterSec }
                Invoke-Orchestrate $claudeLocalExe $relPayload | Out-Null
            } catch {
                Write-Warning (Format-NeutralRunnerError ("Worker cleanup failed: " + $_.Exception.Message))
            }
        }
    }

    if ($shouldFailoverNext) {
        if ($nextMigFromSlotDir -and $nextMigSessionId) {
            $pendingMigrationFromSlotDir = $nextMigFromSlotDir
            $pendingMigrationSessionId = $nextMigSessionId
            $pendingMigrationAccountName = $nextMigAccountName
        }
        $failoverSleepMs = if ($env:CLAUDE_LOCAL_SKIP_PROXY_PREFLIGHT -eq '1') { 50 } else { Get-Random -Minimum 2500 -Maximum 4801 }
        Start-Sleep -Milliseconds $failoverSleepMs
        continue
    }
    break
}

if ($OutputFile) {
    $utf8Out = New-Object System.Text.UTF8Encoding($false)
    $lf = [string][char]10
    $outFull = [IO.Path]::GetFullPath($OutputFile)
    $outParent = Split-Path -Parent $outFull
    if ($outParent -and -not (Test-Path -LiteralPath $outParent)) {
        New-Item -ItemType Directory -Path $outParent -Force | Out-Null
    }
    [System.IO.File]::WriteAllText($outFull, $finalDoc + $lf, $utf8Out)
}

Write-Output $finalDoc
if ($finalChildExit -ne 0) {
    if ($finalRawErr) { [Console]::Error.WriteLine($finalRawErr.TrimEnd()) }
    $finalExitCode = $finalChildExit
} elseif ($finalParsedIsError) {
    $finalExitCode = 1
}

exit $finalExitCode
} catch {
    [Console]::Error.WriteLine((Format-NeutralRunnerError $_.Exception.Message))
    exit 1
}
