# What the end-to-end test asks Windows itself (e2e/lib/system.mjs): is the window really on
# screen, what is really on the clipboard, what has File Explorer selected. It never asks Ithmo,
# and it never asks for anybody else's windows, or which one is in front.
#
# One JSON object a line in, one out. Only plain ASCII in this file: Windows PowerShell reads it
# in the system's old code page.
param([string]$Program = 'Ithmo')
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# What a password manager puts beside a password: keep it out of histories
$SECRET = 'ExcludeClipboardContentFromMonitorProcessing'
[Console]::InputEncoding = New-Object System.Text.UTF8Encoding $false
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false
Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public class Win {
  public long Handle { get; set; }
  public uint Id { get; set; }
  public string Title { get; set; }
  public string Class { get; set; }
  public bool Visible { get; set; }
  public bool Minimised { get; set; }
  public bool Maximised { get; set; }
  public bool Cloaked { get; set; }
  public bool Owned { get; set; }
  public bool Tool { get; set; }
  public int X { get; set; }
  public int Y { get; set; }
  public int W { get; set; }
  public int H { get; set; }
}

public static class Desk {
  [StructLayout(LayoutKind.Sequential)] struct Box { public int L, T, R, B; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string kind, string title);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint which);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box r);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, IntPtr l, uint flags, uint ms, out IntPtr answer);
  [DllImport("user32.dll")] static extern int GetMenuItemCount(IntPtr menu);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr menu, uint item, StringBuilder s, int n, uint flags);
  [DllImport("user32.dll")] static extern uint GetMenuState(IntPtr menu, uint item, uint flags);
  [DllImport("user32.dll")] static extern bool GetMenuItemRect(IntPtr h, IntPtr menu, uint item, out Box r);
  [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern IntPtr ILCreateFromPathW(string path);
  [DllImport("shell32.dll")] static extern void ILFree(IntPtr id);
  [DllImport("shell32.dll")] static extern int SHOpenFolderAndSelectItems(IntPtr folder, uint n, IntPtr[] items, uint flags);

  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string kind, string title);
  [DllImport("shell32.dll")] static extern IntPtr SHAppBarMessage(uint what, ref Bar bar);
  [StructLayout(LayoutKind.Sequential)] struct Bar { public int Size; public IntPtr Window; public uint Callback, Edge; public Box Area; public IntPtr Value; }

  static Desk() { SetProcessDPIAware(); }

  // The taskbar's upper edge at this moment, also while it slides
  public static int BarTop() {
    Box r;
    GetWindowRect(FindWindow("Shell_TrayWnd", null), out r);
    return r.T;
  }
  // "Automatically hide the taskbar", as in Windows' settings
  public static void BarHides(bool on) {
    var bar = new Bar { Window = FindWindow("Shell_TrayWnd", null), Value = new IntPtr(on ? 1 : 2) };
    bar.Size = Marshal.SizeOf(bar);
    SHAppBarMessage(0x0A, ref bar);
  }
  // (and a push downwards, as a hand gives it: that's what brings a hidden taskbar out)
  public static void Move(int x, int y) { SetCursorPos(x, y); mouse_event(0x0001u, 0, 1, 0, UIntPtr.Zero); }

  // Ithmo's own windows, and the file dialogs it has opened: looked up by the name of their kind, one
  // after the other. (Never the desktop's list; one of another program's by that name is passed over)
  public static List<Win> Of(HashSet<uint> pids) {
    var all = new List<Win>();
    foreach (string kind in new[] { "Tauri Window", "Window Class", "#32770" }) {
      IntPtr h = IntPtr.Zero;
      for (int i = 0; i < 64 && (h = FindWindowEx(IntPtr.Zero, h, kind, null)) != IntPtr.Zero; i++) {
        uint pid;
        GetWindowThreadProcessId(h, out pid);
        if (!pids.Contains(pid)) continue;
        var title = new StringBuilder(256);
        GetWindowText(h, title, 256);
        Box r;
        GetWindowRect(h, out r);
        int cloaked;
        DwmGetWindowAttribute(h, 14, out cloaked, 4);
        all.Add(new Win {
          Handle = h.ToInt64(), Id = pid, Title = title.ToString(), Class = kind,
          Visible = IsWindowVisible(h), Minimised = IsIconic(h), Maximised = IsZoomed(h), Cloaked = cloaked != 0,
          Owned = GetWindow(h, 4) != IntPtr.Zero, Tool = (GetWindowLong(h, -20) & 0x80) != 0,
          X = r.L, Y = r.T, W = r.R - r.L, H = r.B - r.T
        });
      }
    }
    return all;
  }

  // Every window of these processes that stands on its own, also those nobody ever sees: what a program
  // is asked with that's to close ("End task", taskkill). Looked up by the names of their kinds, again
  static readonly string[] OWN = { "Tauri Window", "Window Class", "Tao Thread Event Target", "tray_icon_app", "global_hotkey_app", "com.ithmo.desktop-sic" };
  public static List<object[]> Kinds(HashSet<uint> pids) {
    var all = new List<object[]>();
    foreach (string kind in OWN) {
      IntPtr h = IntPtr.Zero;
      for (int i = 0; i < 256 && (h = FindWindowEx(IntPtr.Zero, h, kind, null)) != IntPtr.Zero; i++) {
        uint pid;
        GetWindowThreadProcessId(h, out pid);
        if (pids.Contains(pid)) all.Add(new object[] { pid, kind, h.ToInt64() });
      }
    }
    return all;
  }
  // The menu of its icon beside the clock opens, as with a right click there. (An Ithmo that was ended by
  // force leaves its icon behind until the mouse comes by, so the icon that's found may be a dead one's)
  public static void TrayMenu(long h) { PostMessage(new IntPtr(h), 6002, IntPtr.Zero, new IntPtr(0x0205)); }

  // The windows of this kind that can be seen now: the taskbar, the drawer beside its clock, an open menu.
  // Looked up by the name of their kind, too
  public static long[] Shown(string kind) {
    var all = new List<long>();
    IntPtr h = IntPtr.Zero;
    for (int i = 0; i < 64 && (h = FindWindowEx(IntPtr.Zero, h, kind, null)) != IntPtr.Zero; i++) {
      int cloaked;
      DwmGetWindowAttribute(h, 14, out cloaked, 4);
      if (IsWindowVisible(h) && cloaked == 0) all.Add(h.ToInt64());
    }
    return all.ToArray();
  }

  // An open menu's lines, asked of the menu itself: name, can it be pressed, and its middle
  public static object[][] Lines(long window) {
    var all = new List<object[]>();
    IntPtr h = new IntPtr(window), menu;
    SendMessageTimeout(h, 0x01E1, IntPtr.Zero, IntPtr.Zero, 2, 2000, out menu);
    int n = GetMenuItemCount(menu);
    for (uint i = 0; i < n; i++) {
      var s = new StringBuilder(256);
      GetMenuString(menu, i, s, 256, 0x400);
      uint state = GetMenuState(menu, i, 0x400);
      Box r;
      if ((state & 0x800) != 0 || !GetMenuItemRect(IntPtr.Zero, menu, i, out r)) continue;
      all.Add(new object[] { s.ToString().Split('\t')[0].Replace("&", ""), (state & 3) == 0, (r.L + r.R) / 2, (r.T + r.B) / 2 });
    }
    return all.ToArray();
  }

  // What the taskbar and a dialog's own frame send
  public static void Minimise(long h) { PostMessage(new IntPtr(h), 0x0112, new IntPtr(0xF020), IntPtr.Zero); }
  public static void Restore(long h) { PostMessage(new IntPtr(h), 0x0112, new IntPtr(0xF120), IntPtr.Zero); }
  public static void Place(long h, int x, int y, int w, int t) { SetWindowPos(new IntPtr(h), IntPtr.Zero, x, y, w, t, 0x0014); }
  // (where it is and what's in front stays as it is)
  public static void Size(long h, int w, int t) { SetWindowPos(new IntPtr(h), IntPtr.Zero, 0, 0, w, t, 0x0016); }
  public static void Close(long h) { PostMessage(new IntPtr(h), 0x0010, IntPtr.Zero, IntPtr.Zero); }

  // What Windows sends to every window when it shuts down, restarts or logs out: may it, and then that it
  // does. (It waits five seconds for each answer. A program that has ended doesn't answer the second one)
  public static void AskSession(long[] windows) {
    IntPtr answer;
    foreach (long h in windows) SendMessageTimeout(new IntPtr(h), 0x0011, IntPtr.Zero, IntPtr.Zero, 2, 5000, out answer);
  }
  // (`ends` false: somebody stopped the shutdown)
  public static void TellSession(long[] windows, bool ends) {
    IntPtr answer;
    foreach (long h in windows) SendMessageTimeout(new IntPtr(h), 0x0016, new IntPtr(ends ? 1 : 0), IntPtr.Zero, 2, 5000, out answer);
  }

  // How any program has File Explorer show a file
  public static void Reveal(string path) {
    IntPtr folder = ILCreateFromPathW(System.IO.Path.GetDirectoryName(path)), item = ILCreateFromPathW(path);
    int failed = SHOpenFolderAndSelectItems(folder, 1, new[] { item }, 0);
    ILFree(item);
    ILFree(folder);
    if (failed != 0) Marshal.ThrowExceptionForHR(failed);
  }

  // On top of the others, then a click on its frame: somebody works there now
  public static void WorkIn(long window) {
    var h = new IntPtr(window);
    foreach (int after in new[] { -1, -2 }) SetWindowPos(h, new IntPtr(after), 0, 0, 0, 0, 0x0013);
    Box r;
    GetWindowRect(h, out r);
    Click((r.L + r.R) / 2, r.T + 12, false);
  }

  [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] static extern IntPtr SendText(IntPtr h, uint m, IntPtr w, string text);
  [DllImport("user32.dll", CharSet = CharSet.Unicode, EntryPoint = "SendMessageW")] static extern IntPtr GetText(IntPtr h, uint m, IntPtr w, StringBuilder text);
  // The words in a plain message box
  public static string Says(long box) {
    var all = new StringBuilder();
    IntPtr h = IntPtr.Zero;
    while ((h = FindWindowEx(new IntPtr(box), h, "Static", null)) != IntPtr.Zero) {
      var text = new StringBuilder(1024);
      GetText(h, 0x000D, new IntPtr(1024), text);
      all.Append(text);
    }
    return all.ToString();
  }
  // Is this one of ours one of those that stay above all ordinary windows?
  public static bool StaysAbove(long h) { return (GetWindowLong(new IntPtr(h), -20) & 0x8) != 0; }
  public static void Type(long h, string text) { SendText(new IntPtr(h), 0x000C, IntPtr.Zero, text); }

  // Pressed together, wherever the keyboard is: what a global shortcut listens to
  public static void Keys(int[] codes) {
    foreach (int c in codes) { keybd_event((byte)c, 0, 0, UIntPtr.Zero); System.Threading.Thread.Sleep(40); }
    Array.Reverse(codes);
    foreach (int c in codes) keybd_event((byte)c, 0, 2, UIntPtr.Zero);
  }

  public static void Click(int x, int y, bool right) {
    SetCursorPos(x, y);
    System.Threading.Thread.Sleep(120);
    mouse_event(right ? 0x0008u : 0x0002u, 0, 0, 0, UIntPtr.Zero);
    System.Threading.Thread.Sleep(60);
    mouse_event(right ? 0x0010u : 0x0004u, 0, 0, 0, UIntPtr.Zero);
  }
}
'@

