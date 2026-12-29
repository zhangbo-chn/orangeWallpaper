# 把 assets\app.ico 写进 exe 的 PE 资源，让资源管理器/任务栏显示橙子图标
param(
  [string]$Exe = "target\release\orangeWallpaper.exe",
  [string]$Ico = "assets\app.ico"
)
$ErrorActionPreference = "Stop"
Set-Location $PSScriptRoot\..

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class Res {
  [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
  public static extern IntPtr BeginUpdateResource(string f, bool del);
  [DllImport("kernel32.dll",SetLastError=true)]
  public static extern bool UpdateResource(IntPtr h, IntPtr type, IntPtr name, ushort lang, byte[] data, int cb);
  [DllImport("kernel32.dll",SetLastError=true)]
  public static extern bool EndUpdateResource(IntPtr h, bool discard);
}
'@

$icoBytes = [IO.File]::ReadAllBytes((Resolve-Path $Ico))
$count = [BitConverter]::ToUInt16($icoBytes, 4)
$imgs = @()
for ($i = 0; $i -lt $count; $i++) {
    $o = 6 + 16 * $i
    $w = $icoBytes[$o]; $h = $icoBytes[$o + 1]; $cc = $icoBytes[$o + 2]; $rs = $icoBytes[$o + 3]
    $planes = [BitConverter]::ToUInt16($icoBytes, $o + 4)
    $bits = [BitConverter]::ToUInt16($icoBytes, $o + 6)
    $size = [BitConverter]::ToUInt32($icoBytes, $o + 8)
    $off = [BitConverter]::ToUInt32($icoBytes, $o + 12)
    $data = New-Object byte[] $size
    [Array]::Copy($icoBytes, $off, $data, 0, $size)
    $imgs += [pscustomobject]@{ w = $w; h = $h; cc = $cc; rs = $rs; planes = $planes; bits = $bits; data = $data }
}

# 组图标目录（ICONDIR + 每项 14 字节）
$grp = New-Object System.Collections.Generic.List[byte]
$grp.AddRange([byte[]](0, 0, 1, 0, [byte]$imgs.Count, 0))
for ($i = 0; $i -lt $imgs.Count; $i++) {
    $m = $imgs[$i]
    $grp.AddRange([byte[]](@($m.w, $m.h, $m.cc, $m.rs)))
    $grp.AddRange([BitConverter]::GetBytes([uint16]$m.planes))
    $grp.AddRange([BitConverter]::GetBytes([uint16]$m.bits))
    $grp.AddRange([BitConverter]::GetBytes([uint32]$m.data.Length))
    $grp.AddRange([BitConverter]::GetBytes([uint16]($i + 1)))
}

$exePath = (Resolve-Path $Exe).Path
$hU = [Res]::BeginUpdateResource($exePath, $false)
if ($hU -eq [IntPtr]::Zero) { throw "BeginUpdateResource 失败: $([Runtime.InteropServices.Marshal]::GetLastWin32Error())" }
$RT_ICON = [IntPtr]3; $RT_GROUP_ICON = [IntPtr]14
for ($i = 0; $i -lt $imgs.Count; $i++) {
    $name = [IntPtr]($i + 1)
    if (-not [Res]::UpdateResource($hU, $RT_ICON, $name, 0, $imgs[$i].data, $imgs[$i].data.Length)) { throw "写 RT_ICON 失败" }
}
$gb = $grp.ToArray()
if (-not [Res]::UpdateResource($hU, $RT_GROUP_ICON, [IntPtr]1, 0, $gb, $gb.Length)) { throw "写 RT_GROUP_ICON 失败" }
if (-not [Res]::EndUpdateResource($hU, $false)) { throw "EndUpdateResource 失败" }
"已写入 exe 图标: $exePath（$($imgs.Count) 个尺寸）"
