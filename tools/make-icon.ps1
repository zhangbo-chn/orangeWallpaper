# 把一张方形 PNG 转成 Windows 多尺寸 ICO（16~256，内嵌 PNG，Vista+ 支持）
# 用法： .\tools\make-icon.ps1 -Source "E:\Downloads\橙子壁纸icon设计.png" -Out ".\assets\app.ico"
param(
    [Parameter(Mandatory = $true)][string]$Source,
    [Parameter(Mandatory = $true)][string]$Out,
    [int[]]$Sizes = @(16, 20, 24, 32, 40, 48, 64, 128, 256)
)

Add-Type -AssemblyName System.Drawing

$N = 512   # 内部工作分辨率，足够 256px 图标

# ---------- 1) 读图并缩放到工作分辨率 ----------
$src = [System.Drawing.Image]::FromFile((Resolve-Path -LiteralPath $Source).Path)
$bmp = New-Object System.Drawing.Bitmap($N, $N, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.Clear([System.Drawing.Color]::White)
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
$g.DrawImage($src, 0, 0, $N, $N)
$g.Dispose(); $src.Dispose()

# ---------- 2) 圆角外侧白底泛洪成透明 ----------
$rect = New-Object System.Drawing.Rectangle(0, 0, $N, $N)
$data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadWrite, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
$stride = $data.Stride
$bytes = New-Object byte[] ($stride * $N)
[System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)

$visited = New-Object bool[] ($stride * $N)
$queue = New-Object System.Collections.Generic.Queue[int]
foreach ($p in @(@(0, 0), @(($N - 1), 0), @(0, ($N - 1)), @(($N - 1), ($N - 1)))) {
    $queue.Enqueue($p[1] * $stride + $p[0] * 4)
}
while ($queue.Count -gt 0) {
    $i = $queue.Dequeue()
    if ($visited[$i]) { continue }
    $visited[$i] = $true
    $b = $bytes[$i]; $gg = $bytes[$i + 1]; $r = $bytes[$i + 2]
    if (-not ($r -ge 238 -and $gg -ge 238 -and $b -ge 238)) { continue }
    $bytes[$i + 3] = 0
    $x = ($i % $stride) / 4; $y = [int]($i / $stride)
    if ($x -gt 0) { $queue.Enqueue($i - 4) }
    if ($x -lt ($N - 1)) { $queue.Enqueue($i + 4) }
    if ($y -gt 0) { $queue.Enqueue($i - $stride) }
    if ($y -lt ($N - 1)) { $queue.Enqueue($i + $stride) }
}
[System.Runtime.InteropServices.Marshal]::Copy($bytes, 0, $data.Scan0, $bytes.Length)
$bmp.UnlockBits($data)

# ---------- 3) 求内容外框（透明像素不算） ----------
$minX = $N; $minY = $N; $maxX = -1; $maxY = -1
for ($y = 0; $y -lt $N; $y++) {
    for ($x = 0; $x -lt $N; $x++) {
        if ($bytes[$y * $stride + $x * 4 + 3] -eq 0) { continue }
        if ($x -lt $minX) { $minX = $x }
        if ($y -lt $minY) { $minY = $y }
        if ($x -gt $maxX) { $maxX = $x }
        if ($y -gt $maxY) { $maxY = $y }
    }
}
if ($maxX -lt 0) { $minX = 0; $minY = 0; $maxX = $N - 1; $maxY = $N - 1 }

$side = [Math]::Max(($maxX - $minX + 1), ($maxY - $minY + 1))
$pad = [int]($side * 0.04)
$cx = [int](($minX + $maxX) / 2); $cy = [int](($minY + $maxY) / 2)
$half = [int]($side / 2) + $pad
$cropRect = New-Object System.Drawing.Rectangle(($cx - $half), ($cy - $half), ($half * 2), ($half * 2))

# ---------- 4) 逐尺寸渲染成 PNG ----------
$pngs = New-Object System.Collections.ArrayList
foreach ($s in $Sizes) {
    $ico = New-Object System.Drawing.Bitmap($s, $s, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g2 = [System.Drawing.Graphics]::FromImage($ico)
    $g2.Clear([System.Drawing.Color]::Transparent)
    $g2.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
    $g2.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g2.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g2.DrawImage($bmp, (New-Object System.Drawing.Rectangle(0, 0, $s, $s)), $cropRect, [System.Drawing.GraphicsUnit]::Pixel)
    $g2.Dispose()
    $ms = New-Object System.IO.MemoryStream
    $ico.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
    $ico.Dispose()
    [void]$pngs.Add(@($s, $ms.ToArray()))
    $ms.Dispose()
}
$bmp.Dispose()

# ---------- 5) 组装 ICO ----------
$msx = New-Object System.IO.MemoryStream
$bw = New-Object System.IO.BinaryWriter($msx)
$n = $pngs.Count
$bw.Write([UInt16]0); $bw.Write([UInt16]1); $bw.Write([UInt16]$n)
$offset = 6 + 16 * $n
foreach ($p in $pngs) {
    $dim = if ($p[0] -ge 256) { 0 } else { $p[0] }
    $bw.Write([Byte]$dim); $bw.Write([Byte]$dim); $bw.Write([Byte]0); $bw.Write([Byte]0)
    $bw.Write([UInt16]1); $bw.Write([UInt16]32)
    $bw.Write([UInt32]$p[1].Length); $bw.Write([UInt32]$offset)
    $offset += $p[1].Length
}
foreach ($p in $pngs) { $bw.Write($p[1]) }
$bw.Flush()

$abs = if ([System.IO.Path]::IsPathRooted($Out)) { $Out } else { Join-Path (Get-Location).Path $Out }
$dir = Split-Path -Parent $abs
if ($dir -and -not (Test-Path -LiteralPath $dir)) { New-Item -ItemType Directory -Path $dir -Force | Out-Null }
[System.IO.File]::WriteAllBytes($abs, $msx.ToArray())
$bw.Dispose(); $msx.Dispose()

$fi = Get-Item -LiteralPath $abs
"已生成: $($fi.FullName)  $([int]($fi.Length / 1024)) KB  尺寸: $($Sizes -join ',')  内容框: ($minX,$minY)-($maxX,$maxY)"
