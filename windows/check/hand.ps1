# Moves the real mouse and photographs the real screen, for check.mjs.
param([string]$what, [int]$x, [int]$y, [string]$file)
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$parts = @([Drawing.Point].Assembly.Location)
Add-Type -ReferencedAssemblies $parts @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class Hand {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] public static extern IntPtr FindWindow(string kind, string name);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr over, IntPtr after, string kind, string name);
  [StructLayout(LayoutKind.Sequential)] public struct About { public int size; public IntPtr window; public uint call, edge; public int left, top, right, bottom; public IntPtr more; }
  [DllImport("shell32.dll")] static extern UIntPtr SHAppBarMessage(uint what, ref About about);
  public static string Place() { var about = new About(); about.size = Marshal.SizeOf(about); var said = SHAppBarMessage(5, ref about); return IntPtr.Size * 8 + " bits: " + said + " " + about.left + "," + about.top + "," + about.right + "," + about.bottom; }
  delegate bool Each(IntPtr window, IntPtr nothing);
  [DllImport("user32.dll")] static extern bool EnumWindows(Each each, IntPtr nothing);
  public static string Titles() { var all = new StringBuilder(); EnumWindows((window, nothing) => { var text = new StringBuilder(300); if (IsWindowVisible(window) && GetWindowText(window, text, 300) > 0) all.Append(text).Append('|'); return true; }, IntPtr.Zero); return all.ToString(); }
  public static IntPtr Real() { var ours = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", "Kavra icons"); var next = FindWindowEx(IntPtr.Zero, IntPtr.Zero, "Shell_TrayWnd", null); return next == ours && ours != IntPtr.Zero ? FindWindowEx(IntPtr.Zero, next, "Shell_TrayWnd", null) : next; }
  [DllImport("user32.dll")] public static extern IntPtr GetKeyboardLayout(uint thread);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr LoadKeyboardLayout(string name, uint flags);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr window, IntPtr id);
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(System.Drawing.Point spot);
  [DllImport("user32.dll")] public static extern IntPtr GetAncestor(IntPtr window, uint which);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr window, StringBuilder text, int size);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr first, IntPtr second);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr window);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [StructLayout(LayoutKind.Sequential)] public struct Cursor { public int size, flags; public IntPtr shape; public int x, y; }
  [StructLayout(LayoutKind.Sequential)] public struct Blink { public uint size; public IntPtr window; public uint how, count, pause; }
  [DllImport("user32.dll")] public static extern bool FlashWindowEx(ref Blink blink);
  public static void Call(IntPtr window) { var blink = new Blink(); blink.size = (uint)Marshal.SizeOf(blink); blink.window = window; blink.how = 2; blink.count = 3; FlashWindowEx(ref blink); }
  [DllImport("user32.dll")] public static extern bool GetCursorInfo(ref Cursor cursor);
  public static int Shown() { var cursor = new Cursor(); cursor.size = Marshal.SizeOf(cursor); GetCursorInfo(ref cursor); return cursor.flags; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr window, StringBuilder text, int size);
}
"@
[void][Hand]::SetProcessDPIAware()
switch ($what) {
  'move' { [void][Hand]::SetCursorPos($x - 40, $y); Start-Sleep -Milliseconds 120; foreach ($step in 1..8) { [void][Hand]::SetCursorPos($x - 40 + 5 * $step, $y); Start-Sleep -Milliseconds 25 } }
  # Over something and away again at once, many times, as a hand that only passes by.
  'flick' { foreach ($step in 1..80) { [void][Hand]::SetCursorPos($x, $y); $clock = [Diagnostics.Stopwatch]::StartNew(); while ($clock.Elapsed.TotalMilliseconds -lt ($step % 16)) { }; [void][Hand]::SetCursorPos(300, 200); Start-Sleep -Milliseconds 5 } }
  'click' { [Hand]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Hand]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
  'right' { [Hand]::mouse_event(8, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Hand]::mouse_event(16, 0, 0, 0, [UIntPtr]::Zero) }
  'photo' { $size = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $map = New-Object Drawing.Bitmap $size.Width, $size.Height; $ink = [Drawing.Graphics]::FromImage($map); $ink.CopyFromScreen(0, 0, 0, 0, $map.Size); $map.Save($file) }
  # The one of Windows. Kavra keeps a window of the same class before it.
  'taskbar' { [Hand]::IsWindowVisible([Hand]::Real()) }
  'trap' { $text = New-Object Text.StringBuilder 300; [void][Hand]::GetWindowText([Hand]::FindWindow('Shell_TrayWnd', [NullString]::Value), $text, 300); $text.ToString() }
  # A program with an icon beside the clock and two windows. A click on the icon renames the first one, its menu the second one.
  'friend' {
    $icon = New-Object Windows.Forms.NotifyIcon; $map = New-Object Drawing.Bitmap 32, 32; $ink = [Drawing.Graphics]::FromImage($map); $ink.Clear('Transparent'); $ink.FillEllipse([Drawing.Brushes]::HotPink, 2, 2, 28, 28); $icon.Icon = [Drawing.Icon]::FromHandle($map.GetHicon()); $icon.Text = 'Kavra friend'
    $forms = foreach ($about in @(@('Kavra one', 'SteelBlue', 120), @('Kavra two', 'SeaGreen', 260))) { $form = New-Object Windows.Forms.Form; $form.Text = $about[0]; $form.BackColor = $about[1]; $form.StartPosition = 'Manual'; $form.Bounds = New-Object Drawing.Rectangle $about[2], $about[2], 420, 260; $word = New-Object Windows.Forms.Label; $word.Text = $about[0]; $word.Font = New-Object Drawing.Font 'Arial', 40; $word.ForeColor = 'White'; $word.AutoSize = $true; $word.Location = New-Object Drawing.Point 30, 70; $form.Controls.Add($word); $form.Show(); $form }
    $menu = New-Object Windows.Forms.ContextMenuStrip; $hello = $menu.Items.Add('Say hello'); $hello.Add_Click({ $forms[1].Text = 'Kavra menu' }); $icon.ContextMenuStrip = $menu; $icon.Add_MouseClick({ if ($_.Button -eq 'Left') { $forms[0].Text = 'Kavra clicked' } }); $icon.Add_MouseDoubleClick({ $forms[0].Text = 'Kavra twice' }); $icon.Visible = $true
    $end = (Get-Date).AddSeconds([int]$file); while ((Get-Date) -lt $end) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 20 }; $icon.Visible = $false
  }
  # A second language for the keyboard, and which one the window in front has.
  'tongues' { $all = Get-WinUserLanguageList; $all.Add('tr-TR'); Set-WinUserLanguageList $all -Force; [void][Hand]::LoadKeyboardLayout('0000041f', 128); ($all | ForEach-Object LanguageTag) -join ',' }
  'spoken' { '{0:x4}' -f ([Hand]::GetKeyboardLayout([Hand]::GetWindowThreadProcessId([Hand]::GetForegroundWindow(), [IntPtr]::Zero)).ToInt64() -band 0xffff) }
  'front' { $text = New-Object Text.StringBuilder 300; [void][Hand]::GetWindowText([Hand]::GetForegroundWindow(), $text, 300); $text.ToString() }
  'full' { $form = New-Object Windows.Forms.Form; $form.Text = 'A game'; $form.FormBorderStyle = 'None'; $form.BackColor = 'DarkGreen'; $form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $form.StartPosition = 'Manual'; $form.TopMost = $true; $form.Add_Shown({ $form.Activate() }); $clock = New-Object Windows.Forms.Timer; $clock.Interval = $x * 1000; $clock.Add_Tick({ $form.Close() }); $clock.Start(); [void]$form.ShowDialog() }
  'drag' { $to = $file.Split(',') | ForEach-Object { [int][double]$_ }; [void][Hand]::SetCursorPos($x, $y); Start-Sleep -Milliseconds 500; [Hand]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); foreach ($step in 1..20) { [void][Hand]::SetCursorPos($x + ($to[0] - $x) * $step / 20, $y + ($to[1] - $y) * $step / 20); Start-Sleep -Milliseconds 25 }; Start-Sleep -Milliseconds 300; [Hand]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
  'close' { [void][Hand]::PostMessage([Hand]::FindWindow([NullString]::Value, $file), 16, [IntPtr]::Zero, [IntPtr]::Zero) }
  'cost' { function Tree($id) { $id; Get-CimInstance Win32_Process -Filter "ParentProcessId=$id" | ForEach-Object { Tree $_.ProcessId } }; $all = @(Tree $x); $read = { $sum = 0; $memory = 0; foreach ($one in $all) { $p = Get-Process -Id $one -ErrorAction SilentlyContinue; if ($p) { $sum += $p.TotalProcessorTime.TotalMilliseconds; $memory += $p.PrivateMemorySize64 } }; $sum, $memory }; $one = & $read; Start-Sleep -Seconds $y; $two = & $read; $seen = 0; Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $all -contains $_.IDProcess } | ForEach-Object { $seen += $_.WorkingSetPrivate }; "{0:n1} MB as Task Manager counts, {1:n1} MB private, {2} processes, processor {3:n3}% of one core" -f ($seen / 1MB), ($two[1] / 1MB), $all.Count, (($two[0] - $one[0]) / $y / 10) }
  'web' { $all = @(Get-Process msedgewebview2, Kavra -ErrorAction SilentlyContinue | ForEach-Object Id); $seen = 0; Get-CimInstance Win32_PerfRawData_PerfProc_Process | Where-Object { $all -contains $_.IDProcess } | ForEach-Object { $seen += $_.WorkingSetPrivate }; [math]::Round($seen / 1MB) }
  'browsers' { Get-CimInstance Win32_Process | Where-Object { $_.Name -match 'kavra|msedgewebview2' -and $_.CommandLine -notmatch '--type=' } | ForEach-Object { "$($_.ParentProcessId)>$($_.ProcessId) $($_.CommandLine)".Substring(0, [Math]::Min(420, "$($_.ParentProcessId)>$($_.ProcessId) $($_.CommandLine)".Length)) } }
  'song' {
    # A player that says what it plays, with a picture. This computer has no loudspeaker, so nothing is heard.
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    [void][Windows.Media.Playback.MediaPlayer, Windows.Media.Playback, ContentType = WindowsRuntime]; [void][Windows.Storage.StorageFile, Windows.Storage, ContentType = WindowsRuntime]; [void][Windows.Storage.Streams.RandomAccessStreamReference, Windows.Storage.Streams, ContentType = WindowsRuntime]
    $task = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' } | Select-Object -First 1
    $wait = $task.MakeGenericMethod([Windows.Storage.StorageFile]).Invoke($null, @([Windows.Storage.StorageFile]::GetFileFromPathAsync($file))); $wait.Wait()
    $player = New-Object Windows.Media.Playback.MediaPlayer; $player.CommandManager.IsEnabled = $false; $all = $player.SystemMediaTransportControls
    $all.IsEnabled = $true; $all.IsPlayEnabled = $true; $all.IsPauseEnabled = $true; $all.IsNextEnabled = $true; $all.IsPreviousEnabled = $true
    $about = $all.DisplayUpdater; $about.Type = 'Music'; $about.MusicProperties.Title = 'Kavra song'; $about.MusicProperties.Artist = 'Nobody'; $about.Thumbnail = [Windows.Storage.Streams.RandomAccessStreamReference]::CreateFromFile($wait.Result); $about.Update()
    $all.PlaybackStatus = 'Playing'; $end = (Get-Date).AddSeconds($x); while ((Get-Date) -lt $end) { [Windows.Forms.Application]::DoEvents(); Start-Sleep -Milliseconds 50 }
    $all.PlaybackStatus = 'Stopped'; $player.Dispose()
  }
  'toast' {
    [void][Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]; [void][Windows.Data.Xml.Dom.XmlDocument, Windows.Data.Xml.Dom.XmlDocument, ContentType = WindowsRuntime]
    foreach ($text in @(@('Meeting', 'Moved to Tuesday at 14:00'), @('Build finished', 'All tests have passed'))) {
      $xml = New-Object Windows.Data.Xml.Dom.XmlDocument; $xml.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$($text[0])</text><text>$($text[1])</text></binding></visual></toast>")
      [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show((New-Object Windows.UI.Notifications.ToastNotification $xml))
    }
    Start-Sleep 2; 'sent'
  }
  'consent' {
    foreach ($root in 'HKLM:', 'HKCU:') { foreach ($end in '', '\NonPackaged') {
      $key = "$root\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener$end"
      if ($x -eq 1) { New-Item $key -Force -ErrorAction SilentlyContinue | Out-Null; Set-ItemProperty $key Value Allow }
      "$root$end=" + (Get-ItemProperty $key -ErrorAction SilentlyContinue).Value + ' ' + ((Get-ChildItem $key -ErrorAction SilentlyContinue | ForEach-Object { $_.PSChildName }) -join ',')
    } }
  }
  # Notepad wants attention, as a chat with a new message does.
  'call' { [Hand]::Call([Hand]::FindWindow('Notepad', [NullString]::Value)) }
  # Explorer breaks down, and Windows starts it again.
  'crash' { $old = (Get-Process explorer).Id; Stop-Process -Name explorer -Force; foreach ($second in 1..30) { Start-Sleep 1; if ([Hand]::Real() -ne [IntPtr]::Zero -and (Get-Process explorer -ErrorAction SilentlyContinue)) { break }; if ($second -eq 15) { Start-Process explorer } }; "after $second s, taskbar $([Hand]::Real())" }
  # Where the taskbar says it is, asked by a program.
  'place' { [Hand]::Place() }
  'titles' { [Hand]::Titles() }
  'windows' { (Get-Process | Where-Object { $_.MainWindowTitle } | ForEach-Object { $_.MainWindowTitle }) -join '|' }
  'at' { $kind = New-Object Text.StringBuilder 300; $spot = New-Object Drawing.Point $x, $y; $window = [Hand]::GetAncestor([Hand]::WindowFromPoint($spot), 2); [void][Hand]::GetClassName($window, $kind, 300); $kind.ToString() }
  # Win+Alt and a key, with Shift if the second number is 1.
  'chord' { $all = @(0x5B, 0x12) + $(if ($y) { 0x10 }) + $x; foreach ($one in $all) { [Hand]::keybd_event($one, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40 }; [array]::Reverse($all); foreach ($one in $all) { [Hand]::keybd_event($one, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 30 } }
  'key' { [Hand]::keybd_event($x, 0, 0, [UIntPtr]::Zero); [Hand]::keybd_event($x, 0, 2, [UIntPtr]::Zero) }
  # The Windows key with another one, and one that Kavra cannot hear, as over a program that runs as administrator.
  'with' { [Hand]::keybd_event(0x5B, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 60; [Hand]::keybd_event($x, 0, 0, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [Hand]::keybd_event($x, 0, 2, [UIntPtr]::Zero); Start-Sleep -Milliseconds 40; [Hand]::keybd_event(0x5B, 0, 2, [UIntPtr]::Zero) }
  'deaf' { $mark = [UIntPtr]::new([uint32]0x4b617672); [Hand]::keybd_event(0x5B, 0, 0, $mark); Start-Sleep -Milliseconds 60; [Hand]::keybd_event(0x5B, 0, 2, $mark) }
  'kind' { $kind = New-Object Text.StringBuilder 300; [void][Hand]::GetClassName([Hand]::GetForegroundWindow(), $kind, 300); $kind.ToString() }
  'sheet' { $map = New-Object Drawing.Bitmap 900, 300; $ink = [Drawing.Graphics]::FromImage($map); $ink.Clear('White'); $ink.DrawString('Kavra reads this', (New-Object Drawing.Font 'Arial', 60), [Drawing.Brushes]::Black, 40, 90); $map.Save($file) }
  'source' { $form = New-Object Windows.Forms.Form; $form.Text = 'Source'; $form.FormBorderStyle = 'None'; $form.BackColor = 'Orange'; $form.Bounds = New-Object Drawing.Rectangle 60, 60, 90, 90; $form.StartPosition = 'Manual'; $form.TopMost = $true; $form.Add_MouseDown({ $data = New-Object Windows.Forms.DataObject; $all = New-Object Collections.Specialized.StringCollection; $file.Split('|') | ForEach-Object { [void]$all.Add($_) }; $data.SetFileDropList($all); [void]$form.DoDragDrop($data, 'Copy'); $form.Close() }); $clock = New-Object Windows.Forms.Timer; $clock.Interval = 40000; $clock.Add_Tick({ $form.Close() }); $clock.Start(); [void]$form.ShowDialog() }
  'target' { $form = New-Object Windows.Forms.Form; $form.Text = 'Target'; $form.FormBorderStyle = 'None'; $form.BackColor = 'Purple'; $form.Bounds = New-Object Drawing.Rectangle 60, 60, 90, 90; $form.StartPosition = 'Manual'; $form.TopMost = $true; $form.AllowDrop = $true; $form.Add_DragEnter({ $_.Effect = 'Copy' }); $form.Add_DragDrop({ [IO.File]::WriteAllText($file, ($_.Data.GetData('FileDrop') -join '|')); $form.Close() }); $clock = New-Object Windows.Forms.Timer; $clock.Interval = 40000; $clock.Add_Tick({ $form.Close() }); $clock.Start(); [void]$form.ShowDialog() }
  'stay' { $form = New-Object Windows.Forms.Form; $form.Text = 'Kavra game'; $form.Bounds = New-Object Drawing.Rectangle 500, 120, 300, 200; $form.StartPosition = 'Manual'; $form.Add_FormClosing({ $_.Cancel = $true }); [void]$form.ShowDialog() }
  'type' { [Windows.Forms.SendKeys]::SendWait($file) }
  'cursor' { [Hand]::Shown() }
  'area' { $size = [Windows.Forms.Screen]::PrimaryScreen; "$($size.Bounds.Height) $($size.WorkingArea.Height)" }
}
