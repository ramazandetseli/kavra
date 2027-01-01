# The hands for across.mjs. It stays open and takes one order in each line, because a new PowerShell for each step of the mouse would be slow.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type @"
using System; using System.Text; using System.Runtime.InteropServices;
public static class Touch {
  [StructLayout(LayoutKind.Sequential)] public struct Spot { public int X, Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern void mouse_event(uint what, int x, int y, int data, UIntPtr more);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint what, UIntPtr more);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out Spot spot);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr window, int x, int y, int w, int h, bool draw);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int how);
  [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint key, uint how);
  [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int key);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, StringBuilder text, int most);
  [DllImport("user32.dll")] public static extern bool SystemParametersInfo(uint what, uint a, int[] b, uint c);
  public static string Where() { Spot s; GetCursorPos(out s); return s.X + " " + s.Y; }
  public static string Front() { var text = new StringBuilder(300); GetWindowText(GetForegroundWindow(), text, 300); return text.ToString(); }
  public static void Key(byte key, bool down) { keybd_event(key, (byte)MapVirtualKey(key, 0), down ? 0u : 2u, UIntPtr.Zero); }
}
"@
[void][Touch]::SetProcessDPIAware()
# A step of the mouse is a step on the screen, without getting faster.
[void][Touch]::SystemParametersInfo(4, 0, @(0, 0, 0), 0)
while ($null -ne ($line = [Console]::In.ReadLine())) {
  $word = $line.Split(' ')
  $said = try { switch ($word[0]) {
    'where' { [Touch]::Where() }
    'size' { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; "$($s.Width) $($s.Height)" }
    'set' { [void][Touch]::SetCursorPos([int]$word[1], [int]$word[2]) }
    'push' { [Touch]::mouse_event(1, [int]$word[1], [int]$word[2], 0, [UIntPtr]::Zero) }
    'mouse' { [Touch]::mouse_event([uint32]$word[1], 0, 0, [int]$word[2], [UIntPtr]::Zero) }
    'key' { [Touch]::Key([byte]$word[1], $word[2] -eq '1') }
    'down' { [Touch]::GetAsyncKeyState([int]$word[1]) -lt 0 }
    'front' { [Touch]::Front() }
    'text' { [Windows.Forms.Clipboard]::GetText() }
    'copy' { [Windows.Forms.Clipboard]::SetText($line.Substring(5)) }
    'picture' { $p = [Windows.Forms.Clipboard]::GetImage(); if ($p) { "$($p.Width)x$($p.Height) $(([Drawing.Bitmap]$p).GetPixel(5, 5).ToString())" } else { 'none' } }
    'paint' { $map = New-Object Drawing.Bitmap ([int]$word[1]), ([int]$word[2]); $ink = [Drawing.Graphics]::FromImage($map); $ink.Clear('Tomato'); [Windows.Forms.Clipboard]::SetImage($map) }
    'file' { $all = New-Object Collections.Specialized.StringCollection; [void]$all.Add($word[1]); [Windows.Forms.Clipboard]::SetFileDropList($all) }
    'secret' { $data = New-Object Windows.Forms.DataObject; $data.SetData('ExcludeClipboardContentFromMonitorProcessing', (New-Object IO.MemoryStream (, [byte[]](1, 0, 0, 0)))); $data.SetText('hunter2'); [Windows.Forms.Clipboard]::SetDataObject($data, $true) }
    'browser' { $p = Get-Process msedge, chrome -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowTitle } | Select-Object -First 1; if ($p) { [void][Touch]::ShowWindow($p.MainWindowHandle, 9); [void][Touch]::MoveWindow($p.MainWindowHandle, 120, 90, 700, 420, $true); [Touch]::Key(0x12, $true); [Touch]::Key(0x12, $false); [void][Touch]::SetForegroundWindow($p.MainWindowHandle); "$($p.ProcessName) $($p.MainWindowTitle)" } else { 'none: ' + ((Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { "$($_.ProcessName)=$($_.MainWindowTitle)" }) -join '; ') } }
    'tab' { $w = [Windows.Automation.AutomationElement]::FromHandle([Touch]::GetForegroundWindow()); $t = $w.FindFirst('Descendants', (New-Object Windows.Automation.PropertyCondition ([Windows.Automation.AutomationElement]::ControlTypeProperty), ([Windows.Automation.ControlType]::TabItem))); if ($t) { $r = $t.Current.BoundingRectangle; "$([int]($r.X + 40)) $([int]($r.Y + $r.Height / 2))" } else { 'none' } }
    'photo' { $s = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $map = New-Object Drawing.Bitmap $s.Width, $s.Height; [Drawing.Graphics]::FromImage($map).CopyFromScreen(0, 0, 0, 0, $map.Size); $map.Save($line.Substring(6)) }
  } } catch { "trouble: $_" }
  [Console]::Out.WriteLine((("$said" -replace "`r?`n", '\n') + ' <'))
}
