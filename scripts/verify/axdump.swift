// The accessibility (AX) tree of one process's windows, read-only, as JSON
// lines: what VoiceOver and other assistive apps are given.
//
//   axdump <pid>              one line per element, after a header line
//   axdump --menu <pid>       the app's menu bar instead, one line per item
//   axdump --trusted          exit 0 when this process may read AX trees
//
// Read-only: it copies attributes and action *names*, and never performs an
// action or sets an attribute (no AXPerformAction, no AXUIElementSetAttribute
// Value), so nothing reaches the app as input. The only setter it calls,
// AXUIElementSetMessagingTimeout, is this client's own timeout.
//
// GPUI (AccessKit) builds a window's tree lazily, when an AX client first
// asks for it, and fills it in on its next frame. So it re-counts the tree
// until the count holds for STABLE reads running, after MIN_READS, within a
// bounded budget (10 s), and until at least one window's app view (its
// children other than AppKit's title-bar buttons) has elements: an inactive
// tree and an empty one read the same from outside. `empty_views` lists the
// windows whose view is still empty; the checker decides what that means.
//
// It needs the TCC Accessibility grant for the terminal that runs it
// (System Settings › Privacy & Security › Accessibility); without it, it
// exits 3.
//
// Header line: {"meta":true,"pid":…,"windows":n,"reads":n,"settled":bool,
// "unsettled":"why, when not settled","nodes":n,"capped":bool,"errors":n,
// "error_codes":{"-25204":n,…},"empty_views":[i,…]}. Element lines: {"window":i,"depth":d,
// "path":"0.2.1","role":…,"subrole":…,"title":…,"description":…,"help":…,
// "identifier":…,"value":bool,"value_text":"a string or number value, at most
// VALUE_MAX characters","titled_by":"its title element's text","enabled":bool|null,
// "press":bool,"actions":[…],"frame":[x,y,w,h]|null,"hit":…}. `frame` is in
// screen points from the main display's top left. `hit` is what AX finds at
// the element's own centre, as a pointer-driven assistive app asks it
// (VoiceOver's mouse tracking, Hover Text, Accessibility Inspector): absent
// when the frame is under HIT_MIN points or its centre is outside its
// window; else {"path":"0.2.1"|null (an element not in this dump),
// "window":bool (the window itself),"web":bool (a web view's content),
// "role":…,"identifier":…,"holds":bool (its frame holds the point)} or
// {"error":code}. The header's "hits" counts the elements asked about. A web
// view answers only once its content is asked for, so failed ones are asked
// again, HIT_TRIES times. `errors` counts the AX calls of the final
// walk that failed for a reason other than "no such attribute or value".
//
// --menu reads the app's AXMenuBar (its menus are exposed without opening
// them, so nothing is pressed). The Apple menu is macOS's and holds the
// user's own data (Recent Items, the account name): only its title is read,
// into "menus". The Services submenu lists the tools installed on this Mac:
// its item is read, what's in it isn't. Header: {"meta":true,"menu":true,"pid":…,
// "menus":["Burrow","File",…],"items":n,"capped":bool,"errors":n,
// "error_codes":{…}}. Item lines: {"depth":d,"path":["File","New Draft"],
// "role":…,"title":…,"identifier":…,"enabled":bool|null,"cmd_char":"N",
// "cmd_modifiers":n|null (AX's bits: 1 shift, 2 option, 4 control, 8 no
// command),"cmd_virtual_key":n|null,"cmd_glyph":n|null (a key with no
// character: ↩ ⌫ arrows ⎋ F-keys, Carbon's kMenu…Glyph numbers),"mark":"✓",
// "submenu":bool}. A separator is an item with an empty title. "enabled" is
// what AppKit last validated: it validates a menu's items when the menu
// opens, so a menu never opened may report a stale state.
import ApplicationServices
import Foundation

let MAX_DEPTH = 40
let MAX_NODES = 5000
let VALUE_MAX = 120  // characters of a value kept: enough for a name or a state
let TIMEOUT: Float = 2.0
let READS = 20  // at most this many settle reads, ...
let READ_GAP: useconds_t = 500_000  // ... this far apart (10 s in all)
let MIN_READS = 4
let STABLE = 3
let HIT_MIN: CGFloat = 4  // points: an element smaller than this isn't hit-tested
let HIT_TRIES = 4
let WINDOW_BUTTONS: Set<String> = [
  "AXCloseButton", "AXMinimizeButton", "AXZoomButton", "AXFullScreenButton",
]

