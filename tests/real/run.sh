#!/bin/bash
# Runs a test program against the real services of core: once as a person who administers the computer,
# once as somebody else. What haled needs of the system is played by the programs next to this one.
# usage, see the Makefile: HALE_CORE=… run.sh PROGRAM [ARGUMENT…]
# It needs proot, and root, because haled takes approvals only from root.
set -euo pipefail
here=$(realpath "$(dirname "$0")") lab=$(mktemp -d /tmp/real.XXXX) out=${HALE_CENTER_OUT:-}
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$lab"' EXIT

for admins in deniz ""; do
    home=$lab/${admins:-other}
    mkdir -p "$home"/{run,tmp}
    cp -r "$HALE_CORE"/{build,data,demo} "$1" "$home/"
    { grep -v ':1000:' /etc/passwd; echo "deniz:x:1000:1000:Deniz:/person:/bin/sh"; } >"$home/passwd"
    { grep -v '^wheel:' /etc/group; echo "wheel:x:10:$admins"; } >"$home/group"
    chmod 755 "$lab" && chown -R 1000:1000 "$home"
    python3 "$here/approve.py" "$home/run/approve.sock" &
    failed=0
    # PROOT_NO_SECCOMP: otherwise proot leaves a register changed that Rust relies on.
    PROOT_NO_SECCOMP=1 proot --kill-on-exit -b "$home:/person" -b "$home/run:/run/pretended" \
        -b "$home/passwd:/etc/passwd" -b "$home/group:/etc/group" \
        -b "$here/bootc:/usr/bin/bootc" -b "$here/bootc:/usr/bin/rpm-ostree" -b "$here/systemd-run:/usr/bin/systemd-run" \
        -b "$here/carry:/usr/libexec/hale/haled" \
        env HOME=/person TMPDIR=/person/tmp HALE_CORE=/person ${out:+HALE_CENTER_OUT=/person/out} \
        setpriv --reuid=1000 --regid=1000 --clear-groups "/person/$(basename "$1")" "${@:2}" || failed=1
    kill $! && wait $! || true
    [[ -z $out ]] || { mkdir -p "$out" && cp -r "$home/out/." "$out/"; }
    [[ $failed == 0 ]]
done
