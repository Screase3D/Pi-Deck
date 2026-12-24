#!/usr/bin/env python3
"""Talks to a virtual machine: qmp.py SOCKET shot FILE.png | text … | key NAME"""
import json
import socket
import sys
import time

path, what, *rest = sys.argv[1:]
connection = socket.socket(socket.AF_UNIX)
connection.connect(path)
stream = connection.makefile("rw")


def ask(command, **arguments):
    stream.write(json.dumps({"execute": command, "arguments": arguments}) + "\n")
    stream.flush()
    while True:
        answer = json.loads(stream.readline())
        if "error" in answer:
            sys.exit(f"{command}: {answer['error']['desc']}")
        if "return" in answer:
            return answer["return"]


def press(*names):
    keys = [{"type": "qcode", "data": name} for name in names]
    ask("send-key", keys=keys, **{"hold-time": 60})
    time.sleep(0.12)


stream.readline()
ask("qmp_capabilities")
if what == "shot":
    ask("screendump", filename=rest[0], format="png")
elif what == "text":
    for letter in rest[0]:
        press(letter)
elif what == "key":
    press(*rest)
