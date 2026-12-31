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
  static Proc keep; public static IntPtr real, trap; public static bool talk = true; static Control pump;
  static IntPtr Hear(IntPtr w, uint m, IntPtr a, IntPtr b) {
    if (m != 0x4a) return DefWindowProcW(w, m, a, b);
    var c = (Copy)Marshal.PtrToStructure(b, typeof(Copy)); IntPtr r = IntPtr.Zero;
    if (c.what == IntPtr.Zero && talk) { var s = new StringBuilder("   appbar " + c.size + ":"); for (int i = 0; i + 4 <= c.size; i += 4) s.Append(" " + Marshal.ReadInt32(c.data, i).ToString("x"));
      int h = c.size >= 52 ? Marshal.ReadInt32(c.data, 48) : 0; if (h != 0) { foreach (var id in new uint[] { (uint)Process.GetCurrentProcess().Id }) { var p = SHLockShared((IntPtr)h, id); s.Append(" | lock48 by us " + (p != IntPtr.Zero)); if (p != IntPtr.Zero) SHUnlockShared(p); } } Console.WriteLine(s); }
    var ok = SendMessageTimeoutW(real, m, a, b, 2, 4000, out r); if (c.what == IntPtr.Zero && talk) Console.WriteLine("   sent " + ok + " answer " + r + " error " + Marshal.GetLastWin32Error()); return r; }
  public static void Trap() { var ready = new ManualResetEvent(false); var t = new Thread(() => { real = FindWindowW("Shell_TrayWnd", null); keep = Hear; var c = new Class { proc = keep, name = "Shell_TrayWnd" }; RegisterClassW(ref c); trap = CreateWindowExW(0x08000088, "Shell_TrayWnd", "trap", 0x80000000, 0, 0, 0, 0, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); SetWindowPos(trap, (IntPtr)(-1), 0, 0, 0, 0, 0x13); ready.Set(); Application.Run(); }); t.IsBackground = true; t.Start(); ready.WaitOne(); Console.WriteLine("trap " + trap + " real " + real + " first " + FindWindowW("Shell_TrayWnd", null)); }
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
[P]::Trap(); [void][P]::Bar(0, $w, 700); [void][P]::Bar(3, $w, 700); Area 'B: bar through the trap'
[void][P]::Bar(5, $w, 0); [void][P]::Bar(1, $w, 700); Area 'removed'
[void][P]::ShowWindow([P]::trap, 0); [void][P]::SetWindowPos([P]::trap, [IntPtr]1, 0, 0, 0, 0, 0x13); "first now $([P]::FindWindowW('Shell_TrayWnd', [NullString]::Value)) trap $([P]::trap)"
Stop-Process -Name explorer -Force; Start-Sleep 8; $new = [P]::FindWindowW('Shell_TrayWnd', [NullString]::Value); "new explorer $new"; Area 'after the crash'
[void][P]::State(1); $d = [P]::FindWindowW('Shell_TrayWnd', [NullString]::Value); Area 'hides itself'
[void][P]::Bar(0, $w, 700); [void][P]::Bar(3, $w, 700); Area 'C: bar after a crash'
