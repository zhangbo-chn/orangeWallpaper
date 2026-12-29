# 只在“真正露出来的桌面”上量化画面运动：用 WindowFromPoint 过滤掉被窗口盖住的采样点
param([int]$Hold = 0, [int]$Samples = 60)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -TypeDefinition @'
using System;using System.Text;using System.Runtime.InteropServices;
public class WS {
 public delegate bool P(IntPtr h, IntPtr p);
 [StructLayout(LayoutKind.Sequential)] public struct POINT{public int X,Y;}
 [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(POINT p);
 [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr h, uint f);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool EnumWindows(P cb, IntPtr p);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,UIntPtr e);
 [StructLayout(LayoutKind.Sequential)] public struct RECT{public int L,T,R,B;}
 public static string Cls(IntPtr h){var s=new StringBuilder(128);GetClassName(h,s,128);return s.ToString();}
 public static IntPtr Host(uint pid){IntPtr f=IntPtr.Zero;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp!=pid)return true;if(Cls(h)=="orangeWallpaperHost"){f=h;return false;}return true;},IntPtr.Zero);return f;}
 public static IntPtr Menu(uint pid){IntPtr f=IntPtr.Zero;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp==pid&&Cls(h)=="#32768"&&IsWindowVisible(h)){f=h;return false;}return true;},IntPtr.Zero);return f;}
 public static void Click(int x,int y){SetCursorPos(x,y);mouse_event(0x0002,0,0,0,UIntPtr.Zero);mouse_event(0x0004,0,0,0,UIntPtr.Zero);}
 public static string Top(int x,int y){var p=new POINT();p.X=x;p.Y=y;var h=WindowFromPoint(p);return Cls(h);}
}
'@

$scr = [System.Windows.Forms.SystemInformation]::VirtualScreen

# 找露出来的桌面采样点（顶窗是壁纸/WorkerW/Progman/mpv）
$pts = @()
$step = 40
for ($x = $scr.Left + 40; $x -lt $scr.Right - 40; $x += $step) {
    for ($y = $scr.Top + 40; $y -lt $scr.Bottom - 120; $y += $step) {
        $c = [WS]::Top($x, $y)
        if ($c -eq 'mpv' -or $c -eq 'WorkerW' -or $c -eq 'Progman' -or $c -eq 'OrangeWallpaperRender' -or $c -eq 'SHELLDLL_DefView') {
            $pts += ,@($x, $y)
        }
    }
}
"露出来的桌面采样点: $($pts.Count) 个（步长 $step）"
if ($pts.Count -lt 10) { "几乎全被窗口盖住了，先把窗口挪开再测"; return }
if ($pts.Count -gt $Samples) {
    $pick = @(); $gap = [math]::Floor($pts.Count / $Samples)
    for ($i = 0; $i -lt $pts.Count; $i += $gap) { $pick += ,$pts[$i] }
    $pts = $pick
}
"实际取样: $($pts.Count) 个，例如 ($($pts[0][0]),$($pts[0][1]))"

function Grab {
    $bmp = New-Object System.Drawing.Bitmap($scr.Width, $scr.Height)
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($scr.Left, $scr.Top, 0, 0, $bmp.Size); $g.Dispose()
    return $bmp
}
function Delta($a, $b) {
    [double]$d = 0
    foreach ($p in $pts) {
        $u = $a.GetPixel($p[0] - $scr.Left, $p[1] - $scr.Top)
        $v = $b.GetPixel($p[0] - $scr.Left, $p[1] - $scr.Top)
        $d += ([math]::Abs($u.R - $v.R) + [math]::Abs($u.G - $v.G) + [math]::Abs($u.B - $v.B))
    }
    return [math]::Round($d / $pts.Count / 3, 2)
}

$proc = Get-Process orangeWallpaper -ErrorAction SilentlyContinue
if (-not $proc) { "程序没在运行"; return }
$id = [uint32]$proc.Id
$h = [WS]::Host($id)

function Toggle {
    [void][WS]::PostMessage($h, 0x8001, [IntPtr]::Zero, [IntPtr]0x0205)
    for ($i = 0; $i -lt 8; $i++) {
        Start-Sleep -Milliseconds 250
        $w = [WS]::Menu($id)
        if ($w -ne [IntPtr]::Zero) {
            $r = New-Object WS+RECT
            [void][WS]::GetWindowRect($w, [ref]$r)
            [WS]::Click(($r.L + 40), ($r.T + 12))
            Start-Sleep -Milliseconds 400
            return $true
        }
    }
    return $false
}

$a = Grab; Start-Sleep -Milliseconds 900; $b = Grab
"基线 0.9s 帧差 = " + (Delta $a $b); $a.Dispose(); $b.Dispose()

if (-not (Toggle)) { "菜单没弹出"; return }
Start-Sleep -Milliseconds 600
$a = Grab; Start-Sleep -Milliseconds 900; $b = Grab
"暂停后 0.9s 帧差(应≈0) = " + (Delta $a $b); $a.Dispose(); $b.Dispose()

if ($Hold -gt 0) { "停留 $Hold 秒..."; Start-Sleep -Seconds $Hold }

if (-not (Toggle)) { "第二次菜单没弹出"; return }
Start-Sleep -Milliseconds 600
$a = Grab; Start-Sleep -Milliseconds 900; $b = Grab
"恢复后 0.9s 帧差(应>0.3) = " + (Delta $a $b)
Start-Sleep -Milliseconds 1500
$c = Grab
"恢复后 2.4s 帧差(应>0.3) = " + (Delta $b $c)
$a.Dispose(); $b.Dispose(); $c.Dispose()
