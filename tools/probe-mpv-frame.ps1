# 直接抓 mpv 自己的渲染窗口（不依赖桌面是否被挡），量化“画面是否在动”
param([int]$Hold = 0, [string]$OutDir = "C:\Users\evan_\AppData\Local\Temp")
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;using System.Text;using System.Runtime.InteropServices;
public class MPVW {
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
 [DllImport("user32.dll")] public static extern bool EnumWindows(P p, IntPtr l);
 public delegate bool P(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr h, P p, IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,UIntPtr e);
 [StructLayout(LayoutKind.Sequential)] public struct RECT{public int L,T,R,B;}
 public static string Cls(IntPtr h){var s=new StringBuilder(128);GetClassName(h,s,128);return s.ToString();}
 static System.Collections.Generic.List<IntPtr> hits = new System.Collections.Generic.List<IntPtr>();
 static void Walk(IntPtr parent, uint pid, string cls){
   EnumChildWindows(parent,(c,l)=>{
     uint wp; GetWindowThreadProcessId(c,out wp);
     if(wp==pid && Cls(c)==cls) hits.Add(c);
     Walk(c,pid,cls);
     return true;
   },IntPtr.Zero);
 }
 public static IntPtr FindByPid(uint pid,string cls){
   hits.Clear();
   EnumWindows((h,l)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp==pid&&Cls(h)==cls)hits.Add(h);Walk(h,pid,cls);return true;},IntPtr.Zero);
   return hits.Count>0 ? hits[0] : IntPtr.Zero;
 }
 public static IntPtr Host(uint pid){
   IntPtr found=IntPtr.Zero;
   EnumWindows((h,l)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp==pid&&Cls(h)=="orangeWallpaperHost"){found=h;return false;}return true;},IntPtr.Zero);
   return found;
 }
 public static IntPtr Menu(uint pid){
   IntPtr found=IntPtr.Zero;
   EnumWindows((h,l)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp==pid&&Cls(h)=="#32768"&&IsWindowVisible(h)){found=h;return false;}return true;},IntPtr.Zero);
   return found;
 }
 public static void Click(int x,int y){SetCursorPos(x,y);mouse_event(0x0002,0,0,0,UIntPtr.Zero);mouse_event(0x0004,0,0,0,UIntPtr.Zero);}
}
'@

$app = Get-Process orangeWallpaper -ErrorAction SilentlyContinue
if (-not $app) { "程序没在运行"; return }
$mpvProc = Get-Process mpv -ErrorAction SilentlyContinue
if (-not $mpvProc) { "mpv 没在运行"; return }
$mpvHwnd = [MPVW]::FindByPid([uint32]$mpvProc.Id, 'mpv')
"mpv 渲染窗口 = $mpvHwnd"
$r = New-Object MPVW+RECT; [void][MPVW]::GetWindowRect($mpvHwnd, [ref]$r)
"尺寸 $($r.R-$r.L) x $($r.B-$r.T)"

function Shot($path) {
    $bmp = New-Object System.Drawing.Bitmap(($r.R-$r.L), ($r.B-$r.T))
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $hdc = $g.GetHdc()
    $ok = [MPVW]::PrintWindow($mpvHwnd, $hdc, 2)
    $g.ReleaseHdc($hdc); $g.Dispose()
    if ($path) { $bmp.Save($path, [System.Drawing.Imaging.ImageFormat]::Png) }
    return $bmp
}
function Delta($a, $b) {
    [double]$d = 0; [int]$n = 0
    for ($x = 5; $x -lt $a.Width - 5; $x += 17) {
        for ($y = 5; $y -lt $a.Height - 5; $y += 17) {
            $p = $a.GetPixel($x, $y); $q = $b.GetPixel($x, $y)
            $d += ([math]::Abs($p.R - $q.R) + [math]::Abs($p.G - $q.G) + [math]::Abs($p.B - $q.B)); $n++
        }
    }
    return [math]::Round($d / $n / 3, 2)
}
$pid2 = [uint32]$app.Id
$host2 = [MPVW]::Host($pid2)

$s1 = Shot ""; Start-Sleep -Milliseconds 800; $s2 = Shot ""
"播放中：两次抓帧差 = " + (Delta $s1 $s2)
$s1.Dispose(); $s2.Dispose()

function Toggle {
    [void][MPVW]::PostMessage($host2, 0x8001, [IntPtr]::Zero, [IntPtr]0x0205)
    for ($i = 0; $i -lt 8; $i++) {
        Start-Sleep -Milliseconds 250
        $w = [MPVW]::Menu($pid2)
        if ($w -ne [IntPtr]::Zero) {
            $mr = New-Object MPVW+RECT
            [void][MPVW]::GetWindowRect($w, [ref]$mr)
            [MPVW]::Click(($mr.L + 40), ($mr.T + 12))
            Start-Sleep -Milliseconds 500
            return $true
        }
    }
    return $false
}

if (-not (Toggle)) { "菜单没弹出"; return }
$s1 = Shot ""; Start-Sleep -Milliseconds 800; $s2 = Shot ""
"暂停后：两次抓帧差(应≈0) = " + (Delta $s1 $s2)
$s1.Dispose(); $s2.Dispose()
if ($Hold -gt 0) { "停留 $Hold 秒..."; Start-Sleep -Seconds $Hold }

if (-not (Toggle)) { "第二次菜单没弹出"; return }
$s1 = Shot ""; Start-Sleep -Milliseconds 800; $s2 = Shot ""
"恢复后 0.8s：帧差(应>0.3) = " + (Delta $s1 $s2)
$s2.Save((Join-Path $OutDir "mpv-after-resume.png"), [System.Drawing.Imaging.ImageFormat]::Png)
$s1.Dispose(); $s2.Dispose()
$s1 = Shot ""; Start-Sleep -Seconds 2; $s2 = Shot ""
"恢复后 +2s：帧差(应>0.3) = " + (Delta $s1 $s2)
$s1.Dispose(); $s2.Dispose()
