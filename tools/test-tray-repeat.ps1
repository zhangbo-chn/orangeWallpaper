# 连续右键测试：菜单命令后，再右键还能不能弹出菜单（记录 PostMessage 结果）
param([int]$Reps = 3)

Add-Type -AssemblyName System.Windows.Forms
Add-Type -TypeDefinition @'
using System;using System.Text;using System.Runtime.InteropServices;
public class F {
 public delegate bool P(IntPtr h, IntPtr p);
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(P cb, IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 public static IntPtr Host(uint pid){IntPtr f=IntPtr.Zero;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp!=pid)return true;var sb=new StringBuilder(128);GetClassName(h,sb,128);if(sb.ToString()=="orangeWallpaperHost"){f=h;return false;}return true;},IntPtr.Zero);return f;}
 public static int Menus(uint pid){int c=0;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);var sb=new StringBuilder(64);GetClassName(h,sb,64);if(wp==pid&&sb.ToString()=="#32768"&&IsWindowVisible(h))c++;return true;},IntPtr.Zero);return c;}
}
'@

$proc = Get-Process orangeWallpaper -ErrorAction SilentlyContinue
if (-not $proc) { "程序没在运行"; return }
$id = [uint32]$proc.Id
$h = [F]::Host($id)
"host=$h"
for ($i = 1; $i -le $Reps; $i++) {
    [void][F]::SetCursorPos(1280, 700)
    $r = [F]::PostMessage($h, 0x8001, [IntPtr]::Zero, [IntPtr]0x0205)
    Start-Sleep -Milliseconds 900
    $m = [F]::Menus($id)
    "第 $i 次右键: post=$r 菜单数=$m"
    if ($m -eq 0) { break }
    [System.Windows.Forms.SendKeys]::SendWait("{ENTER}")
    Start-Sleep -Milliseconds 900
}
