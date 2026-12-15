param(
    [ValidateRange(1,86400)][int]$Seconds = 15,
    [int]$PlayerId = 0
)
$ErrorActionPreference = 'Stop'
$peak = 0
for ($i = 0; $i -lt $Seconds; $i++) {
    $controllers = @(Get-Process -Name 'Veloce','Veloce-alpha*' -ErrorAction SilentlyContinue)
    if ($PlayerId) { $controllers = @(Get-Process -Id $PlayerId -ErrorAction SilentlyContinue) }
    if (!$controllers.Count) {
        if (!$i) { throw 'Open Veloce or pass -PlayerId with its process ID.' }
        break
    }
    # Include descendants such as Soloist helpers and transient library requests.
    # Only collect process identifiers. Command lines may contain credentials.
    $tree = Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId
    $ids = [System.Collections.Generic.HashSet[int]]::new()
    foreach ($controller in $controllers) { [void]$ids.Add($controller.Id) }
    # The receiver can belong to another Veloce window or tray process.
    $pidFile = Join-Path $env:LOCALAPPDATA 'Veloce\Veloce\data\soloist\soloist.pid'
    $receiverId = 0
    if ([int]::TryParse((Get-Content -LiteralPath $pidFile -Raw -ErrorAction SilentlyContinue),[ref]$receiverId)) {
        $receiver = Get-Process -Id $receiverId -ErrorAction SilentlyContinue
        if ($receiver.ProcessName -eq 'soloist') { [void]$ids.Add($receiverId) }
    }
    do {
        $count = $ids.Count
        foreach ($node in $tree) {
            if ($ids.Contains([int]$node.ParentProcessId)) { [void]$ids.Add([int]$node.ProcessId) }
        }
    } while ($ids.Count -gt $count)
    $group = @(Get-Process -Id ([int[]]$ids) -ErrorAction SilentlyContinue)
    if (!$group.Count) { break }
    $bytes = ($group | Measure-Object WorkingSet64 -Sum).Sum
    $controllerBytes = ($group | Where-Object { $_.Id -in $controllers.Id } | Measure-Object WorkingSet64 -Sum).Sum
    $soloist = ($group | Where-Object ProcessName -eq 'soloist' | Measure-Object WorkingSet64 -Sum).Sum
    $peak = [math]::Max([double]$peak,[double]$bytes)
    [pscustomobject]@{
        Time = Get-Date -Format HH:mm:ss
        Processes = $group.Count
        VeloceMB = [math]::Round($controllerBytes / 1000000,2)
        SoloistMB = [math]::Round($soloist / 1000000,2)
        CombinedMB = [math]::Round($bytes / 1000000,2)
        Below50MB = $bytes -lt 50000000
    }
    if ($i + 1 -lt $Seconds) { Start-Sleep -Seconds 1 }
}
"Peak sampled working set = $([math]::Round($peak / 1000000,2)) MB"
