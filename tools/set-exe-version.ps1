# 把 VERSIONINFO（版本资源）写进 exe：资源管理器“属性 → 详细信息”里就能看到
# 文件版本 / 产品版本 / 公司 / 描述，同时也是一些安装器、崩溃上报工具读取版本号的来源。
#
# 不依赖 Windows SDK（rc.exe）：直接用 kernel32 的 UpdateResource 覆盖 PE 里的 RT_VERSION。
# 先跑 set-exe-icon.ps1 再跑本脚本，两者都只改资源段，不会动代码/签名之外的任何东西。
#
# 用法：
#   powershell -ExecutionPolicy Bypass -File tools\set-exe-version.ps1 `
#       -Exe target\release\orangeWallpaper.exe -FileVersion 0.0.1.0
param(
  [string]$Exe = "target\release\orangeWallpaper.exe",
  [string]$FileVersion = "0.0.1.0",     # 四段：主.次.修订.构建
  [string]$ProductVersion = "",
  [string]$CompanyName = "orangeWallpaper",
  [string]$FileDescription = "桌面视频动态壁纸",
  [string]$ProductName = "orangeWallpaper",
  [string]$LegalCopyright = "Copyright (C) 2026 orangeWallpaper",
  [string]$OriginalFilename = "orangeWallpaper.exe",
  [string]$InternalName = "orangeWallpaper"
)
$ErrorActionPreference = "Stop"

if (-not $ProductVersion) { $ProductVersion = $FileVersion }

# 四段数字 → 两个 DWORD
function Convert-VersionToDwords([string]$v) {
    $p = ($v -split '\.')
    while ($p.Count -lt 4) { $p += '0' }
    $a = [int]$p[0]; $b = [int]$p[1]; $c = [int]$p[2]; $d = [int]$p[3]
    if ($a -gt 65535 -or $b -gt 65535 -or $c -gt 65535 -or $d -gt 65535) { throw "版本号每段必须 0-65535：$v" }
    $ms = [uint32]$a * 65536 + [uint32]$b
    $ls = [uint32]$c * 65536 + [uint32]$d
    return @($ms, $ls)
}
$fv = Convert-VersionToDwords $FileVersion
$pv = Convert-VersionToDwords $ProductVersion

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

public class VersionRes
{
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr BeginUpdateResource(string fileName, bool deleteExisting);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool UpdateResource(IntPtr h, IntPtr type, IntPtr name, ushort lang, byte[] data, int cb);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool EndUpdateResource(IntPtr h, bool discard);

    static byte[] W(string s) { return Encoding.Unicode.GetBytes(s + "\0"); }

    static void Pad(MemoryStream ms) { while (ms.Length % 4 != 0) ms.WriteByte(0); }

    // 通用节点：header(6) + 键名 + 可选值
    static byte[] Node(string key, ushort valueLength, ushort type, byte[] value, params byte[][] children)
    {
        using (var ms = new MemoryStream())
        {
            ms.Write(new byte[6], 0, 6);                 // 占位，稍后回填 wLength
            var k = W(key); ms.Write(k, 0, k.Length);
            Pad(ms);
            if (value != null && value.Length > 0) { ms.Write(value, 0, value.Length); Pad(ms); }
            foreach (var c in children) { ms.Write(c, 0, c.Length); }
            var buf = ms.ToArray();
            ushort len = (ushort)buf.Length;
            buf[0] = (byte)(len & 0xFF); buf[1] = (byte)(len >> 8);
            buf[2] = (byte)(valueLength & 0xFF); buf[3] = (byte)(valueLength >> 8);
            buf[4] = (byte)(type & 0xFF); buf[5] = (byte)(type >> 8);
            return buf;
        }
    }

    static byte[] Text(string key, string val) { var v = W(val); return Node(key, (ushort)v.Length, 1, v); }

    static byte[] FixedInfo(uint fileMS, uint fileLS, uint prodMS, uint prodLS)
    {
        using (var ms = new MemoryStream())
        using (var bw = new BinaryWriter(ms))
        {
            bw.Write((uint)0xFEEF04BD);   // dwSignature
            bw.Write((uint)0x00010000);   // dwStrucVersion
            bw.Write(fileMS); bw.Write(fileLS);
            bw.Write(prodMS); bw.Write(prodLS);
            bw.Write((uint)0x0000003F);   // dwFileFlagsMask
            bw.Write((uint)0);            // dwFileFlags
            bw.Write((uint)0x00040004);   // dwFileOS = VOS_NT_WINDOWS32
            bw.Write((uint)1);            // dwFileType = VFT_APP
            bw.Write((uint)0);            // dwFileSubtype
            bw.Write((uint)0); bw.Write((uint)0); // dwFileDate
            bw.Flush();
            return ms.ToArray();          // 52 字节
        }
    }

    public static void Apply(string file, uint fileMS, uint fileLS, uint prodMS, uint prodLS,
                             string company, string description, string fileVersion, string productName,
                             string productVersion, string copyright, string originalName, string internalName)
    {
        var strings = new List<byte[]>();
        strings.Add(Text("CompanyName", company));
        strings.Add(Text("FileDescription", description));
        strings.Add(Text("FileVersion", fileVersion));
        strings.Add(Text("InternalName", internalName));
        strings.Add(Text("LegalCopyright", copyright));
        strings.Add(Text("OriginalFilename", originalName));
        strings.Add(Text("ProductName", productName));
        strings.Add(Text("ProductVersion", productVersion));

        var table = Node("040904B0", 0, 1, null, strings.ToArray());        // 英语(美国) + Unicode
        var sfi   = Node("StringFileInfo", 0, 1, null, table);

        using (var ms = new MemoryStream())
        using (var bw = new BinaryWriter(ms))
        {
            bw.Write((ushort)0x0409); bw.Write((ushort)0x04B0); bw.Flush();  // Translation
            var translation = Node("Translation", 4, 0, ms.ToArray());
            var vfi = Node("VarFileInfo", 0, 1, null, translation);

            var root = Node("VS_VERSION_INFO", 52, 0, FixedInfo(fileMS, fileLS, prodMS, prodLS), sfi, vfi);

            IntPtr h = BeginUpdateResource(file, false);
            if (h == IntPtr.Zero) throw new Exception("BeginUpdateResource 失败，错误码 " + Marshal.GetLastWin32Error());
            bool ok = UpdateResource(h, (IntPtr)16, (IntPtr)1, 0x0409, root, root.Length); // 16 = RT_VERSION, 1 = 资源 ID
            int err = Marshal.GetLastWin32Error();
            if (!EndUpdateResource(h, false) || !ok)
                throw new Exception("UpdateResource/EndUpdateResource 失败，错误码 " + err);
        }
    }
}
'@

$exePath = (Resolve-Path $Exe).Path
[VersionRes]::Apply($exePath, [uint32]$fv[0], [uint32]$fv[1], [uint32]$pv[0], [uint32]$pv[1],
    $CompanyName, $FileDescription, $FileVersion, $ProductName, $ProductVersion,
    $LegalCopyright, $OriginalFilename, $InternalName)

$info = [System.Diagnostics.FileVersionInfo]::GetVersionInfo($exePath)
Write-Host "已写入版本资源: $(Split-Path $exePath -Leaf)  FileVersion=$($info.FileVersion)  ProductVersion=$($info.ProductVersion)  ProductName=$($info.ProductName)"
