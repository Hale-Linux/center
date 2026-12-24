# The whole way of an update with nothing but Enter, up to Plasma's own question.
. lib.sh
pretend
hale-center updates & center=$!
sleep 4
shot update-1-page
input tap 28 wait 1500; shot update-2-found
input tap 28 wait 1500; shot update-3-asked
until grep -q ShowApproval /run-test/calls; do sleep 0.5; done
sleep 8; shot update-4-downloading    # it is approved after six
until grep -q downloaded /run-test/calls; do sleep 0.5; done
input wait 1000 tap 28; sleep 6       # Plasma asks before the restart
shot update-5-restart
input tap 1 wait 1000                 # Esc: not now
shot update-6-ready
ok "it is still there" kill -0 $center
sed 's/^/called  /' /run-test/calls
ok "the download is asked for once" test "$(grep -c bootc_upgrade /run-test/calls)" = 1
kwin 'w.closeWindow();'
wait $center; ok "the window closes" test $? = 0
kill $fake
end
