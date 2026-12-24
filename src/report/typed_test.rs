use super::{super::redact::Redactor, *};
use hale_ui::Lang;

fn clean(line: &str) -> String {
    Redactor::new(Lang::En, &[]).clean(line)
}

fn digits(text: &str) -> String {
    text.bytes().map(|b| format!("{b:02X}")).collect()
}

#[test]
fn a_command_keeps_its_program_and_nothing_else() {
    for (line, wanted) in [
        (
            "sudo: ali : TTY=pts/1 ; PWD=/etc ; USER=root ; ENV=KEY=s3cret ; COMMAND=/usr/bin/mount -o password=s3cret //nas/x /mnt",
            "sudo: ali : TTY=pts/1 ; PWD=/etc ; USER=root ; ENV=[command] ; COMMAND=/usr/bin/mount [command]",
        ),
        ("sudo: x : USER=root ; COMMAND=/usr/bin/bash", "sudo: x : USER=root ; COMMAND=/usr/bin/bash"),
        (
            "pkexec: x: Executing command [USER=root] [CWD=/] [COMMAND=/usr/bin/cat /etc/s3cret]",
            "pkexec: x: Executing command [USER=root] [CWD=/] [COMMAND=/usr/bin/cat [command]]",
        ),
        ("crond: (root) CMD (run-parts --s3cret /etc/cron.hourly)", "crond: (root) CMD (run-parts [command])"),
        (
            "systemd: Started run-u5.service - [systemd-run] /usr/bin/tar -xf s3cret.tar.",
            "systemd: Started run-u5.service - [systemd-run] /usr/bin/tar [command]",
        ),
        ("systemd: Started cups.service - CUPS Scheduler.", "systemd: Started cups.service - CUPS Scheduler."),
        (
            "polkitd: authenticated for system-bus-name::1.89 [/usr/bin/kate --open s3cret] (owned by unix-user:root)",
            "polkitd: authenticated for system-bus-name::1.89 [/usr/bin/kate [command]] (owned by unix-user:root)",
        ),
    ] {
        assert_eq!(clean(line), wanted);
    }
}

#[test]
fn places_on_the_web_and_titles_of_windows_go() {
    assert_eq!(
        clean("systemd-resolved: DNSSEC validation failed for question www.example.org IN A: no-signature"),
        "systemd-resolved: DNSSEC validation failed for question [network address 1] IN A: no-signature"
    );
    assert_eq!(clean("I have a question about IN and OUT"), "I have a question about IN and OUT");
    assert_eq!(
        clean("kwin_wayland: KWin::Window(0x55d, caption=\"Fw: \"Dava\" - Posta\") has no buffer"),
        "kwin_wayland: KWin::Window(0x55d, caption=\"[file]\") has no buffer"
    );
}

/// systemd puts the audit of the kernel into the log of every computer without `auditd`, and that is what
/// Hale is.
#[test]
fn the_audit_is_readable_and_tells_nothing_about_a_person() {
    let read = |message: &str| clean(&format!("audit: {}", readable(message)));
    let title = digits("mount\0-o\0password=s3cret\0");
    assert_eq!(read(&format!("PROCTITLE proctitle={title}")), "audit: PROCTITLE proctitle=\"mount [command]\"");
    let command = format!(
        "USER_CMD pid=9 uid=1000 msg='cwd=\"/home/ali/Dava\" cmd={} exe=\"/usr/bin/sudo\" res=success'",
        digits("cat s3cret")
    );
    assert_eq!(
        read(&command),
        "audit: USER_CMD pid=9 uid=1000 msg='cwd=\"/home/[user 1]/[file]\" cmd=\"cat [command]\" exe=\"/usr/bin/sudo\" res=success'"
    );
    assert_eq!(
        read("EXECVE argc=3 a0=\"tar\" a1=\"-xf\" a2=73336372657420C59F"),
        "audit: EXECVE argc=3 a0=\"tar\" a1=\"[command]\" a2=\"[command]\""
    );
    // Numbers that are no texts stay what they are.
    let call = "SYSCALL arch=c000003e syscall=257 a0=7FFE a1=5570 items=1 comm=\"tar\" exe=\"/usr/bin/tar\"";
    assert_eq!(read(call), format!("audit: {call}"));
    assert_eq!(read("SOCKADDR saddr=0200003508080808"), "audit: SOCKADDR saddr=[network address 1]");
}

#[test]
fn a_denied_file_keeps_its_name_only_if_it_belongs_to_the_system() {
    let denied = |name: &str, kind: &str| {
        format!(
            "kernel: audit: type=1400 audit(17.1:2): avc:  denied  {{ read }} for  pid=1 comm=\"x\" name={name} dev=\"dm-0\" tcontext=system_u:object_r:{kind}:s0 tclass=file"
        )
    };
    let name =
        |line: &str| clean(&readable(line)).split("name=").nth(1).unwrap().split(" dev=").next().unwrap().to_owned();
    assert_eq!(name(&denied("\"sysd.sock\"", "hale_var_run_t")), "\"sysd.sock\"");
    assert_eq!(name(&denied("\"s3cret.pdf\"", "user_home_t")), "\"[file]\"");
    assert_eq!(name(&denied(&digits("Dava dosyası.pdf"), "dosfs_t")), "\"[file]\"");
    assert_eq!(name(&denied("\"/mnt/s3cret\"", "etc_t")), "\"[file]\"");
    assert_eq!(name(&denied("(null)", "etc_t")), "(null)");
}