func fail(_ msg: String, _ code: Int32 = 2) -> Never {
  FileHandle.standardError.write((msg + "\n").data(using: .utf8)!)
  exit(code)
}

let args = CommandLine.arguments
if args.count == 2 && args[1] == "--trusted" { exit(AXIsProcessTrusted() ? 0 : 3) }
let menuMode = args.count == 3 && args[1] == "--menu"
let pidArg = menuMode ? args[2] : (args.count == 2 ? args[1] : "")
guard let pid = Int32(pidArg), pid > 0 else {
  fail("usage: axdump [--menu] <pid> (a positive process id) | --trusted")
}
guard AXIsProcessTrusted() else {
  fail(
    "axdump: this terminal has no Accessibility grant (System Settings › Privacy & Security › Accessibility)",
    3)
}

// "No such attribute or value" is an answer, not a failure.
let BENIGN: Set<AXError> = [
  .success, .noValue, .attributeUnsupported, .actionUnsupported,
  .parameterizedAttributeUnsupported,
]
var counting = false
var errorCodes: [String: Int] = [:]
func note(_ e: AXError) {
  if counting && !BENIGN.contains(e) { errorCodes[String(e.rawValue), default: 0] += 1 }
}

func attr(_ el: AXUIElement, _ name: String) -> AnyObject? {
  var v: AnyObject?
  let e = AXUIElementCopyAttributeValue(el, name as CFString, &v)
  note(e)
  return e == .success ? v : nil
}
func string(_ el: AXUIElement, _ name: String) -> String {
  (attr(el, name) as? String) ?? ""
}
func elements(_ el: AXUIElement, _ name: String) -> [AXUIElement] {
  (attr(el, name) as? [AXUIElement]) ?? []
}
func actions(_ el: AXUIElement) -> [String] {
  var names: CFArray?
  let e = AXUIElementCopyActionNames(el, &names)
  note(e)
  guard e == .success else { return [] }
  return (names as? [String]) ?? []
}

AXUIElementSetMessagingTimeout(AXUIElementCreateSystemWide(), TIMEOUT)
let app = AXUIElementCreateApplication(pid)
AXUIElementSetMessagingTimeout(app, TIMEOUT)
func json(_ o: Any) -> String {
  let d = try! JSONSerialization.data(withJSONObject: o, options: [.sortedKeys])
  return String(data: d, encoding: .utf8)!
}
func optional(_ v: Any?) -> Any { v ?? NSNull() }

// The menu bar: AXMenuBar › AXMenuBarItem › AXMenu › AXMenuItem (› AXMenu ›
// …). Reads titles, key equivalents, marks and enabled state only.
if menuMode {
  counting = true
  var items: [String] = []
  var menus: [String] = []
  var menuCapped = false
  /// Is the item at `path` the Services submenu, whose contents macOS fills
  /// from the installed apps? It's the app menu's only submenu, so every
  /// submenu there is left closed: no title to match, in any language.
  func filledByTheSystem(_ path: [String]) -> Bool { path.count == 2 && menus.count == 2 }
  func menuWalk(_ el: AXUIElement, _ path: [String], _ depth: Int) {
    for c in elements(el, kAXChildrenAttribute) {
      if items.count >= MAX_NODES {
        menuCapped = true
        return
      }
      let role = string(c, kAXRoleAttribute)
      // An AXMenu is the list under an item: its items belong to that item.
      if role == "AXMenu" {
        if depth < MAX_DEPTH { menuWalk(c, path, depth + 1) } else { menuCapped = true }
        continue
      }
      let title = string(c, kAXTitleAttribute)
      // The bar's first item is always macOS's own Apple menu, whatever the
      // language: named in the header, never opened up. It holds the user's
      // Recent Items (document names) and account name, not the app's menus.
      let system = path.isEmpty && menus.isEmpty
      if path.isEmpty { menus.append(title) }
      if system { continue }
      let children = elements(c, kAXChildrenAttribute)
      items.append(
        json([
          "depth": path.count, "path": path + [title], "role": role, "title": title,
          "identifier": string(c, kAXIdentifierAttribute),
          "enabled": optional(attr(c, kAXEnabledAttribute) as? Bool),
          "cmd_char": string(c, kAXMenuItemCmdCharAttribute),
          "cmd_modifiers": optional(attr(c, kAXMenuItemCmdModifiersAttribute) as? Int),
          "cmd_virtual_key": optional(attr(c, kAXMenuItemCmdVirtualKeyAttribute) as? Int),
          "cmd_glyph": optional(attr(c, kAXMenuItemCmdGlyphAttribute) as? Int),
          "mark": string(c, kAXMenuItemMarkCharAttribute),
          "submenu": !children.isEmpty,
        ]))
      if filledByTheSystem(path + [title]) { continue }
      if depth < MAX_DEPTH { menuWalk(c, path + [title], depth + 1) } else if !children.isEmpty {
        menuCapped = true
      }
    }
  }
  if let bar = attr(app, kAXMenuBarAttribute), CFGetTypeID(bar) == AXUIElementGetTypeID() {
    menuWalk(bar as! AXUIElement, [], 0)
  }
  counting = false
  print(
    json([
      "meta": true, "menu": true, "pid": Int(pid), "menus": menus, "items": items.count,
      "capped": menuCapped, "errors": errorCodes.values.reduce(0, +), "error_codes": errorCodes,
    ]))
  for l in items { print(l) }
  exit(0)
}