function Pids {
  $ids = New-Object 'System.Collections.Generic.HashSet[uint32]'
  Get-Process -Name $Program -ErrorAction SilentlyContinue | ForEach-Object { [void]$ids.Add([uint32]$_.Id) }
  , $ids
}

# Every Ithmo that runs: its big window (is it on screen, and where), how many of those and how many icons
# beside the clock it has, and the kinds of all its windows
function Ithmos {
  $ids = Pids
  $windows = [Desk]::Of($ids)
  $kinds = [Desk]::Kinds($ids)
  $listening = @([Net.NetworkInformation.IPGlobalProperties]::GetIPGlobalProperties().GetActiveTcpListeners() | Where-Object { $_.Port -eq 47920 }).Count -gt 0
  $all = @(foreach ($id in $ids) {
      $its = @($kinds | Where-Object { $_[0] -eq $id })
      $main = @($its | Where-Object { $_[1] -eq 'Tauri Window' -or $_[1] -eq 'Window Class' } | ForEach-Object { $h = $_[2]; $windows | Where-Object { $_.Handle -eq $h -and $_.Title -eq $Program -and -not $_.Tool -and $_.W -gt 100 } })
      $shown = @($main | Where-Object { $_.Visible -and -not $_.Cloaked -and -not $_.Minimised })
      $w = if ($shown.Count) { $shown[0] } else { $null }
      @{ id = [int]$id; windows = $main.Count; shown = $shown.Count; icons = @($its | Where-Object { $_[1] -eq 'tray_icon_app' }).Count
        kinds = @($its | ForEach-Object { $_[1] }); at = $(if ($w) { @{ x = $w.X; y = $w.Y; w = $w.W; h = $w.H } } else { $null }) }
    })
  @{ all = $all; port = $listening }
}

