# The pages in an ordinary, a hidden and a large window, and what they cost.
. lib.sh
pretend
hale-center & center=$!
sleep 4
shot window-1-status
page 3; shot window-2-memo
cost "at rest" $center 2
page 4; input tap 15 tap 108 tap 108 wait 300   # Tab, down, down
shot window-3-history
cost "with a moving ring" $center 2500         # 60 pictures a second, each a few; more on a busy computer
kwin 'w.minimized = true;'
cost "out of sight" $center 120                 # the toolkit looks four times a second whether it is seen again
kwin 'w.minimized = false; workspace.activeWindow = w; w.setMaximize(true, true);'
shot window-4-maximized
LANG=en_US.UTF-8 hale-center help & second=$!   # for somebody who speaks English
sleep 3
shot window-5-second
ok "a second start opens a second window" kill -0 $center $second
kwin 'w.closeWindow();'
wait $center; ok "the window closes" test $? = 0
wait $second; ok "the second one too" test $? = 0
kill $fake
end
