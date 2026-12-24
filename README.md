# Hale Merkezi

The one window for the system itself: whether everything is fine, which version runs and which comes
next, how the desktop looks, what the assistant may do, what was done to the computer, and a report for a problem.
Everything about hardware and apps is in Plasma's own settings and in Discover.

    hale-center [status | updates | look | memo | history | help]

It changes nothing by itself. Requests go to `haled` over the system bus, which asks the person on the
approval screen where the rules say so; what the assistant does comes from `hale-session` on the session
bus. Both are described in `CONTRACTS.md` of [core](https://github.com/Hale-Linux/core). When one of
them is missing, the page says so and the rest keeps working.

The page Memo also shows who answers. When Memo knows other assistants, the person chooses between them there; one that is not
ready is first taken to the place where it is signed in or installed. Memo stays connected behind all of them, and the
levels of the page are the same for each. Widgets that were allowed something are listed there, with a way to take it back.

The page Görünüm / Look shows the design in use and the ready ones, chooses night or day, takes changes back, and leads
back to the default. All of that is done by `hale-design` of [design](https://github.com/Hale-Linux/design), run as the
person. The way back to the default asks twice: first the page says what will be gone, then a button at another place has
to be held. Afterwards it can be taken back at once. No key leads there.

## Building

Rust 1.90 or newer. The window is drawn with [ui](https://github.com/Hale-Linux/ui).

    make            # build/hale-center
    make check      # format, lints, tests
    make install DESTDIR=… PREFIX=/usr

Tests need `dbus-daemon`. With `HALE_CENTER_OUT=folder make test` they keep a picture of every page
there: both languages, night and day, ordinary, long and empty content, small and large windows.

`make real CORE=../core` asks the real `haled` and `hale-session` of a built core, on a bus of their own,
and goes the whole way of an update with them. Only `bootc`, `systemd-run`, the step that takes the
accounts along to an older version and the approval screen are played, by the programs in `tests/real`.
It needs `proot`, and root.

`make desktop TREE=…` runs the program in the KWin of an unpacked image, types into it, and measures
what it costs. The services are played by `examples/fake-hale.rs`, which also helps to look at the window
on a computer without Hale:

    cargo run --example fake-hale & DBUS_SYSTEM_BUS_ADDRESS=$DBUS_SESSION_BUS_ADDRESS cargo run

## Where things are

| | |
|---|---|
| `src/app` | the window: what is known, what is going on, what every key means |
| `src/pages` | the six pages |
| `src/bus`, `src/work.rs` | questions and requests to the services, never in the window's thread |
| `src/design.rs`, `src/follow.rs` | runs `hale-design`, and hears when the look was changed elsewhere |
| `src/model`, `src/facts.rs` | what the services and the computer say |
| `src/report` | the report, and what is taken out of it |

## Licence

GPL-3.0-or-later, see `LICENSE`.
