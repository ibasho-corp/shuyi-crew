#Requires -Version 7
<#
Ticket 0187: what one worker of this repository takes in memory, measured
once on Windows. The method, the figures and what was drawn from them are
in 0187-worker-memory.md, beside this file. A one-time tool: nothing calls
it, and it is not kept working.

  pwsh docs/research/0187-worker-memory.ps1 -Out <folder>             the run
  pwsh docs/research/0187-worker-memory.ps1 -Out <folder> -FloorGiB 200 `
       -Counts 1 -Phases build                                        the trial
  pwsh docs/research/0187-worker-memory.ps1 -Out <folder> -Counts 4 `
       -Phases nextest -TwoTookMiB <MiB>             one phase again, judged by
                                                     what 2 took in a run before
  pwsh docs/research/0187-worker-memory.ps1 -Harness                  reads only

Every process it starts is in a Windows job object of its own, one per
worktree and phase. The job says which processes are the worktree's, also
once a parent has exited, and ends them and nothing else.
#>
param(
    [string]$Out,
    [int[]]$Counts = @(1, 2, 4),
    [string[]]$Phases = @('build', 'clippy', 'nextest'),
    [double]$StartGiB = 24,
    [double]$FloorGiB = 8,
    [int]$MaxMinutes = 90,
    [int]$QuietSeconds = 20,
    [int]$OthersMost = 4,
    [int]$TwoTookMiB = 0,
    [switch]$Harness
)
$ErrorActionPreference = 'Stop'

