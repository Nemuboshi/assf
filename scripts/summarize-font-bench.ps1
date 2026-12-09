param(
    [Parameter(Mandatory = $true)]
    [string]$LogPath
)

$ErrorActionPreference = "Stop"
$samples = New-Object System.Collections.Generic.List[object]
$digests = New-Object System.Collections.Generic.List[object]
$side = ""
$round = 0

foreach ($line in Get-Content -LiteralPath $LogPath) {
    if ($line -match '^=== round (\d+) (\w+) ===$') {
        $round = [int]$Matches[1]
        $side = $Matches[2]
        continue
    }
    if ($line -match '^(?<name>[^:]+): .+ in (?<value>\d+(?:\.\d+)?)(?<unit>s|ms|µs) \(') {
        $name = $Matches['name']
        $warm = $name.EndsWith(" warm")
        if ($warm) { $name = $name.Substring(0, $name.Length - 5) }
        $value = [double]$Matches['value']
        $ms = switch ($Matches['unit']) {
            "s" { $value * 1000 }
            "ms" { $value }
            "µs" { $value / 1000 }
        }
        $samples.Add([pscustomobject]@{ Side = $side; Round = $round; Backend = $name; Warm = $warm; Ms = $ms })
        continue
    }
    if ($line -match '^digests: platform ([0-9a-f]+), gdi ([0-9a-f]+), fontdb ([0-9a-f]+)') {
        $digests.Add([pscustomobject]@{ Side = $side; Kind = "full"; Platform = $Matches[1]; Gdi = $Matches[2]; Fontdb = $Matches[3] })
        continue
    }
    if ($line -match '^compat digests \(vertical styles excluded\): platform ([0-9a-f]+), gdi ([0-9a-f]+), fontdb ([0-9a-f]+)') {
        $digests.Add([pscustomobject]@{ Side = $side; Kind = "compat"; Platform = $Matches[1]; Gdi = $Matches[2]; Fontdb = $Matches[3] })
    }
}

function Get-Median([double[]]$Values) {
    $sorted = $Values | Sort-Object
    return $sorted[[int][math]::Floor($sorted.Count / 2)]
}

$rows = foreach ($group in $samples | Group-Object Side, Backend, Warm) {
    $values = @($group.Group | ForEach-Object { $_.Ms })
    [pscustomobject]@{
        Side = $group.Group[0].Side
        Backend = $group.Group[0].Backend
        Warm = $group.Group[0].Warm
        Runs = $values.Count
        MedianMs = [math]::Round((Get-Median $values), 3)
        MinMs = [math]::Round(($values | Measure-Object -Minimum).Minimum, 3)
        MaxMs = [math]::Round(($values | Measure-Object -Maximum).Maximum, 3)
    }
}
$rows | Format-Table -AutoSize

$totals = foreach ($group in $samples | Group-Object Side, Round) {
    [pscustomobject]@{
        Side = $group.Group[0].Side
        Round = $group.Group[0].Round
        FirstMs = [math]::Round(($group.Group | Where-Object { -not $_.Warm } | Measure-Object Ms -Sum).Sum, 3)
        WarmMs = [math]::Round(($group.Group | Where-Object { $_.Warm } | Measure-Object Ms -Sum).Sum, 3)
    }
}
$totalRows = foreach ($group in $totals | Group-Object Side) {
    $first = @($group.Group | ForEach-Object { $_.FirstMs })
    $warm = @($group.Group | ForEach-Object { $_.WarmMs })
    [pscustomobject]@{
        Side = $group.Group[0].Side
        Runs = $first.Count
        FirstMedianMs = [math]::Round((Get-Median $first), 3)
        FirstMinMs = [math]::Round(($first | Measure-Object -Minimum).Minimum, 3)
        FirstMaxMs = [math]::Round(($first | Measure-Object -Maximum).Maximum, 3)
        WarmMedianMs = [math]::Round((Get-Median $warm), 3)
        WarmMinMs = [math]::Round(($warm | Measure-Object -Minimum).Minimum, 3)
        WarmMaxMs = [math]::Round(($warm | Measure-Object -Maximum).Maximum, 3)
    }
}
Write-Host "Per-round totals (sum of the three backends):"
$totalRows | Format-Table -AutoSize

foreach ($kind in @("full", "compat")) {
    Write-Host "$kind digests:"
    $digests | Where-Object Kind -eq $kind | Group-Object Side, Platform, Gdi, Fontdb | ForEach-Object {
        $entry = $_.Group[0]
        Write-Host ("  {0}: platform {1} gdi {2} fontdb {3} (x{4})" -f $entry.Side, $entry.Platform, $entry.Gdi, $entry.Fontdb, $_.Count)
    }
}
