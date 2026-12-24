#!/usr/bin/python3
"""Plays the approval screen for the real haled: a while after somebody wants to see it, the person agrees."""

import json
import socket
import sys
import time

while True:
    line = socket.socket(socket.AF_UNIX)
    try:
        line.connect(sys.argv[1])
    except OSError:  # no haled yet
        time.sleep(0.1)
        continue
    said, waiting = line.makefile(), []

    def say(**words):
        line.sendall(json.dumps(words).encode() + b"\n")

    try:
        say(op="subscribe")
        for word in map(json.loads, said):
            if word["ev"] == "pending":
                waiting = word["items"]
            elif word["ev"] == "show" and waiting:
                time.sleep(1.5)
                say(op="approve", id=waiting[0]["id"], hash=waiting[0]["hash"], **{"with": waiting[0]["needs"]})
    except OSError:  # haled has ended
        pass
