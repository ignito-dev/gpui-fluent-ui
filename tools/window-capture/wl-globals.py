#!/usr/bin/env python3
"""Lists the globals a Wayland compositor advertises.

usage: XDG_RUNTIME_DIR=... WAYLAND_DISPLAY=... wl-globals.py [interface ...]

With no arguments, prints every global as "interface version". With
arguments, prints one line per named interface and exits 1 if any is missing.
It is how to find out whether a compositor can scale fractionally
(`wp_fractional_scale_manager_v1`) or decorate windows itself
(`zxdg_decoration_manager_v1`) without reading its source. Standard library
only; it speaks the wire protocol directly.
"""
import os
import socket
import struct
import sys

path = os.environ.get("WAYLAND_DISPLAY", "wayland-0")
if not os.path.isabs(path):
    path = os.path.join(os.environ["XDG_RUNTIME_DIR"], path)
sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
sock.connect(path)


def request(obj, opcode, payload):
    sock.sendall(struct.pack("<IHH", obj, opcode, 8 + len(payload)) + payload)


# wl_display is object 1. get_registry(new_id 2), then sync(new_id 3): the
# compositor sends every global and then the sync callback's `done`.
request(1, 1, struct.pack("<I", 2))
request(1, 0, struct.pack("<I", 3))

found = {}
buffer = b""
done = False
while not done:
    chunk = sock.recv(65536)
    if not chunk:
        break
    buffer += chunk
    while len(buffer) >= 8:
        obj, opcode, size = struct.unpack_from("<IHH", buffer)
        if len(buffer) < size:
            break
        body, buffer = buffer[8:size], buffer[size:]
        if obj == 2 and opcode == 0:  # wl_registry.global(name, interface, version)
            length = struct.unpack_from("<I", body, 4)[0]
            interface = body[8 : 8 + length - 1].decode()
            version = struct.unpack_from("<I", body, 8 + (length + 3) // 4 * 4)[0]
            found[interface] = version
        elif obj == 3:  # wl_callback.done
            done = True

wanted = sys.argv[1:]
if not wanted:
    for interface, version in sorted(found.items()):
        print(interface, version)
    sys.exit(0)
for interface in wanted:
    print(interface, found.get(interface, "missing"))
sys.exit(0 if all(i in found for i in wanted) else 1)
