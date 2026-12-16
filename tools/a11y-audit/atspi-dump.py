#!/usr/bin/env python3
"""Writes the AT-SPI tree of every application on the accessibility bus.

    atspi-dump.py [--app NAME] [--wait SECONDS] [--focus] [--click NAME]

Talks D-Bus directly (python3-dbus), so it needs neither pyatspi nor
PyGObject: the session bus's org.a11y.Bus gives the accessibility bus's
address, the registry's root lists the applications, and each object is read
through org.a11y.atspi.Accessible, plus Value and Text where it has them.

One node a line, indented by depth, in the format of the GPUI dump the
accessibility test writes (`target/tmp/a11y-audit/gpui/<page>.txt`), with
AT-SPI's own role names and states:

    push button "Save" [states=enabled,focusable,sensitive,showing,visible]

`--wait` polls until the tree has stopped changing (the application builds it
a frame after the bus says a screen reader is there). `--focus` prints only
the path to the focused object, to follow the focus after a key press.
`--click NAME` first asks the first object named NAME that has an action to
do its first action (org.a11y.atspi.Action.DoAction, what a screen reader
does to press a button), waits for the tree to settle again, then dumps it.
"""

import argparse
import sys
import time

import dbus

ACCESSIBLE = "org.a11y.atspi.Accessible"
VALUE = "org.a11y.atspi.Value"
TEXT = "org.a11y.atspi.Text"
ACTION = "org.a11y.atspi.Action"
PROPERTIES = "org.freedesktop.DBus.Properties"

# AT-SPI's StateType, in order (at-spi2-core atspi/atspi-constants.h).
STATES = [
    "invalid", "active", "armed", "busy", "checked", "collapsed", "defunct",
    "editable", "enabled", "expandable", "expanded", "focusable", "focused",
    "has-tooltip", "horizontal", "iconified", "modal", "multi-line",
    "multiselectable", "opaque", "pressed", "resizable", "selectable",
    "selected", "sensitive", "showing", "single-line", "stale", "transient",
    "vertical", "visible", "manages-descendants", "indeterminate", "required",
    "truncated", "animated", "invalid-entry", "supports-autocompletion",
    "selectable-text", "is-default", "visited", "checkable", "has-popup",
    "read-only",
]

# States every rendered node has; leaving them out keeps a line readable.
ROUTINE = {"enabled", "sensitive", "showing", "visible", "opaque"}


# AT-SPI's roles in the order of their numbers (AtspiRole; atspi-common 0.13.0
# src/role.rs), which GetRole returns.
ROLES = [
    'invalid', 'accelerator label', 'alert', 'animation', 'arrow', 'calendar',
    'canvas', 'check box', 'check menu item', 'color chooser', 'column header',
    'combo box', 'date editor', 'desktop icon', 'desktop frame', 'dial', 'dialog',
    'directory pane', 'drawing area', 'file chooser', 'filler', 'focus traversable',
    'font chooser', 'frame', 'glass pane', 'html container', 'icon', 'image',
    'internal frame', 'label', 'layered pane', 'list', 'list item', 'menu', 'menu bar',
    'menu item', 'option pane', 'page tab', 'page tab list', 'panel', 'password text',
    'popup menu', 'progress bar', 'button', 'radio button', 'radio menu item',
    'root pane', 'row header', 'scroll bar', 'scroll pane', 'separator', 'slider',
    'spin button', 'split pane', 'status bar', 'table', 'table cell',
    'table column header', 'table row header', 'tearoff menu item', 'terminal', 'text',
    'toggle button', 'tool bar', 'tool tip', 'tree', 'tree table', 'unknown',
    'viewport', 'window', 'extended', 'header', 'footer', 'paragraph', 'ruler',
    'application', 'autocomplete', 'editbar', 'embedded', 'entry', 'chart', 'caption',
    'document frame', 'heading', 'page', 'section', 'redundant object', 'form', 'link',
    'input method window', 'table row', 'tree item', 'document spreadsheet',
    'document presentation', 'document text', 'document web', 'document email',
    'comment', 'list box', 'grouping', 'image map', 'notification', 'info bar',
    'level bar', 'title bar', 'block quote', 'audio', 'video', 'definition', 'article',
    'landmark', 'log', 'marquee', 'math', 'rating', 'timer', 'static', 'math fraction',
    'math root', 'subscript', 'superscript', 'description list', 'description term',
    'description value', 'footnote', 'content deletion', 'content insertion', 'mark',
    'suggestion', 'push button menu',
]


def a11y_bus():
    session = dbus.SessionBus()
    launcher = session.get_object("org.a11y.Bus", "/org/a11y/bus")
    address = dbus.Interface(launcher, "org.a11y.Bus").GetAddress()
    return dbus.bus.BusConnection(str(address))


