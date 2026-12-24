# Hale Merkezi

The one window for the system itself: whether everything is fine, which version runs and which comes
next, what the assistant may do, what was done to the computer, and a report for a problem.
Everything about hardware and apps is in Plasma's own settings and in Discover.

    hale-center [status | updates | memo | history | help]

It changes nothing by itself. Requests go to `haled` over the system bus, which asks the person on the
approval screen where the rules say so; what the assistant does comes from `hale-session` on the session
bus. Both are described in `CONTRACTS.md` of [core](https://github.com/Hale-Linux/core). When one of
them is missing, the page says so and the rest keeps working.

## Building

Rust 1.90 or newer. The window is drawn with [ui](https://github.com/Hale-Linux/ui).

    make            # build/hale-center
    make check      # format, lints, tests
    make install DESTDIR=… PREFIX=/usr

Tests need `dbus-daemon`. With `HALE_CENTER_OUT=folder make test` they keep a picture of every page
there: both languages, night and day, ordinary, long and empty content, small and large windows.

## Where things are

| | |
|---|---|
| `src/app` | the window: what is known, what is going on, what every key means |
| `src/pages` | the five pages |
| `src/bus`, `src/work.rs` | questions and requests to the services, never in the window's thread |
| `src/model`, `src/facts.rs` | what the services and the computer say |
| `src/report` | the report, and what is taken out of it |
