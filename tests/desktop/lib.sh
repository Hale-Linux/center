# What the tests in KWin have in common. Each of them runs through tests/wayland/kwin.sh of ui.
bad=0
ok() { if "${@:2}"; then echo "ok      $1"; else echo "FAILED  $1"; bad=1; fi; }
# end: the last line of a test. The Makefile looks for its word, because proot returns the status of
# whichever process ends last, and that may be one of the desktop's.
end() { [[ $bad == 0 ]] && echo passed; }
# kwin JAVASCRIPT: does something with the windows of the program, each of them as w
kwin() {
  echo "for (const w of workspace.windowList()) if (w.desktopFileName == 'org.halelinux.center') { $1 }" >/run-test/do.js
  local id; id=$(gdbus call --session --dest org.kde.KWin --object-path /Scripting \
    --method org.kde.kwin.Scripting.loadScript /run-test/do.js "do$SECONDS$RANDOM")
  id=${id//[^0-9]/}
  gdbus call --session --dest org.kde.KWin --object-path "/Scripting/Script$id" --method org.kde.kwin.Script.run >/dev/null
  sleep 1
}
switches() { cat "/proc/$1"/task/*/status | awk '/ctxt_switches/ {n += $2} END {print n}'; }
ticks() { awk '{print $14 + $15}' "/proc/$1/stat"; }
# cost NAME PID MOST: its memory, and that it wakes up no more often than this in five seconds
cost() {
  local s t; s=$(switches "$2") t=$(ticks "$2"); sleep 5
  s=$(($(switches "$2") - s)) t=$(($(ticks "$2") - t))
  echo "cost    $1: $(awk '/^(Rss|Pss|Private_Dirty):/ {printf "%s %.1f MB, ", $1, $2 / 1024}' "/proc/$2/smaps_rollup")\
$(awk '/^(VmHWM|Threads)/ {printf "%s %s, ", $1, $2}' "/proc/$2/status")$s switches and $t ticks in 5 s"
  ok "$1: at most $3 switches" test "$s" -le "$3"
}
page() { input down 29 tap $(($1 + 1)) up 29 wait 700; }  # Ctrl and a number
# pretend: both services appear on the session bus
pretend() {
  export DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS
  fake-hale >/run-test/calls & fake=$!
  sleep 1
}
# What the bus starts, such as Plasma's question before a restart, needs a screen as well.
gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
  --method org.freedesktop.DBus.UpdateActivationEnvironment \
  "{'WAYLAND_DISPLAY': '$WAYLAND_DISPLAY', 'QT_QPA_PLATFORM': 'wayland', 'LANG': '$LANG'}" >/dev/null
# KWin makes the screen larger for --scale, but does not scale it.
[[ $SCALE == 1 ]] || { kscreen-doctor "output.1.scale.$SCALE"; sleep 1; }
install -Dm644 /run-test/bin/org.halelinux.center.desktop ~/.local/share/applications/org.halelinux.center.desktop