class Node:
    def __init__(self, bus, name, path):
        self.bus = bus
        self.name = str(name)
        self.path = str(path)
        self.obj = bus.get_object(self.name, self.path, introspect=False)

    def call(self, method, *args, interface=ACCESSIBLE):
        return getattr(self.obj, method)(*args, dbus_interface=interface)

    def prop(self, interface, key):
        return self.call("Get", interface, key, interface=PROPERTIES)

    def children(self):
        return [Node(self.bus, n, p) for (n, p) in self.call("GetChildren")]

    def states(self):
        words = self.call("GetState")
        names = []
        for word_index, word in enumerate(words):
            for bit in range(32):
                if int(word) & (1 << bit):
                    index = word_index * 32 + bit
                    names.append(STATES[index] if index < len(STATES) else f"state{index}")
        return names

    def line(self):
        # AccessKit's server (accesskit_unix 0.24.2 src/atspi/interfaces/
        # accessible.rs) has GetRole, not GetRoleName, and its
        # GetLocalizedRoleName is the role description, which is mostly empty.
        role_number = int(self.call("GetRole"))
        role = ROLES[role_number] if role_number < len(ROLES) else f"role{role_number}"
        label = str(self.prop(ACCESSIBLE, "Name"))
        description = str(self.prop(ACCESSIBLE, "Description"))
        interfaces = [str(i) for i in self.call("GetInterfaces")]
        facts = []
        if description:
            facts.append(f"description={quote(description)}")
        if VALUE in interfaces:
            for key, word in (("CurrentValue", "numeric"), ("MinimumValue", "min"),
                              ("MaximumValue", "max"), ("MinimumIncrement", "step")):
                try:
                    facts.append(f"{word}={number(self.prop(VALUE, key))}")
                except dbus.DBusException:
                    pass
        if TEXT in interfaces:
            try:
                count = int(self.prop(TEXT, "CharacterCount"))
                text = str(self.call("GetText", 0, count, interface=TEXT))
                facts.append(f"text={quote(text)}")
            except dbus.DBusException:
                pass
        states = self.states()
        shown = [s for s in states if s not in ROUTINE]
        if "enabled" not in states and "sensitive" not in states and role != "application":
            shown.append("DISABLED")
        if shown:
            facts.append("states=" + ",".join(shown))
        try:
            attributes = {str(k): str(v) for k, v in self.call("GetAttributes").items()}
        except dbus.DBusException:
            attributes = {}
        for key in sorted(attributes):
            if key in ("toolkit",):
                continue
            facts.append(f"{key}={quote(attributes[key])}")
        extra = [i.rsplit(".", 1)[1] for i in interfaces
                 if i not in (ACCESSIBLE, "org.a11y.atspi.Component")]
        if extra:
            facts.append("interfaces=" + ",".join(extra))
        out = role
        if label:
            out += f" {quote(label)}"
        if facts:
            out += " [" + " ".join(facts) + "]"
        return out, "focused" in states


def quote(text):
    return '"' + text.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n") + '"'


def number(value):
    value = float(value)
    return str(int(value)) if value == int(value) else str(value)


def walk(node, depth, out, focus_path, path):
    try:
        text, focused = node.line()
    except dbus.DBusException as error:
        out.append("  " * depth + f"<unreadable: {error.get_dbus_name()}: {error.get_dbus_message()}>")
        return
    out.append("  " * depth + text)
    here = path + [text]
    if focused:
        focus_path.extend(here)
    for child in node.children():
        walk(child, depth + 1, out, focus_path, here)


def named(node, name, found):
    """Every object, depth first, named `name` that has an action."""
    try:
        if str(node.prop(ACCESSIBLE, "Name")) == name and ACTION in [
            str(i) for i in node.call("GetInterfaces")
        ]:
            found.append(node)
        children = node.children()
    except dbus.DBusException:
        return found
    for child in children:
        named(child, name, found)
    return found


def click(bus, target):
    """Does the first action of the object named `target`: `NAME`, or
    `NAME#N` for the Nth such object (from 1)."""
    name, _, nth = target.rpartition("#") if "#" in target else (target, "", "1")
    index = int(nth) - 1
    found = []
    for app in applications(bus):
        named(app, name, found)
    if len(found) <= index:
        print(f"# {len(found)} objects named {name!r} have an action; asked for #{index + 1}",
              file=sys.stderr)
        return False
    node = found[index]
    actions = node.call("GetActions", interface=ACTION)
    action = str(actions[0][0]) if actions else "?"
    node.call("DoAction", dbus.Int32(0), interface=ACTION)
    print(f"# did {action!r} on {name!r} #{index + 1}", file=sys.stderr)
    return True


def settle(bus, app_name, seconds):
    deadline = time.time() + seconds
    previous = None
    while True:
        lines, focus = dump(bus, app_name)
        # Before GPUI builds its tree the application holds only an empty
        # window; wait for more than that.
        if previous is not None and lines == previous and len(lines) > 2:
            return lines, focus
        if time.time() >= deadline:
            return lines, focus
        previous = lines
        time.sleep(1.0)


def applications(bus):
    root = Node(bus, "org.a11y.atspi.Registry", "/org/a11y/atspi/accessible/root")
    return root.children()


def dump(bus, app_name):
    out, focus = [], []
    for app in applications(bus):
        try:
            name = str(app.prop(ACCESSIBLE, "Name"))
        except dbus.DBusException:
            continue
        if app_name and app_name not in name:
            continue
        walk(app, 0, out, focus, [])
    return out, focus


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--app", default="", help="only applications whose name holds this")
    parser.add_argument("--wait", type=float, default=0.0,
                        help="poll up to this many seconds for the tree to settle")
    parser.add_argument("--click", default="",
                        help="do the first action of the object with this name (NAME#N: the Nth), "
                        "then dump")
    parser.add_argument("--focus", action="store_true",
                        help="print the path to the focused object only")
    args = parser.parse_args()
    bus = a11y_bus()
    lines, focus = settle(bus, args.app, args.wait)
    if args.click:
        if not click(bus, args.click):
            return 2
        time.sleep(1.0)
        lines, focus = settle(bus, args.app, max(args.wait, 5.0))
    if args.focus:
        print("\n".join(focus) if focus else "<nothing focused>")
    else:
        print("\n".join(lines))
    return 0 if len(lines) > 2 else 1


if __name__ == "__main__":
    sys.exit(main())
