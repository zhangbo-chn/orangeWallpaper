# 直接和 mpv 管道对话：查 pause / time-pos，验证命令是否真的生效
param([string]$PipeName = "")

function Ipc([string]$json) {
    $fs = New-Object System.IO.FileStream("\\.\pipe\$PipeName", [System.IO.FileMode]::Open, [System.IO.FileAccess]::ReadWrite)
    $bytes = [Text.Encoding]::UTF8.GetBytes($json + "`n")
    $fs.Write($bytes, 0, $bytes.Length); $fs.Flush()
    # 读到一行带 request_id 的回包为止
    $sr = New-Object System.IO.StreamReader($fs)
    $deadline = (Get-Date).AddSeconds(3)
    while ((Get-Date) -lt $deadline) {
        $task = $sr.ReadLineAsync()
        if ($task.Wait(700)) { $line = $task.Result } else { $line = $null }
        if ($null -ne $line -and $line -like '*"request_id"*') { $fs.Dispose(); return $line }
        if ($null -eq $line) { break }
    }
    $fs.Dispose(); return $null
}

if (-not $PipeName) {
    $PipeName = (Get-ChildItem \\.\pipe\ | Where-Object Name -like 'orangeWallpaper*' | Select-Object -First 1).Name
}
"管道: $PipeName"

function Pose([string]$id) {
    return (Ipc "{`"command`":[`"get_property`",`"time-pos`"],`"request_id`":$id}")
}

"暂停状态: " + (Ipc '{"command":["get_property","pause"],"request_id":1}')
"时间1: " + (Pose 2)
Start-Sleep -Seconds 1
"时间2: " + (Pose 3)

"下发 pause=true: " + (Ipc '{"command":["set_property","pause",true],"request_id":4}')
"暂停后状态: " + (Ipc '{"command":["get_property","pause"],"request_id":5}')
Start-Sleep -Milliseconds 400
"时间3(暂停中): " + (Pose 6)
Start-Sleep -Seconds 1
"时间4(暂停中): " + (Pose 7)

"下发 pause=false: " + (Ipc '{"command":["set_property","pause",false],"request_id":8}')
"继续后状态: " + (Ipc '{"command":["get_property","pause"],"request_id":9}')
Start-Sleep -Milliseconds 400
"时间5(继续后): " + (Pose 10)
Start-Sleep -Seconds 1
"时间6(继续后): " + (Pose 11)
