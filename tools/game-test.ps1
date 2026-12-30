# Игровой режим на настоящей Windows: снимается ли скрытие от записи и возвращается ли потом.
$exe = "test\release\LEVIATHAN-Island.exe"
$f = "$env:LOCALAPPDATA\LEVIATHAN Island\log.txt"
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices;
public static class U {
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32.dll")] public static extern bool GetWindowDisplayAffinity(IntPtr h, out uint a);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern ushort RegisterClassW(ref WC c);
  [DllImport("user32.dll", CharSet=CharSet.Unicode, SetLastError=true)] static extern IntPtr CreateWindowExW(uint e, string c, string t, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr l);
  [DllImport("user32.dll")] public static extern bool DestroyWindow(IntPtr h);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] static extern IntPtr DefWindowProcW(IntPtr h, uint m, IntPtr w, IntPtr l);
  delegate IntPtr P(IntPtr h, uint m, IntPtr w, IntPtr l);
  static P proc = DefWindowProcW;
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] struct WC { public uint s; public P p; public int a, b; public IntPtr i, ic, cu, br; public string m, n; }
  public static IntPtr Unreal() { var c = new WC { p = proc, n = "UnrealWindow" }; RegisterClassW(ref c); return CreateWindowExW(0, "UnrealWindow", "game", 0x10CF0000, 100, 200, 640, 400, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); }
  public static uint A(IntPtr h) { uint a; return GetWindowDisplayAffinity(h, out a) ? a : 999; }
}
'@
function Pump($ms) { $t = [Environment]::TickCount + $ms; while ([Environment]::TickCount -lt $t) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 30 } }
$n = @(Get-Content $f -Encoding utf8).Count
$p = Start-Process $exe -PassThru
Pump 6000
$h = [U]::FindWindow([NullString]::Value, "LEVIATHAN Island")
$res = [ordered]@{ "без игры" = [U]::A($h) }
# обычное развёрнутое окно игрой не считается
$w = New-Object Windows.Forms.Form; $w.WindowState = "Maximized"; $w.Show(); $w.Activate(); [void][U]::SetForegroundWindow($w.Handle)
Pump 3000; $res["развёрнутое окно"] = [U]::A($h); $w.Close()
$g = New-Object Windows.Forms.Form; $g.FormBorderStyle = "None"; $g.StartPosition = "Manual"; $g.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$g.Show(); $g.Activate(); [void][U]::SetForegroundWindow($g.Handle)
Pump 3000; $front = [U]::GetForegroundWindow() -eq $g.Handle
$res["игра"] = [U]::A($h); $res["остров виден в игре"] = [U]::IsWindowVisible($h)
$g.WindowState = "Minimized"; Pump 3000; $res["игра свёрнута"] = [U]::A($h)
$g.Close(); $g.Dispose(); Pump 3000; $res["игру закрыли"] = [U]::A($h)
$u = [U]::Unreal(); [void][U]::SetForegroundWindow($u); Pump 3000; $res["игра в окне"] = [U]::A($h)
[void][U]::DestroyWindow($u); Pump 3000; $res["окно игры закрыли"] = [U]::A($h)
Stop-Process $p
"Окно игры впереди: $front"; $res
Get-Content $f -Encoding utf8 | Select-Object -Skip $n
if ($res["без игры"] -ne 17 -or $res["развёрнутое окно"] -ne 17 -or $res["игра"] -ne 0 -or $res["остров виден в игре"] -or $res["игра свёрнута"] -ne 0 -or $res["игру закрыли"] -ne 17 -or $res["игра в окне"] -ne 0 -or $res["окно игры закрыли"] -ne 17) { exit 1 }
