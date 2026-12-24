#!/usr/bin/python3
"""Plays the approval screen for the real haled: a while after somebody wants to see it, the person agrees.

haled cannot know whether the session was locked before it started, so it shows nothing until the person has
given the password. That comes first here as well; after it, what needs no password is agreed to without one."""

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
    said, waiting, locked, shown = line.makefile(), [], None, False

    def say(**words):
        line.sendall(json.dumps(words).encode() + b"\n")

    try:
        say(op="subscribe")
        for word in map(json.loads, said):
            if word["ev"] == "pending":
                waiting, locked = word["items"], word.get("locked")
            elif word["ev"] == "show":
                shown = True
            else:
                continue
            if shown and locked:
                time.sleep(0.5)
                say(op="reveal", uid=locked["uid"])
            elif shown and waiting:
                shown = False
                time.sleep(1.5)
                say(op="approve", id=waiting[0]["id"], hash=waiting[0]["hash"], **{"with": waiting[0]["needs"]})
    except OSError:  # haled has ended
        pass
