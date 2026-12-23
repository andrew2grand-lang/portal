# What the end-to-end test asks Windows itself (e2e/lib/system.mjs): is the window really on
# screen, what is really on the clipboard, what has File Explorer selected. It never asks Ithmo.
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
  public string Title { get; set; }
  public string Class { get; set; }
  public bool Visible { get; set; }
  public bool Minimised { get; set; }
  public bool Maximised { get; set; }
  public bool Cloaked { get; set; }
  public bool Owned { get; set; }
  public bool Tool { get; set; }
  public bool Front { get; set; }
  public string Under { get; set; }
  public int X { get; set; }
  public int Y { get; set; }
  public int W { get; set; }
  public int H { get; set; }
}

public static class Desk {
  delegate bool Each(IntPtr h, IntPtr p);
  [StructLayout(LayoutKind.Sequential)] struct Box { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] struct Spot { public int X, Y; }
  [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr p);
  [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h);
  [DllImport("user32.dll")] static extern bool IsZoomed(IntPtr h);
  [DllImport("user32.dll")] static extern IntPtr GetWindow(IntPtr h, uint which);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out Box r);
  [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint flags);
  [DllImport("user32.dll")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] static extern void mouse_event(uint flags, int x, int y, uint data, UIntPtr extra);
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(Spot p);
  [DllImport("user32.dll")] static extern IntPtr GetAncestor(IntPtr h, uint how);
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

  public static List<Win> Of(HashSet<uint> pids) {
    var all = new List<Win>();
    var front = GetForegroundWindow();
    // (Windows lists them from the top one down. What's always on top, like the taskbar, is
    // nobody's window that somebody works in)
    string above = null;
    EnumWindows((h, p) => {
      uint pid;
      GetWindowThreadProcessId(h, out pid);
      var title = new StringBuilder(256);
      GetWindowText(h, title, 256);
      Box r;
      GetWindowRect(h, out r);
      int cloaked;
      DwmGetWindowAttribute(h, 14, out cloaked, 4);
      int how = GetWindowLong(h, -20);
      if (!pids.Contains(pid)) {
        if (above == null && title.Length > 0 && IsWindowVisible(h) && !IsIconic(h) && cloaked == 0 && (how & 0x88) == 0 && r.R - r.L > 100) above = title.ToString();
        return true;
      }
      var kind = new StringBuilder(256);
      GetClassName(h, kind, 256);
      all.Add(new Win {
        Handle = h.ToInt64(), Title = title.ToString(), Class = kind.ToString(),
        Visible = IsWindowVisible(h), Minimised = IsIconic(h), Maximised = IsZoomed(h), Cloaked = cloaked != 0,
        Owned = GetWindow(h, 4) != IntPtr.Zero, Tool = (how & 0x80) != 0, Front = h == front, Under = above,
        X = r.L, Y = r.T, W = r.R - r.L, H = r.B - r.T
      });
      return true;
    }, IntPtr.Zero);
    return all;
  }

  // What the taskbar and a dialog's own frame send
  public static void Restore(long h) { PostMessage(new IntPtr(h), 0x0112, new IntPtr(0xF120), IntPtr.Zero); }
  public static void Place(long h, int x, int y, int w, int t) { SetWindowPos(new IntPtr(h), IntPtr.Zero, x, y, w, t, 0x0014); }
  // (where it is and what's in front stays as it is)
  public static void Size(long h, int w, int t) { SetWindowPos(new IntPtr(h), IntPtr.Zero, 0, 0, w, t, 0x0016); }
  public static void Close(long h) { PostMessage(new IntPtr(h), 0x0010, IntPtr.Zero, IntPtr.Zero); }

  // How any program has File Explorer show a file
  public static void Reveal(string path) {
    IntPtr folder = ILCreateFromPathW(System.IO.Path.GetDirectoryName(path)), item = ILCreateFromPathW(path);
    int failed = SHOpenFolderAndSelectItems(folder, 1, new[] { item }, 0);
    ILFree(item);
    ILFree(folder);
    if (failed != 0) Marshal.ThrowExceptionForHR(failed);
  }

  // Which kind of window a click there would reach
  public static string At(int x, int y) {
    var kind = new StringBuilder(256);
    GetClassName(GetAncestor(WindowFromPoint(new Spot { X = x, Y = y }), 2), kind, 256);
    return kind.ToString();
  }

  // On top of the others, then a click on its frame: somebody works there now
  public static void WorkIn(long window) {
    var h = new IntPtr(window);
    foreach (int after in new[] { -1, -2 }) SetWindowPos(h, new IntPtr(after), 0, 0, 0, 0, 0x0013);
    Box r;
    GetWindowRect(h, out r);
    Click((r.L + r.R) / 2, r.T + 12, false);
  }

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

function Windows {
  $ids = New-Object 'System.Collections.Generic.HashSet[uint32]'
  Get-Process -Name $Program -ErrorAction SilentlyContinue | ForEach-Object { [void]$ids.Add([uint32]$_.Id) }
  , @([Desk]::Of($ids))
}

# The icon beside the clock, as a screen reader finds it (in the overflow, perhaps)
function TrayIcon {
  $root = [System.Windows.Automation.AutomationElement]::RootElement
  $all = [System.Windows.Automation.TreeScope]::Descendants
  $button = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ControlTypeProperty), ([System.Windows.Automation.ControlType]::Button)
  foreach ($bar in $root.FindAll([System.Windows.Automation.TreeScope]::Children, [System.Windows.Automation.Condition]::TrueCondition)) {
    if ($bar.Current.ClassName -notin 'Shell_TrayWnd', 'NotifyIconOverflowWindow', 'TopLevelWindowForOverflowXamlIsland') { continue }
    foreach ($b in $bar.FindAll($all, $button)) {
      [pscustomobject]@{ bar = $bar.Current.ClassName; name = $b.Current.Name; class = $b.Current.ClassName; at = $b.Current.BoundingRectangle; it = $b }
    }
  }
}

function Answer($ask) {
  switch ($ask.do) {
    'windows' { return @{ windows = (Windows) } }
    'restore' { [Desk]::Restore([long]$ask.handle); return @{} }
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
      return @{ files = $files; text = $text; secret = [System.Windows.Forms.Clipboard]::ContainsData($SECRET) }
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
          @{ bar = $_.bar; name = $_.name; class = $_.class; x = $x; y = $y; free = -not $_.it.Current.IsOffscreen -and [Desk]::At($x, $y) -eq $_.bar }
        })
      return @{ icons = $icons }
    }
    'menu' {
      # A native menu that's open: its items, and where they are
      $root = [System.Windows.Automation.AutomationElement]::RootElement
      $menu = New-Object System.Windows.Automation.PropertyCondition ([System.Windows.Automation.AutomationElement]::ClassNameProperty), '#32768'
      $items = @()
      foreach ($m in $root.FindAll([System.Windows.Automation.TreeScope]::Children, $menu)) {
        foreach ($i in $m.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)) {
          $r = $i.Current.BoundingRectangle
          $items += @{ name = $i.Current.Name; on = $i.Current.IsEnabled; x = [int]($r.X + $r.Width / 2); y = [int]($r.Y + $r.Height / 2) }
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
