Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing @"
using System; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms; using System.Diagnostics;
[StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
[StructLayout(LayoutKind.Sequential)] public struct Data { public int size; public IntPtr window; public uint call, edge; public Rect rc; public IntPtr l; }
[StructLayout(LayoutKind.Sequential)] public struct Copy { public IntPtr what; public int size; public IntPtr data; }
public delegate IntPtr Proc(IntPtr w, uint m, IntPtr a, IntPtr b);
[StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct Class { public uint style; public Proc proc; public int a, b; public IntPtr inst, icon, cursor, back; public string menu, name; }
public static class P {
  [DllImport("user32", SetLastError=true, CharSet=CharSet.Unicode)] public static extern ushort RegisterClassW(ref Class c);
  [DllImport("user32", SetLastError=true, CharSet=CharSet.Unicode)] public static extern IntPtr CreateWindowExW(uint ex, string c, string t, uint s, int x, int y, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr z);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr DefWindowProcW(IntPtr w, uint m, IntPtr a, IntPtr b);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
  [DllImport("user32", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessageTimeoutW(IntPtr w, uint m, IntPtr a, IntPtr b, uint f, uint t, out IntPtr r);
  [DllImport("user32")] public static extern bool SetWindowPos(IntPtr w, IntPtr a, int x, int y, int cx, int cy, uint f);
  [DllImport("user32")] public static extern bool ShowWindow(IntPtr w, int s);
  [DllImport("user32")] public static extern uint GetWindowThreadProcessId(IntPtr w, out uint id);
  [DllImport("shell32")] public static extern UIntPtr SHAppBarMessage(uint m, ref Data d);
  [DllImport("shlwapi", SetLastError=true)] public static extern IntPtr SHLockShared(IntPtr h, uint p);
  [DllImport("shlwapi")] public static extern bool SHUnlockShared(IntPtr p);
  [DllImport("user32")] public static extern bool DestroyWindow(IntPtr w);
  static Proc keep; public static IntPtr real, trap; public static bool talk = true;
  static IntPtr Hear(IntPtr w, uint m, IntPtr a, IntPtr b) {
    if (m != 0x4a) return DefWindowProcW(w, m, a, b);
    var c = (Copy)Marshal.PtrToStructure(b, typeof(Copy)); IntPtr r = IntPtr.Zero;
    if (c.what == IntPtr.Zero) { var s = new StringBuilder("   appbar " + c.size + ":"); for (int i = 0; i + 4 <= c.size; i += 4) s.Append(" " + Marshal.ReadInt32(c.data, i).ToString("x")); Console.WriteLine(s); }
    uint us = (uint)Process.GetCurrentProcess().Id, them; GetWindowThreadProcessId(real, out them);
    long h = c.what == IntPtr.Zero && c.size == 64 ? Marshal.ReadInt64(c.data, 48) : 0;
    if (h == 0) { SendMessageTimeoutW(real, m, a, b, 2, 4000, out r); return r; }
    var p = SHLockShared((IntPtr)h, us); Console.WriteLine("   locked " + p.ToString("x") + " of " + h.ToString("x") + " first " + (p == IntPtr.Zero ? "" : Marshal.ReadInt32(p).ToString()));
    if (p == IntPtr.Zero) return r;
    var next = SHAllocShared(p, 48, them); var copy = Marshal.AllocHGlobal(64); for (int i = 0; i < 64; i++) Marshal.WriteByte(copy, i, Marshal.ReadByte(c.data, i)); Marshal.WriteInt64(copy, 48, (long)next);
    if (pid) Marshal.WriteInt32(copy, 56, (int)them);
    c.data = copy; var box = Marshal.AllocHGlobal(Marshal.SizeOf(c)); Marshal.StructureToPtr(c, box, false); SendMessageTimeoutW(real, m, a, box, 2, 4000, out r);
    var back = SHLockShared(next, them); Console.WriteLine("   next " + next.ToString("x") + " answer " + r + " back " + (back != IntPtr.Zero)); if (back != IntPtr.Zero) { for (int i = 0; i < 48; i++) Marshal.WriteByte(p, i, Marshal.ReadByte(back, i)); SHUnlockShared(back); } SHFreeShared(next, them); SHUnlockShared(p); return r; }
  public static bool pid = false;
  [DllImport("shlwapi")] public static extern IntPtr SHAllocShared(IntPtr p, uint size, uint id);
  [DllImport("shlwapi")] public static extern bool SHFreeShared(IntPtr h, uint id);
  public static void Begin() { var ready = new ManualResetEvent(false); var t = new Thread(() => { real = FindWindowW("Shell_TrayWnd", null); keep = Hear; var c = new Class { proc = keep, name = "Shell_TrayWnd" }; RegisterClassW(ref c); trap = CreateWindowExW(0x08000088, "Shell_TrayWnd", "trap", 0x80000000, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); SetWindowPos(trap, (IntPtr)(-1), 0, 0, 0, 0, 0x13); ready.Set(); Application.Run(); }); t.IsBackground = true; t.Start(); ready.WaitOne(); Console.WriteLine("trap " + trap + " real " + real + " first " + FindWindowW("Shell_TrayWnd", null)); }
  public static ulong Bar(uint m, IntPtr w, int top) { var d = new Data(); d.size = Marshal.SizeOf(d); d.window = w; d.edge = 3; d.rc.L = 0; d.rc.R = 1024; d.rc.T = top; d.rc.B = 768; var r = SHAppBarMessage(m, ref d); Console.WriteLine("  ABM " + m + " > " + r + " rc " + d.rc.L + " " + d.rc.T + " " + d.rc.R + " " + d.rc.B + " window " + d.window); return (ulong)r; }
  public static ulong State(int s) { var d = new Data(); d.size = Marshal.SizeOf(d); d.window = real == IntPtr.Zero ? FindWindowW("Shell_TrayWnd", null) : real; d.l = (IntPtr)s; return (ulong)SHAppBarMessage(10, ref d); }
}
"@
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class A { [DllImport("user32")] public static extern bool SystemParametersInfoW(uint a, uint b, int[] r, uint f); public static string Area() { var r = new int[4]; SystemParametersInfoW(48, 0, r, 0); return string.Join(" ", r); } }
"@
function Area($why) { Start-Sleep -Milliseconds 1200; "$why : $([A]::Area())" }
$form = New-Object Windows.Forms.Form; $form.ShowInTaskbar = $false; $w = $form.Handle
Area 'start'; [void][P]::State(1); Area 'explorer hides itself'; [void][P]::ShowWindow([P]::FindWindowW('Shell_TrayWnd', [NullString]::Value), 0)
[void][P]::Bar(0, $w, 700); [void][P]::Bar(3, $w, 700); Area 'A: bar without a trap'
[void][P]::Bar(1, $w, 700); Area 'removed'
[P]::Begin(); foreach ($pidtoo in $false, $true) { [P]::pid = $pidtoo; "pid too: $pidtoo"
[void][P]::Bar(0, $w, 700); [void][P]::Bar(3, $w, 700); Area 'B: bar through the trap'
[void][P]::Bar(5, $w, 0); [void][P]::Bar(1, $w, 700); Area 'removed'
$code = @"
Add-Type 'using System; using System.Runtime.InteropServices; [StructLayout(LayoutKind.Sequential)] public struct Data { public int size; public IntPtr window; public uint call, edge; public int l, t, r, b; public IntPtr p; } public static class Q { [DllImport(\"shell32\")] public static extern UIntPtr SHAppBarMessage(uint m, ref Data d); }'
`$d = New-Object Data; `$d.size = 48; `$r = [Q]::SHAppBarMessage(5, [ref]`$d); \"other program: `$r place `$(`$d.l) `$(`$d.t) `$(`$d.r) `$(`$d.b)\"
"@
[IO.File]::WriteAllText("$pwd\other.ps1", $code.Replace('\"', '"')); powershell -NoProfile -ExecutionPolicy Bypass -File other.ps1; C:\Windows\SysWOW64\WindowsPowerShell\v1.0\powershell.exe -NoProfile -ExecutionPolicy Bypass -File other.ps1 }
[void][P]::ShowWindow([P]::trap, 0); [void][P]::SetWindowPos([P]::trap, [IntPtr]1, 0, 0, 0, 0, 0x13); "first now $([P]::FindWindowW('Shell_TrayWnd', [NullString]::Value)) trap $([P]::trap)"
Stop-Process -Name explorer -Force; Start-Sleep 8; $new = [P]::FindWindowW('Shell_TrayWnd', [NullString]::Value); "new explorer $new"; Area 'after the crash'
[void][P]::State(1); $d = [P]::FindWindowW('Shell_TrayWnd', [NullString]::Value); Area 'hides itself'
[void][P]::Bar(0, $w, 700); [void][P]::Bar(3, $w, 700); Area 'C: bar after a crash'
