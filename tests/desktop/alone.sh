# Without anything to talk to: no system bus, no services.
. lib.sh
hale-center & center=$!
sleep 4
shot alone-1-status
page 2; shot alone-2-updates
page 3; shot alone-3-memo
page 4; shot alone-4-history
page 5; input tap 28 wait 3000        # Enter: make the report
shot alone-5-report
ok "it stays without the services" kill -0 $center
cost "without services" $center 2
input down 29 tap 16 up 29 wait 800   # Ctrl+Q
wait $center; ok "Ctrl+Q ends it without an error" test $? = 0
[[ $bad == 0 ]]
