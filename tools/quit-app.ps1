# 通过托盘菜单"退出"关闭正在运行的实例（避免 Stop-Process 需要确认）
Add-Type -TypeDefinition @'
using System;using System.Text;using System.Runtime.InteropServices;
public class KQuit {
 public delegate bool P(IntPtr h, IntPtr p);
 [StructLayout(LayoutKind.Sequential)] public struct RECT{public int L,T,R,B;}
 [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
 [DllImport("user32.dll")] public static extern bool EnumWindows(P cb, IntPtr p);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint dx,uint dy,uint d,UIntPtr e);
 public static IntPtr Host(uint pid){IntPtr f=IntPtr.Zero;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);if(wp!=pid)return true;var sb=new StringBuilder(128);GetClassName(h,sb,128);if(sb.ToString()=="orangeWallpaperHost"){f=h;return false;}return true;},IntPtr.Zero);return f;}
 public static IntPtr Menu(uint pid){IntPtr f=IntPtr.Zero;EnumWindows((h,p)=>{uint wp;GetWindowThreadProcessId(h,out wp);var sb=new StringBuilder(64);GetClassName(h,sb,64);if(wp==pid&&sb.ToString()=="#32768"&&IsWindowVisible(h)){f=h;return false;}return true;},IntPtr.Zero);return f;}
 public static void Click(int x,int y){SetCursorPos(x,y);mouse_event(0x0002,0,0,0,UIntPtr.Zero);mouse_event(0x0004,0,0,0,UIntPtr.Zero);}
}
'@
$p = Get-Process orangeWallpaper -ErrorAction SilentlyContinue
if (-not $p) { "没有在运行"; return }
$id = [uint32]$p.Id
$h = [KQuit]::Host($id)
[void][KQuit]::PostMessage($h, 0x8001, [IntPtr]::Zero, [IntPtr]0x0205)
Start-Sleep -Milliseconds 600
$w = [KQuit]::Menu($id)
if ($w -eq [IntPtr]::Zero) { "菜单没出现（先手动退出吧）"; return }
$r = New-Object KQuit+RECT
[void][KQuit]::GetWindowRect($w, [ref]$r)
[KQuit]::Click(($r.L + 40), ($r.B - 14))
Start-Sleep -Seconds 2
"已退出? " + (-not [bool](Get-Process orangeWallpaper -ErrorAction SilentlyContinue))
