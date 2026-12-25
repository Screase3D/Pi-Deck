#!/usr/bin/env python3
"""Runs a command in a terminal and answers what it asks, the way a person
does: only after the question can be read. Fails if one never shows up.

  tests/answers.py "Set it up=" "restart=n" -- bash install.sh

Text before the first = has to appear, what follows is typed with Enter."""
import os
import pty
import select
import sys
import time

split = sys.argv.index("--")
questions = [q.split("=", 1) for q in sys.argv[1:split]]
pid, terminal = pty.fork()
if pid == 0:
    os.execvp(sys.argv[split + 1], sys.argv[split + 1:])

seen = ""  # since the last answer
quiet = time.monotonic()
while True:
    if select.select([terminal], [], [], 0.5)[0]:
        try:
            block = os.read(terminal, 65536)
        except OSError:
            block = b""
        if not block:
            break
        text = block.decode(errors="replace")
        sys.stdout.write(text)
        sys.stdout.flush()
        seen += text
        quiet = time.monotonic()
    if questions and questions[0][0] in seen:
        _, answer = questions.pop(0)
        seen = ""
        time.sleep(0.2)
        os.write(terminal, answer.encode() + b"\n")
    elif time.monotonic() - quiet > 120:
        os.kill(pid, 15)
        sys.exit("\nanswers: it waits for something nobody can see")
status = os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])
if questions:
    sys.exit(f"\nanswers: never asked: {questions[0][0]}")
sys.exit(status)
