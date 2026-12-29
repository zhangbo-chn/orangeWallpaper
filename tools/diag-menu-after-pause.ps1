# 逐步诊断：右键菜单点暂停后，宿主线程是否还能收消息
Add-Type -TypeDefinition @'
using System;using System.Text;using System.Runtime.InteropServices;
public class H {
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
 public static bool Ping(IntPtr h, out long ms){
   var sw=System.Diagnostics.Stopwatch.StartNew();
   IntPtr r; var ok=SendMessageTimeout(h,0,IntPtr.Zero,IntPtr.Zero,0x0002,3000,out r);
   ms=sw.ElapsedMilliseconds; return ok!=IntPtr.Zero;
 }
}
'@
$proc = Get-Process orangeWallpaper; $id=[uint32]$proc.Id
$h = [H]::Host($id); "host=$h"
$ms=0; "初始 ping=" + [H]::Ping($h,[ref]$ms) + " (${ms}ms)"
[void][H]::SetCursorPos(1280,700)
"post1=" + [H]::PostMessage($h,0x8001,[IntPtr]::Zero,[IntPtr]0x0205)
Start-Sleep -Milliseconds 900
"菜单=" + [H]::Menus($id)
[H]::Click(1298,712)
Start-Sleep -Milliseconds 800
"菜单=" + [H]::Menus($id)
"暂停后 ping=" + [H]::Ping($h,[ref]$ms) + " (${ms}ms)"
"post2=" + [H]::PostMessage($h,0x8001,[IntPtr]::Zero,[IntPtr]0x0205)
Start-Sleep -Milliseconds 900
"菜单=" + [H]::Menus($id)
"post3(WM_TIMER探针)=" + [H]::PostMessage($h,0x0113,[IntPtr]1,[IntPtr]0)
Start-Sleep -Milliseconds 600
"再 ping=" + [H]::Ping($h,[ref]$ms) + " (${ms}ms)"