function Windows {
  $ids = New-Object 'System.Collections.Generic.HashSet[uint32]'
  Get-Process -Name $Program -ErrorAction SilentlyContinue | ForEach-Object { [void]$ids.Add([uint32]$_.Id) }
  , @([Desk]::Of($ids))
}

# The icon beside the clock, as a screen reader finds it (in the overflow, perhaps)
function TrayIcon {
  $all = [System.Windows.Automation.TreeScope]::Descendants
  $button = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Button)
  # (the drawer only while it's open: what's in it can't be pressed before)
  $named = 'Shell_TrayWnd', 'NotifyIconOverflowWindow', 'TopLevelWindowForOverflowXamlIsland' | ForEach-Object { [Desk]::Shown($_) }
  foreach ($h in $named) {
    $bar = [System.Windows.Automation.AutomationElement]::FromHandle([IntPtr][long]$h)
    foreach ($b in $bar.FindAll($all, $button)) {
      [pscustomobject]@{ bar = $bar.Current.ClassName; name = $b.Current.Name; class = $b.Current.ClassName; at = $b.Current.BoundingRectangle; it = $b }
    }
  }
}

# The file dialog that Ithmo has opened, as a screen reader finds it: the line for a name, its key, and the list
# of what's in the folder
$AE = [System.Windows.Automation.AutomationElement]
function Dialog {
  $all = Windows
  $w = $all | Where-Object { $_.Class -eq '#32770' -and $_.Visible } | Select-Object -First 1
  if (-not $w) { throw 'there is no file dialog' }
  $AE::FromHandle([IntPtr][long]$w.Handle)
}
function Part($in, $property, $value) {
  $found = $in.FindFirst([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition $property, $value))
  if (-not $found) { throw "it has no $value" }
  $found
}
function DialogItems {
  $list = Part (Dialog) $AE::ClassNameProperty 'UIItemsView'
  $kind = New-Object System.Windows.Automation.PropertyCondition $AE::ControlTypeProperty, ([System.Windows.Automation.ControlType]::ListItem)
  @($list.FindAll([System.Windows.Automation.TreeScope]::Descendants, $kind))
}
# (Windows may show a file's name without its ending)
function DialogItem($name) {
  $it = DialogItems | Where-Object { $_.Current.Name -eq $name -or "$name".StartsWith("$($_.Current.Name).") } | Select-Object -First 1
  if (-not $it) { throw "'$name' is not in the file dialog's list: $((DialogItems | ForEach-Object { $_.Current.Name }) -join ', ')" }
  $it
}
# A part of the dialog by its number and its class: the files in the list are numbered, too
function Numbered($id, $class) {
  $by = New-Object System.Windows.Automation.PropertyCondition $AE::AutomationIdProperty, $id
  $all = (Dialog).FindAll([System.Windows.Automation.TreeScope]::Descendants, $by)
  $it = $all | Where-Object { $_.Current.ClassName -eq $class } | Select-Object -First 1
  if (-not $it) { throw "it has no $class with the number ${id}: $(($all | ForEach-Object { $_.Current.ClassName }) -join ', ')" }
  $it
}
# Its own key: Add, Open
function DialogKey {
  $r = (Numbered '1' 'Button').Current.BoundingRectangle
  [Desk]::Click([int]($r.X + $r.Width / 3), [int]($r.Y + $r.Height / 2), $false)
}

