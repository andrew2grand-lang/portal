# A program that has nothing to do with Ithmo, for the end-to-end test on GitHub's computers
# (e2e/lib/desk.mjs): one large window with a text field, in which somebody types all the time.
# It says what arrived in its field, whether it's still the one that's worked in, and where it was
# clicked. (Its counterpart on a Mac: bystander.swift. The same orders, the same answers.)
#
# One order a line ("<number> <order>"), one JSON object a line back. Only plain ASCII in here:
# Windows PowerShell reads this file in the system's old code page.
$ErrorActionPreference = 'Stop'
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Drawing;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;
using System.Windows.Forms;

public class Bystander : Form {
  [DllImport("user32.dll")] static extern void keybd_event(byte key, byte scan, uint flags, UIntPtr extra);
  [DllImport("user32.dll")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] static extern bool SetProcessDPIAware();
  const string LETTERS = "asdf";
  TextBox field = new TextBox();
  System.Windows.Forms.Timer hand = new System.Windows.Forms.Timer();
  StringBuilder typed = new StringBuilder();
  List<string> clicks = new List<string>();
  int lost;

  public static void Main_() {
    SetProcessDPIAware();
    Application.Run(new Bystander());
  }
  Bystander() {
    Text = "Somebody at work";
    StartPosition = FormStartPosition.Manual;
    Bounds = Screen.PrimaryScreen.WorkingArea;
    BackColor = Color.White;
    field.Dock = DockStyle.Top;
    field.MaxLength = 0;
    field.Font = new Font("Segoe UI", 12);
    Controls.Add(field);
    hand.Interval = 90;
    hand.Tick += delegate { Type(); };
    Deactivate += delegate { lost++; };
    MouseDown += delegate { var p = Cursor.Position; clicks.Add("[" + p.X + "," + p.Y + "]"); };
    Shown += delegate {
      field.Focus();
      Console.Out.WriteLine("{\"ready\":true,\"handle\":" + Handle.ToInt64() + "}");
      var reads = new Thread(Read);
      reads.IsBackground = true;
      reads.Start();
    };
  }
  // A real key, as from the keyboard: it goes to whatever has the keyboard at that moment
  void Type() {
    char letter = LETTERS[typed.Length % LETTERS.Length];
    typed.Append(letter);
    byte key = (byte)char.ToUpper(letter);
    keybd_event(key, 0, 0, UIntPtr.Zero);
    keybd_event(key, 0, 2, UIntPtr.Zero);
  }
  void Read() {
    string line;
    while ((line = Console.In.ReadLine()) != null) {
      string order = line;
      Invoke((Action)delegate { Do(order.Split(' ')); });
    }
    Invoke((Action)Close);
  }
  void Do(string[] said) {
    string what = said[1];
    if (what == "type") hand.Start();
    if (what == "rest") hand.Stop();
    // (from here on counted anew)
    if (what == "anew") { typed.Length = 0; field.Clear(); field.Focus(); clicks.Clear(); lost = 0; }
    if (what == "quit") { Close(); return; }
    Console.Out.WriteLine("{\"id\":" + said[0] + ",\"typed\":\"" + typed + "\",\"text\":\"" + field.Text + "\",\"front\":"
      + (GetForegroundWindow() == Handle && field.Focused ? "true" : "false") + ",\"lost\":" + lost + ",\"clicks\":[" + string.Join(",", clicks.ToArray()) + "]}");
  }
}
'@
[Bystander]::Main_()