if ($Harness) {
    # Each open Claude Code session: its own process, and with it the
    # helpers it keeps running (MCP servers), without its shells and what
    # they run, which are the builds.
    $all = Get-CimInstance Win32_Process
    $kids = $all | Group-Object ParentProcessId -AsHashTable
    foreach ($c in $all | Where-Object { $_.Name -eq 'claude.exe' -and $_.ExecutablePath -match '\\claude-code\\' }) {
        $tree = [Collections.Generic.List[object]]::new()
        $todo = [Collections.Generic.Queue[object]]::new()
        $todo.Enqueue($c)
        while ($todo.Count) {
            $p = $todo.Dequeue(); $tree.Add($p)
            foreach ($k in $kids[$p.ProcessId]) {
                if ($k.Name -notin 'bash.exe', 'pwsh.exe', 'powershell.exe', 'cmd.exe' -and
                    $k.CreationDate -ge $p.CreationDate) { $todo.Enqueue($k) }
            }
        }
        [pscustomobject]@{
            Id             = $c.ProcessId
            OwnResidentMiB = [int]($c.WorkingSetSize / 1MB)
            OwnPrivateMiB  = [int]($c.PrivatePageCount / 1MB)
            Processes      = $tree.Count
            TreeResidentMiB = [int](($tree | Measure-Object WorkingSetSize -Sum).Sum / 1MB)
            TreePrivateMiB = [int](($tree | Measure-Object PrivatePageCount -Sum).Sum / 1MB)
        }
    }
    return
}
if (-not $Out) { throw 'name a folder for the figures: -Out <folder>' }

Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
namespace M0187 {
  public class Job {
    [StructLayout(LayoutKind.Sequential)] struct Basic { public long A, B; public uint Flags; public UIntPtr Min, Max; public uint Active; public UIntPtr Affinity; public uint Priority, Scheduling; }
    [StructLayout(LayoutKind.Sequential)] struct Io { public ulong A, B, C, D, E, F; }
    [StructLayout(LayoutKind.Sequential)] struct Ext { public Basic Basic; public Io Io; public UIntPtr ProcessLimit, JobLimit, PeakProcess, PeakJob; }
    [DllImport("kernel32", SetLastError = true, CharSet = CharSet.Unicode)] static extern IntPtr CreateJobObjectW(IntPtr a, string n);
    [DllImport("kernel32", SetLastError = true)] static extern bool SetInformationJobObject(IntPtr j, int c, ref Ext i, int n);
    [DllImport("kernel32", SetLastError = true)] static extern bool QueryInformationJobObject(IntPtr j, int c, ref Ext i, int n, IntPtr r);
    [DllImport("kernel32", SetLastError = true)] static extern bool QueryInformationJobObject(IntPtr j, int c, IntPtr i, int n, IntPtr r);
    [DllImport("kernel32", SetLastError = true)] static extern bool AssignProcessToJobObject(IntPtr j, IntPtr p);
    [DllImport("kernel32", SetLastError = true)] static extern bool IsProcessInJob(IntPtr p, IntPtr j, out bool r);
    [DllImport("kernel32", SetLastError = true)] static extern bool TerminateJobObject(IntPtr j, uint code);
    [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
    IntPtr h;
    static void Ok(bool b) { if (!b) throw new Win32Exception(Marshal.GetLastWin32Error()); }
    public Job() {
      h = CreateJobObjectW(IntPtr.Zero, null); Ok(h != IntPtr.Zero);
      var e = new Ext(); e.Basic.Flags = 0x2000; // KILL_ON_JOB_CLOSE: also if this script is itself killed
      Ok(SetInformationJobObject(h, 9, ref e, Marshal.SizeOf<Ext>()));
    }
    public void Add(IntPtr process) { Ok(AssignProcessToJobObject(h, process)); }
    // Also right for a process that has just exited, whose id is in no list.
    public bool Holds(IntPtr process) { bool r; Ok(IsProcessInJob(process, h, out r)); return r; }
    public int[] Ids() {
      const int max = 8192; int n = 8 + IntPtr.Size * max; IntPtr b = Marshal.AllocHGlobal(n);
      try {
        Ok(QueryInformationJobObject(h, 3, b, n, IntPtr.Zero));
        var ids = new int[Marshal.ReadInt32(b, 4)];
        for (int i = 0; i < ids.Length; i++) ids[i] = (int)Marshal.ReadIntPtr(b, 8 + i * IntPtr.Size);
        return ids;
      } finally { Marshal.FreeHGlobal(b); }
    }
    // The most its processes had committed at one instant, kept by Windows.
    public ulong PeakCommit() { var e = new Ext(); Ok(QueryInformationJobObject(h, 9, ref e, Marshal.SizeOf<Ext>(), IntPtr.Zero)); return (ulong)e.PeakJob; }
    public void End() { if (h != IntPtr.Zero) { TerminateJobObject(h, 1); } }
    public void Close() { if (h != IntPtr.Zero) { CloseHandle(h); h = IntPtr.Zero; } }
  }
  public static class Machine {
    [StructLayout(LayoutKind.Sequential)] struct Perf { public int cb; public UIntPtr CommitTotal, CommitLimit, CommitPeak, PhysTotal, PhysAvail, Cache, KTotal, KPaged, KNon, Page; public uint H, P, T; }
    [DllImport("psapi", SetLastError = true)] static extern bool GetPerformanceInfo(ref Perf p, int n);
    // Available memory, commit charge and commit limit, in bytes.
    public static ulong[] Read() {
      var p = new Perf(); p.cb = Marshal.SizeOf<Perf>();
      if (!GetPerformanceInfo(ref p, p.cb)) throw new Win32Exception(Marshal.GetLastWin32Error());
      ulong g = (ulong)p.Page; return new[] { (ulong)p.PhysAvail * g, (ulong)p.CommitTotal * g, (ulong)p.CommitLimit * g };
    }
  }
}
'@

$repo = (git -C $PSScriptRoot rev-parse --show-toplevel).Trim()
$commit = (git -C $repo rev-parse HEAD).Trim()
$root = Join-Path (Split-Path $repo) '0187-measure'
$temp = Join-Path $env:TEMP '0187-measure'
$command = @{
    build   = 'cargo build --workspace --all-targets --locked'
    clippy  = 'cargo clippy --workspace --all-targets --locked -- -D warnings'
    nextest = 'cargo nextest run --workspace --locked --no-fail-fast'
}
# A compiler outside the script's own jobs is another build. One of this
# clone always disturbs a phase. Another project's does once more than
# $OthersMost of them run at once: fewer leave the cores to the phase.
$compilers = 'rustc', 'clippy-driver'
$clone = (Split-Path (git -C $repo rev-parse --path-format=absolute --git-common-dir)) -replace '/', '\'
$ofClone = @{}
$began = [DateTime]::UtcNow
$deadline = $began.AddMinutes($MaxMinutes)
$jobs = [Collections.Generic.List[object]]::new()
$phasesDone = [Collections.Generic.List[object]]::new()
$notes = [Collections.Generic.List[string]]::new()
$stopped = $null

New-Item -ItemType Directory -Force $Out | Out-Null
$Out = (Resolve-Path $Out).Path
$samples = Join-Path $Out 'samples.csv'
'utc,count,phase,attempt,worktree,processes,resident_mib,private_mib,available_mib,commit_mib,commit_limit_mib' |
    Set-Content $samples

function MiB($bytes) { [int]($bytes / 1MB) }
function Note($text) {
    $line = "$([DateTime]::UtcNow.ToString('HH:mm:ss')) $text"
    $notes.Add($line); Write-Host $line
}
function Stop-Run($why) { throw [OperationCanceledException]::new($why) }
function Assert-Bounds {
    $m = [M0187.Machine]::Read()
    if ($m[0] -lt $FloorGiB * 1GB) { Stop-Run "available memory $(MiB $m[0]) MiB is under the floor of $FloorGiB GiB" }
    if ($m[2] - $m[1] -lt $FloorGiB * 1GB) { Stop-Run "room under the commit limit $(MiB ($m[2] - $m[1])) MiB is under the floor of $FloorGiB GiB" }
    if ([DateTime]::UtcNow -gt $deadline) { Stop-Run "$MaxMinutes minutes are over" }
    , $m
}
function Test-OfClone($p) {
    $key = "$($p.Id) $($p.ProcessName)"
    if (-not $ofClone.ContainsKey($key)) {
        $ofClone[$key] = if ($p.ProcessName -in $compilers) {
            # cargo names the target folder it compiles into in full.
            "$((Get-CimInstance Win32_Process -Filter "ProcessId=$($p.Id)").CommandLine)".Contains("$clone\", 'OrdinalIgnoreCase')
        } else {
            # A test binary of this clone.
            "$($p.Path)" -like "$clone\*\target\*\deps\*"
        }
    }
    $ofClone[$key]
}
# The other builds: how many compilers, what they hold, and why they
# disturb a phase, if they do.
function Get-Others($processes, $own) {
    $theirs = @($processes | Where-Object { -not $own.Contains($_.Id) } | Where-Object {
            $_.ProcessName -in $compilers -or (Test-OfClone $_)
        } | Where-Object {
            # One that has exited since the list was read may have been ours: its
            # handle still says so, and one that can't be opened is left out.
            try { $handle = $_.Handle } catch { return $false }
            if ($null -eq $handle) { return $false }
            -not ($jobs | Where-Object { $_.Holds($handle) })
        })
    $rustc = @($theirs | Where-Object { $_.ProcessName -in $compilers })
    $why = if ($theirs | Where-Object { Test-OfClone $_ }) { 'a build of this clone ran' }
    elseif ($rustc.Count -gt $OthersMost) { "$($rustc.Count) compilers of another project ran" }
    [pscustomobject]@{ Count = $rustc.Count; ResidentMiB = MiB ($rustc | Measure-Object WorkingSet64 -Sum).Sum; Why = $why }
}
# Waits, within the run's own time, until no other build has disturbed for
# $QuietSeconds and enough memory is available to start.
function Wait-Quiet {
    $since = [DateTime]::UtcNow; $said = $false; $none = [Collections.Generic.HashSet[int]]::new()
    while ($true) {
        if ([DateTime]::UtcNow -gt $deadline) { Stop-Run "$MaxMinutes minutes are over, waiting for a quiet machine" }
        $others = Get-Others ([Diagnostics.Process]::GetProcesses()) $none
        $free = [M0187.Machine]::Read()[0]
        if ($others.Why -or $free -lt $StartGiB * 1GB) {
            $since = [DateTime]::UtcNow
            if (-not $said) { Note "waiting: $($others.Why ?? 'memory'), $(MiB $free) MiB available"; $said = $true }
        } elseif (([DateTime]::UtcNow - $since).TotalSeconds -ge $QuietSeconds) { return }
        Start-Sleep -Seconds 1
    }
}
# Runs one command in $n worktrees at once and reads them once a second.
function Invoke-Phase($name, $n, $attempt, [bool]$measured) {
    $before = [M0187.Machine]::Read()
    $trees = foreach ($i in 1..$n) {
        $dir = Join-Path $root $i
        $tmp = Join-Path $temp $i
        New-Item -ItemType Directory -Force $tmp | Out-Null
        $log = Join-Path $Out "$n-$name-$attempt-$i$($measured ? '' : '-unmeasured').log"
        $start = [Diagnostics.ProcessStartInfo]::new($env:ComSpec)
        # cmd waits for a line, so it is in its job before it starts anything.
        $start.Arguments = "/d /s /c `"set /p go= & $($command[$name]) > `"$log`" 2>&1`""
        $start.WorkingDirectory = $dir
        $start.RedirectStandardInput = $true
        $start.UseShellExecute = $false
        $start.CreateNoWindow = $true
        # No compiler cache: a build served from one takes far less.
        $start.Environment['RUSTC_WRAPPER'] = ''
        $start.Environment['RUSTC_WORKSPACE_WRAPPER'] = ''
        [void]$start.Environment.Remove('CARGO_TARGET_DIR')
        $start.Environment['TEMP'] = $tmp
        $start.Environment['TMP'] = $tmp
        $job = [M0187.Job]::new()
        $jobs.Add($job)
        $p = [Diagnostics.Process]::Start($start)
        $job.Add($p.Handle)
        [pscustomobject]@{ I = $i; Job = $job; Process = $p; Resident = [long]0; Private = [long]0; Most = 0; AtPeak = ''; Names = [Collections.Generic.HashSet[string]]::new() }
    }
    $clock = [Diagnostics.Stopwatch]::StartNew()
    foreach ($t in $trees) { $t.Process.StandardInput.WriteLine(); $t.Process.StandardInput.Close() }
    $least = $before[0]; $commitMost = $before[1]; $together = [long]0; $disturbed = $null; $count = 0; $gap = 0; $last = 0; $othersSeen = 0; $othersMiB = 0
    try {
        while ($trees | Where-Object { -not $_.Process.HasExited }) {
            $next = 1000 * ([Math]::Floor($clock.ElapsedMilliseconds / 1000) + 1)
            Start-Sleep -Milliseconds ([Math]::Max(1, $next - $clock.ElapsedMilliseconds))
            $gap = [Math]::Max($gap, $clock.ElapsedMilliseconds - $last); $last = $clock.ElapsedMilliseconds
            $earlier = @{}
            foreach ($t in $trees) { $earlier[$t.I] = [int[]]$t.Job.Ids() }
            $processes = [Diagnostics.Process]::GetProcesses()
            $own = [Collections.Generic.HashSet[int]]::new(); $sum = [long]0; $count++
            $rows = foreach ($t in $trees) {
                $ids = [Collections.Generic.HashSet[int]]::new([int[]]$t.Job.Ids())
                $ids.UnionWith($earlier[$t.I])
                $own.UnionWith($ids)
                $mine = @($processes | Where-Object { $ids.Contains($_.Id) })
                $resident = [long]0; $private = [long]0
                foreach ($p in $mine) { $resident += $p.WorkingSet64; $private += $p.PrivateMemorySize64; [void]$t.Names.Add($p.ProcessName) }
                if ($resident -gt $t.Resident) {
                    $t.Resident = $resident
                    $t.AtPeak = ($mine | Group-Object ProcessName | ForEach-Object {
                            [pscustomobject]@{ N = $_.Name; C = $_.Count; M = ($_.Group | Measure-Object WorkingSet64 -Sum).Sum }
                        } | Sort-Object M -Descending | Select-Object -First 4 | ForEach-Object { "$($_.C) $($_.N) $(MiB $_.M) MiB" }) -join ', '
                }
                $t.Private = [Math]::Max($t.Private, $private); $t.Most = [Math]::Max($t.Most, $mine.Count); $sum += $resident
                "$($t.I),$($mine.Count),$(MiB $resident),$(MiB $private)"
            }
            $others = Get-Others $processes $own
            $othersSeen = [Math]::Max($othersSeen, $others.Count); $othersMiB = [Math]::Max($othersMiB, $others.ResidentMiB)
            $m = [M0187.Machine]::Read()
            $least = [Math]::Min($least, $m[0]); $commitMost = [Math]::Max($commitMost, $m[1]); $together = [Math]::Max($together, $sum)
            if ($measured) {
                $utc = [DateTime]::UtcNow.ToString('HH:mm:ss.f')
                $rows | ForEach-Object { "$utc,$n,$name,$attempt,$_,$(MiB $m[0]),$(MiB $m[1]),$(MiB $m[2])" } | Add-Content $samples
            }
            Assert-Bounds | Out-Null
            if ($measured -and $others.Why) {
                $disturbed = $others.Why
                break
            }
        }
        [pscustomobject]@{
            Count = $n; Phase = $name; Attempt = $attempt; Dropped = $disturbed
            Seconds = [int]$clock.Elapsed.TotalSeconds; Samples = $count; LongestGapMs = $gap
            Exit = @($trees | ForEach-Object { $_.Process.HasExited ? $_.Process.ExitCode : $null })
            ResidentMiB = @($trees | ForEach-Object { MiB $_.Resident })
            PrivateMiB = @($trees | ForEach-Object { MiB $_.Private })
            JobPeakCommitMiB = @($trees | ForEach-Object { MiB $_.Job.PeakCommit() })
            MostProcesses = @($trees | ForEach-Object { $_.Most })
            AtPeak = @($trees | ForEach-Object { $_.AtPeak })
            Names = @($trees | ForEach-Object { $_.Names } | Sort-Object -Unique)
            LeftRunning = @($trees | ForEach-Object { $_.Job.Ids().Count })
            OthersMostCompilers = $othersSeen; OthersMostResidentMiB = $othersMiB
            TogetherResidentMiB = MiB $together
            AvailableBeforeMiB = MiB $before[0]; AvailableLeastMiB = MiB $least
            CommitBeforeMiB = MiB $before[1]; CommitMostMiB = MiB $commitMost; CommitLimitMiB = MiB $before[2]
        }
    } finally {
        foreach ($t in $trees) { $t.Job.End() }
        foreach ($t in $trees) { [void]$t.Process.WaitForExit(10000); $t.Job.Close(); [void]$jobs.Remove($t.Job) }
    }
}
function Clear-Targets($n) {
    foreach ($i in 1..$n) {
        $target = Join-Path $root "$i/target"
        foreach ($try in 1..10) {
            if (-not (Test-Path $target)) { break }
            try { Remove-Item -Recurse -Force $target } catch { if ($try -eq 10) { throw }; Start-Sleep -Seconds 1 }
        }
    }
}
function Remove-Worktrees {
    foreach ($i in 1..4) {
        $dir = Join-Path $root $i
        foreach ($try in 1..10) {
            if (-not (Test-Path $dir)) { break }
            git -C $repo worktree remove --force $dir 2>&1 | Out-Null
            if (Test-Path $dir) { Remove-Item -Recurse -Force $dir -ErrorAction SilentlyContinue }
            if (Test-Path $dir) { Start-Sleep -Seconds 1 }
        }
    }
    # Only this script's own entries: a bare `worktree prune` would drop others'.
    $left = @(git -C $repo worktree list --porcelain | Select-String -SimpleMatch "worktree $($root -replace '\\', '/')/")
    foreach ($l in $left) { git -C $repo worktree remove --force ($l.Line -replace '^worktree ', '') 2>&1 | Out-Null }
    foreach ($d in $root, $temp) { if (Test-Path $d) { Remove-Item -Recurse -Force $d -ErrorAction SilentlyContinue } }
    (Test-Path $root) ? "left behind: $root" : 'worktrees removed'
}

if (Test-Path $root) { throw "$root is there already: another run, or one that was killed" }
try {
    Wait-Quiet
    Note "commit $commit; $(MiB ([M0187.Machine]::Read()[0])) MiB available"
    foreach ($n in $Counts) {
        if ($n -gt 4) { throw 'no count above 4' }
        if ($n -eq 4) {
            $two = @($phasesDone | Where-Object { $_.Count -eq 2 -and -not $_.Dropped })
            if (-not $two -and -not $TwoTookMiB) { Note 'count 4 skipped: count 2 has no figure to judge it by'; continue }
            $took = (@($two | ForEach-Object { $_.AvailableBeforeMiB - $_.AvailableLeastMiB }) + $TwoTookMiB | Measure-Object -Maximum).Maximum
            $now = MiB ([M0187.Machine]::Read()[0])
            Note "2 worktrees took $took MiB at most, so 4 would leave $($now - 2 * $took) of $now MiB"
            if ($now - 2 * $took -lt $FloorGiB * 1024) { Note 'count 4 skipped: it would cross the floor'; continue }
        }
        foreach ($i in 1..$n) {
            $dir = Join-Path $root $i
            if (-not (Test-Path $dir)) {
                git -C $repo worktree add --quiet --detach $dir $commit
                if ($LASTEXITCODE) { throw "git worktree add failed for $dir" }
            }
        }
        foreach ($name in $Phases) {
            foreach ($attempt in 1, 2) {
                if ($name -eq 'build') { Clear-Targets $n }
                elseif (($name -eq 'clippy' -and $attempt -eq 2) -or -not (Test-Path (Join-Path $root "$n/target"))) {
                    # Clippy and nextest start from a built worktree, and clippy
                    # from one without its own output.
                    Clear-Targets $n
                    Invoke-Phase 'build' $n $attempt $false | Out-Null
                }
                Wait-Quiet
                Note "count $n, $name, attempt $attempt"
                $r = Invoke-Phase $name $n $attempt $true
                $phasesDone.Add($r)
                if (-not $r.Dropped) {
                    Note "  $($r.Seconds) s, exit $($r.Exit -join '/'), resident $($r.ResidentMiB -join '/') MiB, private $($r.PrivateMiB -join '/') MiB, available at least $($r.AvailableLeastMiB) MiB"
                    break
                }
                Note "  dropped after $($r.Seconds) s: $($r.Dropped)"
                if ($name -eq 'build' -and $attempt -eq 2) {
                    # The next phases need a built worktree all the same.
                    Invoke-Phase 'build' $n 3 $false | Out-Null
                }
            }
        }
    }
} catch [OperationCanceledException] {
    $stopped = $_.Exception.Message
    Note "stopped: $stopped"
} finally {
    foreach ($j in @($jobs)) { $j.End(); $j.Close() }
    Note (Remove-Worktrees)
    [pscustomobject]@{
        Commit = $commit; Began = $began; Minutes = [Math]::Round(([DateTime]::UtcNow - $began).TotalMinutes, 1)
        Stopped = $stopped; Phases = $phasesDone; Notes = $notes
    } | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $Out 'result.json')
}
