# 端到端：反复右键直到菜单出现 -> 真鼠标点第一项(暂停/继续) -> 立刻测 UI 线程是否还响应
param([int]$Rounds = 3, [int]$X = 1280, [int]$Y = 700)

Add-Type -TypeDefinition @'
using System;using System.Text;using System.Runtime.InteropServices;
public class K {
 public delegate bool P(IntPtr h, IntPtr p);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint f, uint t, out IntPtr r);
 [DllImport("user32.dll")] public static extern bool EnumWindows(P cb, IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,UIntPtr e);
 public static IntPtr Host(uint pid){IntPtr f=IntPtr.Zero;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp!=pid)return true;var sb=new StringBuilder(128);GetClassName(h,sb,128);if(sb.ToString()=="orangeWallpaperHost"){f=h;return false;}return true;},IntPtr.Zero);return f;}
 public static int Menus(uint pid){int c=0;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);var sb=new StringBuilder(64);GetClassName(h,sb,64);if(wp==pid&&sb.ToString()=="#32768"&&IsWindowVisible(h))c++;return true;},IntPtr.Zero);return c;}
 public static void Click(int x,int y){SetCursorPos(x,y);mouse_event(0x0002,0,0,0,UIntPtr.Zero);mouse_event(0x0004,0,0,0,UIntPtr.Zero);}
 public static long Ping(IntPtr h){var sw=System.Diagnostics.Stopwatch.StartNew();IntPtr r;SendMessageTimeout(h,0,IntPtr.Zero,IntPtr.Zero,0x0002,3000,out r);return sw.ElapsedMilliseconds;}
}
'@

$proc = Get-Process orangeWallpaper -ErrorAction SilentlyContinue
if (-not $proc) { "程序没在运行"; return }
$id = [uint32]$proc.Id
$h = [K]::Host($id)
"host=$h  启动时 ping=" + [K]::Ping($h) + "ms"

for ($r = 1; $r -le $Rounds; $r++) {
    $shown = $false
    for ($t = 1; $t -le 6; $t++) {
        [void][K]::SetCursorPos($X, $Y)
        [void][K]::PostMessage($h, 0x8001, [IntPtr]::Zero, [IntPtr]0x0205)
        Start-Sleep -Milliseconds 500
        if ([K]::Menus($id) -gt 0) { $shown = $true; break }
    }
    if (-not $shown) { "第 $r 轮: 菜单没出现（第 $t 次尝试后放弃）"; break }
    [K]::Click(($X + 18), ($Y + 12))
    Start-Sleep -Milliseconds 400
    $p1 = [K]::Ping($h)
    "第 $r 轮: 点第一项后 菜单剩余=" + [K]::Menus($id) + "  UI线程响应耗时=${p1}ms"
}