// Settle.
func count(_ el: AXUIElement, _ depth: Int, _ seen: inout Int) {
  seen += 1
  if seen >= MAX_NODES || depth >= MAX_DEPTH { return }
  for c in elements(el, kAXChildrenAttribute) { count(c, depth + 1, &seen) }
}
/// The windows whose app view (the children other than AppKit's title-bar
/// buttons) exposes no elements: an inactive AX tree and an empty one read
/// the same from outside.
func emptyViews() -> [Int] {
  elements(app, kAXWindowsAttribute).enumerated().compactMap { (i, w) in
    let views = elements(w, kAXChildrenAttribute).filter {
      !WINDOW_BUTTONS.contains(string($0, kAXSubroleAttribute))
    }
    let empty = views.isEmpty || views.allSatisfy { elements($0, kAXChildrenAttribute).isEmpty }
    return empty ? i : nil
  }
}
/// Some window's app view has elements.
func someView() -> Bool {
  let n = elements(app, kAXWindowsAttribute).count
  return n > emptyViews().count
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
var unsettled = ""
while reads < READS {
  usleep(READ_GAP)
  let now = shape()
  reads += 1
  same = (now == last && now > 0) ? same + 1 : 0
  last = now
  if same >= STABLE && reads >= MIN_READS && someView() {
    settled = true
    break
  }
}
if !settled {
  unsettled =
    elements(app, kAXWindowsAttribute).isEmpty
    ? "no window"
    : !someView()
      ? "no window's app view exposes elements (an inactive AX tree and an empty one read the same)"
      : "the element count kept changing for \(reads) reads"
}

var lines: [String] = []
var objects: [[String: Any]] = []
var found: [(el: AXUIElement, path: String, frame: CGRect?, window: CGRect?)] = []
func frame(_ el: AXUIElement) -> CGRect? {
  guard let p = attr(el, kAXPositionAttribute), CFGetTypeID(p) == AXValueGetTypeID(),
    let s = attr(el, kAXSizeAttribute), CFGetTypeID(s) == AXValueGetTypeID()
  else { return nil }
  var r = CGRect.zero
  guard AXValueGetValue(p as! AXValue, .cgPoint, &r.origin),
    AXValueGetValue(s as! AXValue, .cgSize, &r.size)
  else { return nil }
  return r
}
var capped = false
/// The text of the element's title element (AXTitleUIElement), or "".
func titledBy(_ el: AXUIElement) -> String {
  guard let t = attr(el, kAXTitleUIElementAttribute), CFGetTypeID(t) == AXUIElementGetTypeID()
  else { return "" }
  let te = t as! AXUIElement
  let v = (attr(te, kAXValueAttribute) as? String) ?? ""
  return v.isEmpty ? string(te, kAXTitleAttribute) : v
}
/// The element's value as text: a string (AccessKit puts a static text's
/// label there, and VoiceOver reads it as the name), or a number (a toggle's
/// or a tab's state). At most VALUE_MAX characters; "" for anything else.
func valueText(_ v: AnyObject?) -> String {
  let s: String
  if let t = v as? String {
    s = t
  } else if let n = v as? NSNumber {
    s = n.stringValue
  } else {
    return ""
  }
  return String(s.prefix(VALUE_MAX))
}
func walk(_ el: AXUIElement, window: Int, depth: Int, path: String, in bounds: CGRect?) {
  if objects.count >= MAX_NODES {
    capped = true
    return
  }
  let acts = actions(el)
  let value = attr(el, kAXValueAttribute)
  let enabled: Any = (attr(el, kAXEnabledAttribute) as? Bool).map { $0 as Any } ?? NSNull()
  let r = frame(el)
  let bounds = depth == 0 ? r : bounds
  found.append((el, path, r, bounds))
  objects.append(
    [
      "window": window, "depth": depth, "path": path,
      "role": string(el, kAXRoleAttribute),
      "subrole": string(el, kAXSubroleAttribute),
      "title": string(el, kAXTitleAttribute),
      "description": string(el, kAXDescriptionAttribute),
      "help": string(el, kAXHelpAttribute),
      "identifier": string(el, kAXIdentifierAttribute),
      "value": value != nil,
      "value_text": valueText(value),
      "titled_by": titledBy(el),
      "enabled": enabled,
      "press": acts.contains(kAXPressAction),
      "actions": acts,
      "frame": optional(r.map { [$0.minX, $0.minY, $0.width, $0.height].map(Double.init) }),
    ])
  let children = elements(el, kAXChildrenAttribute)
  if depth >= MAX_DEPTH {
    // Capped only when something is left unread.
    if !children.isEmpty { capped = true }
    return
  }
  for (i, c) in children.enumerated() {
    walk(c, window: window, depth: depth + 1, path: "\(path).\(i)", in: bounds)
  }
}
/// Is `el` in a web view's content (which this dump may not hold)?
func inWeb(_ el: AXUIElement) -> Bool {
  var at: AXUIElement? = el
  for _ in 0..<MAX_DEPTH {
    guard let e = at else { return false }
    if string(e, kAXRoleAttribute) == "AXWebArea" { return true }
    guard let p = attr(e, kAXParentAttribute), CFGetTypeID(p) == AXUIElementGetTypeID() else {
      return false
    }
    at = (p as! AXUIElement)
  }
  return false
}
/// Asks what is at the centre of each element walked, into its "hit".
/// Reads only: AXUIElementCopyElementAtPosition moves no pointer.
func hitTest() -> Int {
  var paths: [AXUIElement: String] = [:]
  for f in found where paths[f.el] == nil { paths[f.el] = f.path }
  var asked: [(Int, CGPoint)] = []
  for (i, f) in found.enumerated() {
    guard let r = f.frame, let w = f.window, r.width >= HIT_MIN, r.height >= HIT_MIN else { continue }
    let c = CGPoint(x: r.midX, y: r.midY)
    if w.contains(c) { asked.append((i, c)) }
  }
  var left = asked
  for attempt in 0..<HIT_TRIES where !left.isEmpty {
    if attempt > 0 { usleep(READ_GAP * 2) }
    left = left.filter { (i, c) in
      var hit: AXUIElement?
      let e = AXUIElementCopyElementAtPosition(app, Float(c.x), Float(c.y), &hit)
      guard e == .success, let h = hit else {
        objects[i]["hit"] = ["error": Int(e.rawValue)]
        return true
      }
      let path = paths[h]
      objects[i]["hit"] = [
        "path": optional(path), "window": path.map { !$0.contains(".") } ?? false,
        "web": path == nil && inWeb(h), "role": string(h, kAXRoleAttribute),
        "identifier": string(h, kAXIdentifierAttribute),
        "holds": frame(h)?.contains(c) ?? false,
      ]
      return false
    }
  }
  return asked.count
}
counting = true
let windows = elements(app, kAXWindowsAttribute)
let empty = emptyViews()
for (i, w) in windows.enumerated() { walk(w, window: i, depth: 0, path: "\(i)", in: nil) }
counting = false
let hits = hitTest()
lines = objects.map(json)
var meta: [String: Any] = [
  "meta": true, "pid": Int(pid), "windows": windows.count, "reads": reads,
  "settled": settled, "nodes": lines.count, "capped": capped,
  "errors": errorCodes.values.reduce(0, +), "error_codes": errorCodes,
  "empty_views": empty, "hits": hits,
]
if !settled { meta["unsettled"] = unsettled }
print(json(meta))
for l in lines { print(l) }
