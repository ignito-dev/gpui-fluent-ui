// ax-dump.swift --pid <pid> --out <out.txt> [--wait <s>] [--press <name>]
//
// Writes the macOS Accessibility (AX) tree of one process's windows: what
// VoiceOver is given. One element a line, indented by depth, in the format
// of the other dumps:
//   AXButton "Save" [enabled focused]
//
// Reading another process's AX tree needs the reading process to be trusted
// for Accessibility (System Settings > Privacy & Security > Accessibility).
// When it is not, this writes that, with AXIsProcessTrusted's answer and the
// error the first read returned, and exits 2; it never asks for the
// permission (no prompt option is passed).
//
// With --press, the first element whose title or description is <name> gets
// AXPress after the first dump, and the tree is written again to the same
// path with .clicked.txt in place of .txt.
import ApplicationServices
import Foundation

var pid: pid_t = 0
var out = ""
var wait = 25.0
var press = ""
var arguments = CommandLine.arguments.dropFirst().makeIterator()
while let flag = arguments.next() {
    let value = arguments.next() ?? ""
    switch flag {
    case "--pid": pid = pid_t(value) ?? 0
    case "--out": out = value
    case "--wait": wait = Double(value) ?? wait
    case "--press": press = value
    default:
        FileHandle.standardError.write("unknown flag \(flag)\n".data(using: .utf8)!)
        exit(64)
    }
}
guard pid > 0, !out.isEmpty else {
    FileHandle.standardError.write("usage: ax-dump --pid <pid> --out <out.txt>\n".data(using: .utf8)!)
    exit(64)
}

func write(_ text: String, to path: String) {
    try? text.write(toFile: path, atomically: true, encoding: .utf8)
}

func attribute(_ element: AXUIElement, _ name: String) -> AnyObject? {
    var value: CFTypeRef?
    guard AXUIElementCopyAttributeValue(element, name as CFString, &value) == .success else {
        return nil
    }
    return value
}

func string(_ element: AXUIElement, _ name: String) -> String? {
    guard let value = attribute(element, name) else { return nil }
    if let text = value as? String { return text.isEmpty ? nil : text }
    if let number = value as? NSNumber { return number.stringValue }
    return nil
}

func quoted(_ text: String) -> String {
    let escaped = text
        .replacingOccurrences(of: "\\", with: "\\\\")
        .replacingOccurrences(of: "\"", with: "\\\"")
        .replacingOccurrences(of: "\n", with: "\\n")
    return "\"\(escaped)\""
}

func describe(_ element: AXUIElement) -> String {
    var line = string(element, kAXRoleAttribute) ?? "<no role>"
    if let subrole = string(element, kAXSubroleAttribute) { line += "/\(subrole)" }
    let title = string(element, kAXTitleAttribute)
    let description = string(element, kAXDescriptionAttribute)
    if let name = title ?? description { line += " " + quoted(name) }
    var facts: [String] = []
    if title != nil, let description { facts.append("description=" + quoted(description)) }
    if let help = string(element, kAXHelpAttribute) { facts.append("help=" + quoted(help)) }
    if let value = string(element, kAXValueAttribute) { facts.append("value=" + quoted(value)) }
    if let placeholder = string(element, kAXPlaceholderValueAttribute) {
        facts.append("placeholder=" + quoted(placeholder))
    }
    if let enabled = attribute(element, kAXEnabledAttribute) as? Bool, !enabled {
        facts.append("DISABLED")
    }
    if let focused = attribute(element, kAXFocusedAttribute) as? Bool, focused {
        facts.append("FOCUSED")
    }
    if let selected = attribute(element, kAXSelectedAttribute) as? Bool {
        facts.append("selected=\(selected)")
    }
    if let expanded = attribute(element, kAXExpandedAttribute) as? Bool {
        facts.append("expanded=\(expanded)")
    }
    for (key, name) in [
        ("min", kAXMinValueAttribute), ("max", kAXMaxValueAttribute),
        ("level", kAXDisclosureLevelAttribute), ("index", kAXIndexAttribute),
        ("id", kAXIdentifierAttribute),
    ] {
        if let value = string(element, name) { facts.append("\(key)=\(value)") }
    }
    if facts.isEmpty { return line }
    return line + " [" + facts.joined(separator: " ") + "]"
}

func children(_ element: AXUIElement) -> [AXUIElement] {
    (attribute(element, kAXChildrenAttribute) as? [AXUIElement]) ?? []
}

func walk(_ element: AXUIElement, _ depth: Int, _ lines: inout [String]) {
    lines.append(String(repeating: "  ", count: depth) + describe(element))
    for child in children(element) { walk(child, depth + 1, &lines) }
}

func dump(_ app: AXUIElement) -> [String] {
    var lines: [String] = []
    walk(app, 0, &lines)
    return lines
}

// The first read wakes AccessKit's adapter, which makes GPUI build its tree
// on the next frame; read until two dumps agree.
func settled(_ app: AXUIElement) -> String {
    var previous = ""
    let deadline = Date().addingTimeInterval(wait)
    while true {
        let lines = dump(app)
        let text = lines.joined(separator: "\n")
        if (text == previous && lines.count > 2) || Date() > deadline { return text }
        previous = text
        Thread.sleep(forTimeInterval: 1)
    }
}

func find(_ element: AXUIElement, _ name: String) -> AXUIElement? {
    if string(element, kAXTitleAttribute) == name || string(element, kAXDescriptionAttribute) == name {
        return element
    }
    for child in children(element) {
        if let found = find(child, name) { return found }
    }
    return nil
}

let app = AXUIElementCreateApplication(pid)
var probe: CFTypeRef?
let first = AXUIElementCopyAttributeValue(app, kAXWindowsAttribute as CFString, &probe)
if first != .success {
    write(
        """
        not read: AXIsProcessTrusted() is \(AXIsProcessTrusted()), and reading the windows of \
        pid \(pid) returned AXError \(first.rawValue)\(first == .apiDisabled ? " (apiDisabled: this process is not trusted for Accessibility)" : "")

        """, to: out)
    exit(2)
}
write(settled(app) + "\n", to: out)
if !press.isEmpty {
    guard let target = find(app, press) else {
        write("nothing named \(quoted(press))\n", to: out + ".err")
        exit(1)
    }
    AXUIElementPerformAction(target, kAXPressAction as CFString)
    Thread.sleep(forTimeInterval: 2)
    let clicked = out.hasSuffix(".txt") ? String(out.dropLast(4)) + ".clicked.txt" : out + ".clicked"
    write(settled(app) + "\n", to: clicked)
}
