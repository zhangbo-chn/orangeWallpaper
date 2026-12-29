# 抓"到底是谁在联网"：把 orangeWallpaper / mpv 的 TCP·UDP 端点和系统整体流量采样一段时间。
# 用法：  .\net-watch.ps1            # 默认盯 120 秒，只看这两个进程
#         .\net-watch.ps1 -Seconds 600 -All
# 结果写到 net-watch.log（同时回显）。

param(
    [int]$Seconds = 120,
    [switch]$All          # 额外记录"系统里所有非本地回环连接"，用来确认不是别的程序在跑
)

$log = Join-Path $PSScriptRoot 'net-watch.log'
$targets = @('orangeWallpaper', 'mpv')
$seen = @{}
$start = Get-Date
"[{0:HH:mm:ss}] 开始采样 {1} 秒，目标进程：{2}" -f $start, $Seconds, ($targets -join ', ') |
    Tee-Object -FilePath $log

while (((Get-Date) - $start).TotalSeconds -lt $Seconds) {
    $pids = (Get-Process $targets -ErrorAction SilentlyContinue).Id

    if ($pids) {
        Get-NetTCPConnection -ErrorAction SilentlyContinue |
            Where-Object { $pids -contains $_.OwningProcess } |
            ForEach-Object {
                $k = "TCP $($_.RemoteAddress):$($_.RemotePort) [$($_.State)] via pid=$($_.OwningProcess)"
                if (-not $seen.ContainsKey($k)) { $seen[$k] = 1; "[{0:HH:mm:ss}] {1}" -f (Get-Date), $k | Tee-Object -Append -FilePath $log }
            }
        Get-NetUDPEndpoint -ErrorAction SilentlyContinue |
            Where-Object { $pids -contains $_.OwningProcess } |
            ForEach-Object {
                $k = "UDP $($_.LocalAddress):$($_.LocalPort) via pid=$($_.OwningProcess)"
                if (-not $seen.ContainsKey($k)) { $seen[$k] = 1; "[{0:HH:mm:ss}] {1}" -f (Get-Date), $k | Tee-Object -Append -FilePath $log }
            }
    }

    if ($All) {
        Get-NetTCPConnection -State Established -ErrorAction SilentlyContinue |
            Where-Object { $_.RemoteAddress -notin @('127.0.0.1', '::1', '0.0.0.0', '::') } |
            ForEach-Object {
                $p = (Get-Process -Id $_.OwningProcess -ErrorAction SilentlyContinue).ProcessName
                if (-not $p) { $p = '?' }
                $k = "ALL $p -> $($_.RemoteAddress):$($_.RemotePort)"
                if (-not $seen.ContainsKey($k)) { $seen[$k] = 1; "[{0:HH:mm:ss}] {1}" -f (Get-Date), $k | Tee-Object -Append -FilePath $log }
            }
    }

    Start-Sleep -Milliseconds 500
}

"" | Tee-Object -Append -FilePath $log
"采样结束：目标进程共出现 {0} 条端点记录（0 条 = 期间完全没碰网络）" -f (
    ($seen.Keys | Where-Object { $_ -notlike 'ALL *' }).Count
) | Tee-Object -Append -FilePath $log
