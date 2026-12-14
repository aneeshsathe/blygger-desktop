// The accessibility (AX) tree of one process's windows, read-only, as JSON
// lines: what VoiceOver and other assistive apps are given.
//
//   axdump <pid>              one line per element, after a header line
//   axdump --trusted          exit 0 when this process may read AX trees
//
// Read-only: it copies attributes and action *names*, and never performs an
// action or sets an attribute (no AXPerformAction, no AXUIElementSetAttribute
// Value), so nothing reaches the app as input. The one setter it calls,
// AXUIElementSetMessagingTimeout, is this client's own timeout.
//
// GPUI (AccessKit) builds a window's tree lazily, when an AX client first
// asks for it: so it reads the windows, then waits on a condition (the
// tree's element count holds for several reads running) within a bounded
// budget (10 s), and only then walks. It needs the TCC Accessibility grant for the
// terminal that runs it (System Settings › Privacy & Security ›
// Accessibility); without it, it exits 3.
//
// Header line: {"meta":true,"pid":…,"windows":n,"reads":n,"settled":bool,
// "nodes":n,"capped":bool}. Element lines: {"window":i,"depth":d,"path":
// "0.2.1","role":…,"subrole":…,"title":…,"description":…,"help":…,
// "identifier":…,"value":bool,"titled_by":bool,"press":bool,"actions":[…]}.
import ApplicationServices
import Foundation

let MAX_DEPTH = 40
let MAX_NODES = 5000
let TIMEOUT: Float = 2.0
let READS = 20  // at most this many settle reads, ...
let READ_GAP: useconds_t = 500_000  // ... this far apart (10 s in all)
let MIN_READS = 4
let STABLE = 3

func fail(_ msg: String, _ code: Int32 = 2) -> Never {
  FileHandle.standardError.write((msg + "\n").data(using: .utf8)!)
  exit(code)
}

let args = CommandLine.arguments
if args.count == 2 && args[1] == "--trusted" { exit(AXIsProcessTrusted() ? 0 : 3) }
guard args.count == 2, let pid = Int32(args[1]) else { fail("usage: axdump <pid> | --trusted") }
guard AXIsProcessTrusted() else {
  fail(
    "axdump: this terminal has no Accessibility grant (System Settings › Privacy & Security › Accessibility)",
    3)
}

func attr(_ el: AXUIElement, _ name: String) -> AnyObject? {
  var v: AnyObject?
  return AXUIElementCopyAttributeValue(el, name as CFString, &v) == .success ? v : nil
}
func string(_ el: AXUIElement, _ name: String) -> String {
  (attr(el, name) as? String) ?? ""
}
func elements(_ el: AXUIElement, _ name: String) -> [AXUIElement] {
  (attr(el, name) as? [AXUIElement]) ?? []
}
func actions(_ el: AXUIElement) -> [String] {
  var names: CFArray?
  guard AXUIElementCopyActionNames(el, &names) == .success else { return [] }
  return (names as? [String]) ?? []
}

let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, TIMEOUT)

// Settle: the first read wakes the tree (GPUI then asks for a new frame,
// whose update fills it in); re-count the whole tree until the count holds
// for STABLE reads running, after at least MIN_READS (or the budget ends).
func count(_ el: AXUIElement, _ depth: Int, _ seen: inout Int) {
  seen += 1
  if seen >= MAX_NODES || depth >= MAX_DEPTH { return }
  for c in elements(el, kAXChildrenAttribute) { count(c, depth + 1, &seen) }
}
func shape() -> Int {
  var n = 0
  for w in elements(app, kAXWindowsAttribute) { count(w, 0, &n) }
  return n
}
var last = shape()
var reads = 1
var same = 0
var settled = false
while reads < READS {
  usleep(READ_GAP)
  let now = shape()
  reads += 1
  same = (now == last && now > 0) ? same + 1 : 0
  last = now
  if same >= STABLE && reads >= MIN_READS {
    settled = true
    break
  }
}

var lines: [String] = []
var capped = false
func json(_ o: Any) -> String {
  let d = try! JSONSerialization.data(withJSONObject: o, options: [.sortedKeys])
  return String(data: d, encoding: .utf8)!
}
func walk(_ el: AXUIElement, window: Int, depth: Int, path: String) {
  if lines.count >= MAX_NODES {
    capped = true
    return
  }
  let acts = actions(el)
  lines.append(
    json([
      "window": window, "depth": depth, "path": path,
      "role": string(el, kAXRoleAttribute),
      "subrole": string(el, kAXSubroleAttribute),
      "title": string(el, kAXTitleAttribute),
      "description": string(el, kAXDescriptionAttribute),
      "help": string(el, kAXHelpAttribute),
      "identifier": string(el, kAXIdentifierAttribute),
      "value": attr(el, kAXValueAttribute) != nil,
      "titled_by": attr(el, kAXTitleUIElementAttribute) != nil,
      "press": acts.contains(kAXPressAction),
      "actions": acts,
    ]))
  if depth >= MAX_DEPTH {
    capped = true
    return
  }
  for (i, c) in elements(el, kAXChildrenAttribute).enumerated() {
    walk(c, window: window, depth: depth + 1, path: "\(path).\(i)")
  }
}
let windows = elements(app, kAXWindowsAttribute)
for (i, w) in windows.enumerated() { walk(w, window: i, depth: 0, path: "\(i)") }
print(
  json([
    "meta": true, "pid": Int(pid), "windows": windows.count, "reads": reads,
    "settled": settled, "nodes": lines.count, "capped": capped,
  ]))
for l in lines { print(l) }
