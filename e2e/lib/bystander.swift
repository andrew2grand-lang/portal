// A program that has nothing to do with Ithmo, for the end-to-end test on GitHub's computers
// (e2e/lib/desk.mjs, which has it built there): one large window with a text field, in which somebody
// types all the time. It says what arrived in its field, whether it's still the one that's worked in,
// and where it was clicked. (Its counterpart on Windows: bystander.ps1. The same orders, the same
// answers.) It's also the test's hand on the mouse, and says where Ithmo's own pop-up stands: asking
// that by osascript takes too long for something that's there for two seconds.
//
//   bystander <the process of Ithmo's that the test started>
//
// One order a line ("<number> <order> <numbers>"), one JSON object a line back. Places are counted
// from the screen's upper left corner, down.
import AppKit

let ithmo = Int(CommandLine.arguments[1])!
let letters: [(Character, CGKeyCode)] = [("a", 0), ("s", 1), ("d", 2), ("f", 3)]
var typed = ""
var clicks: [[Int]] = []
var lost = 0

func tell(_ said: [String: Any]) {
  let line = try! JSONSerialization.data(withJSONObject: said)
  FileHandle.standardOutput.write(line + Data("\n".utf8))
}
func mouse(_ kind: CGEventType, _ at: CGPoint) {
  CGEvent(mouseEventSource: nil, mouseType: kind, mouseCursorPosition: at, mouseButton: .left)?.post(tap: .cghidEventTap)
}

/// What isn't the text field: it only notes where it was clicked
final class Paper: NSView {
  override func mouseDown(with event: NSEvent) {
    let at = CGEvent(source: nil)!.location
    clicks.append([Int(at.x.rounded()), Int(at.y.rounded())])
  }
  override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

let app = NSApplication.shared
app.setActivationPolicy(.regular)
let room = NSScreen.main!.visibleFrame
let window = NSWindow(contentRect: room, styleMask: [.titled], backing: .buffered, defer: false)
window.setFrame(room, display: false)
window.title = "Somebody at work"
let paper = Paper(frame: window.contentLayoutRect)
let field = NSTextView(frame: NSRect(x: 0, y: paper.frame.height - 40, width: paper.frame.width, height: 40))
field.autoresizingMask = [.width, .minYMargin]
field.isRichText = false
field.isContinuousSpellCheckingEnabled = false
field.isAutomaticSpellingCorrectionEnabled = false
field.isAutomaticTextReplacementEnabled = false
field.isAutomaticTextCompletionEnabled = false
paper.addSubview(field)
window.contentView = paper
window.makeKeyAndOrderFront(nil)
window.makeFirstResponder(field)
app.activate(ignoringOtherApps: true)
for name in [NSApplication.didResignActiveNotification, NSWindow.didResignKeyNotification] {
  NotificationCenter.default.addObserver(forName: name, object: nil, queue: .main) { _ in lost += 1 }
}

var hand: Timer?
/// A real key, as from the keyboard: it goes to whatever has the keyboard at that moment
func type() {
  let (letter, key) = letters[typed.count % letters.count]
  typed.append(letter)
  for down in [true, false] {
    let press = CGEvent(keyboardEventSource: nil, virtualKey: key, keyDown: down)
    press?.flags = []
    press?.post(tap: .cghidEventTap)
  }
}

/// Ithmo's own windows that are on screen, and nobody else's
func windows() -> [[String: Any]] {
  let all = CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]] ?? []
  return all.filter { $0[kCGWindowOwnerPID as String] as? Int == ithmo }.map { w -> [String: Any] in
    let at = w[kCGWindowBounds as String] as? [String: Double] ?? [:]
    return ["x": at["X"] ?? 0, "y": at["Y"] ?? 0, "w": at["Width"] ?? 0, "h": at["Height"] ?? 0, "layer": w[kCGWindowLayer as String] ?? 0]
  }
}

func carryOut(_ said: [String]) {
  let numbers = said.dropFirst(2).compactMap(Double.init)
  let at = numbers.count == 2 ? CGPoint(x: numbers[0], y: numbers[1]) : .zero
  var answer: [String: Any] = ["id": Int(said[0])!]
  switch said[1] {
  case "type": hand = hand ?? Timer.scheduledTimer(withTimeInterval: 0.09, repeats: true) { _ in type() }
  case "rest":
    hand?.invalidate()
    hand = nil
  // (from here on counted anew)
  case "anew":
    typed = ""
    field.string = ""
    window.makeFirstResponder(field)
    clicks = []
    lost = 0
  case "move": mouse(.mouseMoved, at)
  case "click":
    mouse(.mouseMoved, at)
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { mouse(.leftMouseDown, at) }
    DispatchQueue.main.asyncAfter(deadline: .now() + 0.18) {
      mouse(.leftMouseUp, at)
      tell(answer)
    }
    return
  case "windows": answer["windows"] = windows()
  case "quit": exit(0)
  default: break
  }
  answer.merge(["typed": typed, "text": field.string, "front": app.isActive && window.isKeyWindow, "lost": lost, "clicks": clicks]) { mine, _ in mine }
  tell(answer)
}
Thread.detachNewThread {
  while let line = readLine() {
    let said = line.split(separator: " ").map(String.init)
    DispatchQueue.main.async { carryOut(said) }
  }
  exit(0)
}
DispatchQueue.main.async { tell(["ready": true]) }
app.run()
