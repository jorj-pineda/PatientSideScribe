// Drives one app process through the macOS accessibility API, by process ID.
// Called by `control`, which owns the process ID and the paths.
import AppKit
import ApplicationServices

func fail(_ message: String) -> Never {
    FileHandle.standardError.write(Data("ax: \(message)\n".utf8))
    exit(1)
}

func attribute(_ element: AXUIElement, _ name: String) -> CFTypeRef? {
    var value: CFTypeRef?
    return AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success ? value : nil
}

func text(_ element: AXUIElement, _ name: String) -> String {
    guard let value = attribute(element, name) else { return "" }
    if let string = value as? String { return string }
    if let number = value as? NSNumber { return number.stringValue }
    return ""
}

func isElement(_ value: CFTypeRef) -> Bool { CFGetTypeID(value) == AXUIElementGetTypeID() }

struct Node {
    let element: AXUIElement
    let depth: Int
    let role: String
    let name: String
    let value: String
    let enabled: Bool

    init(_ element: AXUIElement, depth: Int) {
        self.element = element
        self.depth = depth
        role = text(element, kAXRoleAttribute).replacingOccurrences(of: "AX", with: "")
        var name = text(element, kAXTitleAttribute)
        if name.isEmpty { name = text(element, kAXDescriptionAttribute) }
        if name.isEmpty, let label = attribute(element, kAXTitleUIElementAttribute), isElement(label) {
            name = text(label as! AXUIElement, kAXValueAttribute)
        }
        self.name = name
        value = text(element, kAXValueAttribute)
        enabled = (attribute(element, kAXEnabledAttribute) as? Bool) ?? true
    }

    var line: String {
        var line = String(repeating: "  ", count: depth) + role
        if !name.isEmpty { line += " \"\(name)\"" }
        if !value.isEmpty { line += " = \(value)" }
        if !enabled { line += " (disabled)" }
        return line
    }
}

func window(_ pid: pid_t) -> AXUIElement? {
    let app = AXUIElementCreateApplication(pid)
    return (attribute(app, kAXWindowsAttribute) as? [AXUIElement])?.first
}

func frame(_ window: AXUIElement) -> CGRect? {
    guard let position = attribute(window, kAXPositionAttribute), let size = attribute(window, kAXSizeAttribute)
    else { return nil }
    var frame = CGRect.zero
    AXValueGetValue(position as! AXValue, .cgPoint, &frame.origin)
    AXValueGetValue(size as! AXValue, .cgSize, &frame.size)
    return frame
}

func nodes(_ pid: pid_t) -> [Node] {
    guard let root = window(pid) else { return [] }
    var found: [Node] = []
    func visit(_ element: AXUIElement, _ depth: Int) {
        found.append(Node(element, depth: depth))
        for child in attribute(element, kAXChildrenAttribute) as? [AXUIElement] ?? [] {
            visit(child, depth + 1)
        }
    }
    visit(root, 0)
    return found
}

/// A trailing `*` in `name` matches any ending.
func one(_ pid: pid_t, _ role: String, _ name: String) -> Node {
    let matches = nodes(pid).filter {
        $0.role == role && (name.hasSuffix("*") ? $0.name.hasPrefix(name.dropLast()) : $0.name == name)
    }
    if matches.count != 1 { fail("\(matches.count) elements match \(role) \"\(name)\"") }
    if !matches[0].enabled { fail("\(role) \"\(name)\" is disabled") }
    return matches[0]
}

let arguments = Array(CommandLine.arguments.dropFirst())
guard arguments.count >= 2, let pid = pid_t(arguments[0]) else { fail("usage: ax <pid> <command> …") }
guard AXIsProcessTrusted() else {
    fail("no Accessibility permission for the app that runs this shell")
}
let rest = Array(arguments.dropFirst(2))

switch (arguments[1], rest.count) {
case ("tree", 0):
    let all = nodes(pid)
    if all.isEmpty { fail("process \(pid) has no window") }
    print(all.map(\.line).joined(separator: "\n"))
case ("press", 2):
    let node = one(pid, rest[0], rest[1])
    // These open the real microphone. The names come from src/i18n.ts.
    if ["Start recording", "Iniciar grabación"].contains(node.name) { fail("refused: \"\(node.name)\" records real audio") }
    let result = AXUIElementPerformAction(node.element, kAXPressAction as CFString)
    if result != .success { fail("press failed (\(result.rawValue))") }
case ("fill", 2):
    let node = one(pid, "TextField", rest[0])
    // WebKit reports success but ignores a value set on an unfocused field.
    AXUIElementSetAttributeValue(node.element, kAXFocusedAttribute as CFString, kCFBooleanTrue)
    AXUIElementSetAttributeValue(node.element, kAXValueAttribute as CFString, rest[1] as CFString)
    // Passphrase fields read back as one bullet for each character.
    let wanted = [rest[1], String(repeating: "•", count: rest[1].count)]
    for _ in 0..<20 {
        if wanted.contains(text(node.element, kAXValueAttribute)) { exit(0) }
        usleep(100_000)
    }
    fail("\"\(rest[0])\" holds \"\(text(node.element, kAXValueAttribute))\" after fill")
case ("window-id", 0):
    // The app also owns hidden helper windows, so match the visible one's frame.
    guard let window = window(pid), let frame = frame(window) else { fail("process \(pid) has no window") }
    let windows = CGWindowListCopyWindowInfo([.excludeDesktopElements], kCGNullWindowID) as? [[String: Any]] ?? []
    let own = windows.first {
        guard $0[kCGWindowOwnerPID as String] as? pid_t == pid,
            let bounds = $0[kCGWindowBounds as String] as? NSDictionary
        else { return false }
        return CGRect(dictionaryRepresentation: bounds) == frame
    }
    guard let id = own?[kCGWindowNumber as String] as? Int else { fail("no window to capture") }
    print(id)
default:
    fail("unknown command or wrong number of arguments: \(arguments.dropFirst().joined(separator: " "))")
}