# Ithmo's entry in Windows' list of what starts at login, for everybody or for this person
$RUN = 'Software\Microsoft\Windows\CurrentVersion\Run'
$APPROVED = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
function LoginEntry {
  foreach ($root in 'HKLM:', 'HKCU:') {
    $line = (Get-ItemProperty -LiteralPath "$root\$RUN" -ErrorAction SilentlyContinue).$Program
    if ($line) { return @{ root = $root; line = $line; said = (Get-ItemProperty -LiteralPath "$root\$APPROVED" -ErrorAction SilentlyContinue).$Program } }
  }
}

function Answer($ask) {
  switch ($ask.do) {
    'windows' { return @{ windows = (Windows) } }
    'ithmos' { return (Ithmos) }
    # What "End task" and taskkill begin with: every window of that Ithmo is asked to close (`kind`: only this one)
    'ask to close' {
      $one = New-Object 'System.Collections.Generic.HashSet[uint32]'
      [void]$one.Add([uint32]$ask.of)
      $its = @([Desk]::Kinds($one) | Where-Object { -not $ask.kind -or $_[1] -eq $ask.kind })
      foreach ($w in $its) { [Desk]::Close([long]$w[2]) }
      return @{ asked = @($its | ForEach-Object { $_[1] }) }
    }
    # What's in its list now, and the words on its key
    'dialog' { return @{ items = @(DialogItems | ForEach-Object { $_.Current.Name }); key = (Numbered '1' 'Button').Current.Name } }
    'dialog goes to' {
      # (an old kind of control: it's told by a message, a screen reader's way in isn't there)
      [Desk]::Type((Numbered '1148' 'Edit').Current.NativeWindowHandle, [string]$ask.path)
      DialogKey
      return @{}
    }
    'dialog mark' {
      $first = $true
      foreach ($name in $ask.names) {
        $one = (DialogItem $name).GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern)
        if ($first) { $one.Select() } else { $one.AddToSelection() }
        $first = $false
      }
      Start-Sleep -Milliseconds 400
      return @{}
    }
    'dialog key' { DialogKey; return @{} }
    # What's marked in its list now
    'dialog marked' { return @{ names = @(DialogItems | Where-Object { $_.GetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern).Current.IsSelected } | ForEach-Object { $_.Current.Name }) } }
    # Typed into its line, and its key isn't pressed
    'dialog type' { [Desk]::Type((Numbered '1148' 'Edit').Current.NativeWindowHandle, [string]$ask.text); return @{} }
    # The keyboard is on this one in its list
    'dialog focus' { (DialogItem ([string]$ask.name)).SetFocus(); Start-Sleep -Milliseconds 200; return @{} }
    # What a plain message box of Ithmo's says, and whether it stays above the other windows
    'message' { return @{ says = [Desk]::Says([long]$ask.handle); above = [Desk]::StaysAbove([long]$ask.handle) } }
    'dialog open' {
      $r = (DialogItem ([string]$ask.name)).Current.BoundingRectangle
      foreach ($i in 1, 2) { [Desk]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2), $false) }
      return @{}
    }
    # Its window in front, a click on the program in its list, and Del: "End task"
    'task manager' {
      $h = [Desk]::Shown('TaskManagerWindow')
      if (-not $h.Count) { throw 'Task Manager has no window' }
      [Desk]::WorkIn($h[0])
      Start-Sleep -Milliseconds 700
      $r = (Part ($AE::FromHandle([IntPtr][long]$h[0])) $AE::NameProperty ([string]$ask.name)).Current.BoundingRectangle
      [Desk]::Click([int]($r.X + [Math]::Min(60, $r.Width / 2)), [int]($r.Y + $r.Height / 2), $false)
      Start-Sleep -Milliseconds 500
      [Desk]::Keys(@(0x2E))
      return @{}
    }
    'login entry' {
      $e = LoginEntry
      return @{ line = $e.line; off = [bool]($e.said -and ($e.said[0] % 2)) }
    }
    # As versions up to beta.5 wrote it
    'login entry is' { $e = LoginEntry; Set-ItemProperty -LiteralPath "$($e.root)\$RUN" -Name $Program -Value ([string]$ask.line); return @{} }
    # "Disable" in Task Manager: a 3, and since when
    'login entry off' {
      $e = LoginEntry
      if (-not (Test-Path "$($e.root)\$APPROVED")) { New-Item -Path "$($e.root)\$APPROVED" -Force | Out-Null }
      $since = [BitConverter]::GetBytes([DateTime]::UtcNow.ToFileTimeUtc())
      New-ItemProperty -LiteralPath "$($e.root)\$APPROVED" -Name $Program -PropertyType Binary -Value ([byte[]](@(3, 0, 0, 0) + $since)) -Force | Out-Null
      return @{}
    }
    # A line, started as Windows does with what's in that list: handed over as it is, quotation marks or not
    'start line' {
      $made = Invoke-CimMethod -ClassName Win32_Process -MethodName Create -Arguments @{ CommandLine = [string]$ask.line }
      if ($made.ReturnValue) { throw "Windows couldn't start it: $($made.ReturnValue)" }
      return @{ id = $made.ProcessId }
    }
    'end session' {
      $its = Pids
      $clock = [Diagnostics.Stopwatch]::StartNew()
      $all = [long[]]@([Desk]::Kinds($its) | ForEach-Object { $_[2] })
      [Desk]::AskSession($all)
      [Desk]::TellSession($all, $true)
      return @{ took = [int]$clock.ElapsedMilliseconds }
    }
    # The same in two steps: other programs may take their time, or stop it
    'session asks' { $its = Pids; [Desk]::AskSession([long[]]@([Desk]::Kinds($its) | ForEach-Object { $_[2] })); return @{} }
    'session tells' { $its = Pids; [Desk]::TellSession([long[]]@([Desk]::Kinds($its) | ForEach-Object { $_[2] }), [bool]$ask.ends); return @{} }
    'tray menu' {
      $one = New-Object 'System.Collections.Generic.HashSet[uint32]'
      [void]$one.Add([uint32]$ask.of)
      $its = @([Desk]::Kinds($one) | Where-Object { $_[1] -eq 'tray_icon_app' })
      if (-not $its.Count) { throw 'it has no icon beside the clock' }
      [Desk]::TrayMenu([long]$its[0][2])
      return @{}
    }
    # Is something drawn there? A window that nobody draws any more is one colour, black or its ground
    'colours' {
      $r = New-Object System.Drawing.Rectangle ([int]$ask.x), ([int]$ask.y), ([int]$ask.w), ([int]$ask.h)
      $bitmap = New-Object System.Drawing.Bitmap $r.Width, $r.Height
      $g = [System.Drawing.Graphics]::FromImage($bitmap)
      $g.CopyFromScreen($r.Location, [System.Drawing.Point]::Empty, $r.Size)
      $seen = @{}
      $black = 0; $all = 0
      for ($y = 60; $y -lt $r.Height - 12; $y += 4) {
        for ($x = 12; $x -lt $r.Width - 12; $x += 4) {
          $c = $bitmap.GetPixel($x, $y)
          $seen[$c.ToArgb()] = 1; $all++
          if ($c.R -lt 8 -and $c.G -lt 8 -and $c.B -lt 8) { $black++ }
        }
      }
      if ($ask.file) { $bitmap.Save([string]$ask.file, [System.Drawing.Imaging.ImageFormat]::Png) }
      $g.Dispose(); $bitmap.Dispose()
      return @{ colours = $seen.Count; black = [math]::Round(100 * $black / [math]::Max(1, $all)) }
    }
    'restore' { [Desk]::Restore([long]$ask.handle); return @{} }
    'minimise' { [Desk]::Minimise([long]$ask.handle); return @{} }
    'size' { [Desk]::Size([long]$ask.handle, [int]$ask.w, [int]$ask.h); return @{} }
    'place' { [Desk]::Place([long]$ask.handle, [int]$ask.x, [int]$ask.y, [int]$ask.w, [int]$ask.h); return @{} }
    'close' { [Desk]::Close([long]$ask.handle); return @{} }
    'move' { [Desk]::Move([int]$ask.x, [int]$ask.y); return @{} }
    'work in' { [Desk]::WorkIn([long]$ask.handle); return @{} }
    'taskbar' {
      if ($null -ne $ask.hides) { [Desk]::BarHides([bool]$ask.hides) }
      return @{ top = [Desk]::BarTop() }
    }
    'screen' {
      # Its size; with `w` and `h` it gets another one first
      if ($ask.w) { Set-DisplayResolution -Width $ask.w -Height $ask.h -Force | Out-Null; Start-Sleep -Milliseconds 1500 }
      $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
      return @{ x = $b.X; y = $b.Y; w = $b.Width; h = $b.Height }
    }
    'click' { [Desk]::Click([int]$ask.x, [int]$ask.y, [bool]$ask.right); return @{} }
    'keys' { [Desk]::Keys([int[]]$ask.codes); return @{} }
    'clipboard' {
      $files = @([System.Windows.Forms.Clipboard]::GetFileDropList() | ForEach-Object { [string]$_ })
      $text = if ([System.Windows.Forms.Clipboard]::ContainsText()) { [System.Windows.Forms.Clipboard]::GetText() } else { $null }
      $picture = if ([System.Windows.Forms.Clipboard]::ContainsImage()) { [System.Windows.Forms.Clipboard]::GetImage() } else { $null }
      $size = if ($picture) { @($picture.Width, $picture.Height) } else { $null }
      return @{ files = $files; text = $text; picture = $size; secret = [System.Windows.Forms.Clipboard]::ContainsData($SECRET) }
    }
    'copy' {
      if ($ask.files) {
        $list = New-Object System.Collections.Specialized.StringCollection
        $ask.files | ForEach-Object { [void]$list.Add([string]$_) }
        [System.Windows.Forms.Clipboard]::SetFileDropList($list)
        return @{}
      }
      $data = New-Object System.Windows.Forms.DataObject
      $data.SetText($(if ($ask.textOf) { [IO.File]::ReadAllText([string]$ask.textOf) } else { [string]$ask.text }))
      if ($ask.private) { $data.SetData($SECRET, (New-Object System.IO.MemoryStream (, [byte[]](0, 0, 0, 0)))) }
      [System.Windows.Forms.Clipboard]::SetDataObject($data, $true)
      return @{}
    }
    'folders' {
      $open = @((New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.FullName -like '*explorer.exe' } | ForEach-Object {
          @{ path = [string]$_.Document.Folder.Self.Path; selected = @($_.Document.SelectedItems() | ForEach-Object { [string]$_.Path }) }
        })
      return @{ folders = $open }
    }
    'open folder' { (New-Object -ComObject Shell.Application).Explore([string]$ask.path); return @{} }
    'reveal' { [Desk]::Reveal([string]$ask.path); return @{} }
    'work in folder' {
      $open = @((New-Object -ComObject Shell.Application).Windows() | Where-Object { $_.FullName -like '*explorer.exe' })
      # (over all of the screen: whatever is seen then has really come in front of it)
      $a = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
      [Desk]::Place([long]$open[0].HWND, $a.X, $a.Y, $a.Width, $a.Height)
      [Desk]::WorkIn([long]$open[0].HWND)
      return @{}
    }
    'close folders' {
      @((New-Object -ComObject Shell.Application).Windows()) | Where-Object { $_.FullName -like '*explorer.exe' } | ForEach-Object { $_.Quit() }
      return @{}
    }
    'tray' {
      $icons = @(TrayIcon | ForEach-Object {
          $x = [int]($_.at.X + $_.at.Width / 2); $y = [int]($_.at.Y + $_.at.Height / 2)
          @{ bar = $_.bar; name = $_.name; class = $_.class; x = $x; y = $y; free = -not $_.it.Current.IsOffscreen }
        })
      return @{ icons = $icons }
    }
    'menu' {
      # A native menu that's open: its items, and where they are
      $open = @([Desk]::Shown('#32768'))
      $items = @()
      foreach ($h in $open) {
        foreach ($i in [Desk]::Lines([long]$h)) { $items += @{ name = $i[0]; on = $i[1]; x = $i[2]; y = $i[3] } }
      }
      return @{ items = $items; menus = $open.Count }
    }
    'browser menu' {
      # A browser draws its menus itself: their lines, as Windows tells them to a screen reader
      Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
      $auto = [System.Windows.Automation.AutomationElement]
      $line = New-Object System.Windows.Automation.PropertyCondition($auto::ControlTypeProperty, [System.Windows.Automation.ControlType]::MenuItem)
      $items = @()
      foreach ($w in $auto::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)) {
        if ($w.Current.ClassName -notlike 'Chrome_WidgetWin*' -and $w.Current.ClassName -notlike 'Mozilla*') { continue }
        foreach ($i in $w.FindAll([System.Windows.Automation.TreeScope]::Descendants, $line)) {
          $r = $i.Current.BoundingRectangle
          if ($r.Width -gt 1 -and $r.Height -gt 1) { $items += @{ name = $i.Current.Name; x = [int]($r.X + $r.Width / 2); y = [int]($r.Y + $r.Height / 2) } }
        }
      }
      return @{ items = $items }
    }
    'picture' {
      # (all of the screen, or a piece of it)
      $b = if ($ask.w) { New-Object System.Drawing.Rectangle ([int]$ask.x), ([int]$ask.y), ([int]$ask.w), ([int]$ask.h) } else { [System.Windows.Forms.SystemInformation]::VirtualScreen }
      $bitmap = New-Object System.Drawing.Bitmap $b.Width, $b.Height
      $g = [System.Drawing.Graphics]::FromImage($bitmap)
      $g.CopyFromScreen($b.Location, [System.Drawing.Point]::Empty, $b.Size)
      $bitmap.Save([string]$ask.file, [System.Drawing.Imaging.ImageFormat]::Png)
      $g.Dispose(); $bitmap.Dispose()
      return @{}
    }
    'room' {
      # What the taskbar leaves of the screen
      $a = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
      return @{ x = $a.X; y = $a.Y; w = $a.Width; h = $a.Height }
    }
    'programs' { return @{ names = @(Get-Process | Select-Object -ExpandProperty ProcessName -Unique) } }
    default { throw "nobody knows how to do '$($ask.do)'" }
  }
}

[Console]::Out.WriteLine('{"ready":true}')
while ($null -ne ($line = [Console]::In.ReadLine())) {
  if (-not $line.Trim()) { continue }
  $ask = $line | ConvertFrom-Json
  try { $said = Answer $ask } catch { $said = @{ failed = "$($_.Exception.Message)" } }
  $said.id = $ask.id
  [Console]::Out.WriteLine(($said | ConvertTo-Json -Compress -Depth 6))
}
