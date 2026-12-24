use super::*;

fn names() -> Vec<Name> {
    let name = |kind, text: &str, same_as| Name { kind, text: text.to_owned(), same_as };
    vec![
        name(Kind::User, "sdenizk", 1),
        name(Kind::User, "Şeyma Deniz Kaya", 1),
        name(Kind::User, "Şeyma", 1),
        name(Kind::User, "Deniz", 1),
        name(Kind::User, "can", 2),
        name(Kind::Host, "seyma-dizustu", 3),
        name(Kind::Host, "hale", 4),
        name(Kind::Network, "Kayalar 5G", 5),
        name(Kind::Network, "Köşk", 6),
        name(Kind::Network, "home", 7),
        name(Kind::Serial, "S64DNX0R312345", 8),
        name(Kind::Device, "Şeyma’nın kulaklığı", 9),
    ]
}

fn clean(text: &str) -> String {
    Redactor::new(Lang::En, &names()).clean(text)
}

#[test]
fn names_go_wherever_they_stand() {
    for (line, wanted) in [
        (
            "session opened for user sdenizk(uid=1000) by (uid=0)",
            "session opened for user [user 1](uid=1000) by (uid=0)",
        ),
        ("Hello SDENIZK, sdenizk! sdenizk2", "Hello [user 1], [user 1]! [user 1]2"),
        ("Denizli is a city, Köşker a name", "Denizli is a city, Köşker a name"),
        ("name: Şeyma Deniz Kaya", "name: [user 1]"),
        ("ŞEYMA and şeyma", "[user 1] and [user 1]"),
        ("Şeyma’nın kulaklığı connected", "[device name 1] connected"),
        ("seyma-dizustu login: x", "[computer name] login: x"),
        ("Set hostname to <hale>.", "Set hostname to <hale>."),
        ("Starting hale-update.service", "Starting hale-update.service"),
        ("associated with Kayalar 5G now", "associated with [network name 1] now"),
        ("ssid=\"Köşk\" and SSID='K\\xc3\\xb6\\xc5\\x9fk'", "ssid=\"[network name 1]\" and SSID='[network name 1]'"),
        ("open http://x/K%C3%B6%C5%9Fk", "open http://x/[network name 1]"),
        (
            "/dev/disk/by-id/nvme-Samsung_SSD_980_S64DNX0R312345_1",
            "/dev/disk/by-id/nvme-Samsung_SSD_980_[serial number 1]_1",
        ),
    ] {
        assert_eq!(clean(line), wanted);
    }
}

#[test]
fn a_name_that_is_an_ordinary_word_only_goes_where_a_name_has_to_be() {
    for (line, wanted) in [
        ("you can not do that", "you can not do that"),
        ("can: controller area network core", "can: controller area network core"),
        ("New session 2 of user can.", "New session 2 of user [user 1]."),
        (
            "pam_unix(sudo:session): session opened for user root(uid=0) by can(uid=1001)",
            "pam_unix(sudo:session): session opened for user root(uid=0) by [user 1](uid=1001)",
        ),
        ("uid=1001(can) gid=1001(can)", "uid=1001([user 1]) gid=1001([user 1])"),
        ("can@seyma-dizustu:~$", "[user 1]@[computer name]:~$"),
        ("cd /home/can/.config", "cd /home/[user 1]/.config"),
        ("go home now", "go home now"),
        ("connection 'home' is up", "connection '[network name 1]' is up"),
    ] {
        assert_eq!(clean(line), wanted);
    }
}

#[test]
fn addresses_and_ids_are_known_by_their_shape() {
    for (line, wanted) in [
        ("wlp3s0: associate with 3c:06:30:12:ab:cd (try 1/3)", "wlp3s0: associate with [hardware address 1] (try 1/3)"),
        (
            "a 3C-06-30-12-AB-CD b dev_3c_06_30_12_ab_cd/player0",
            "a [hardware address 1] b dev_[hardware address 1]/player0",
        ),
        ("‘3c:06:30:12:ab:cd’", "‘[hardware address 1]’"),
        ("enx3c063012abcd: link up, enp3s0: link up", "[hardware address 1]: link up, enp3s0: link up"),
        ("client-id 01:3c:06:30:12:ab:cd", "client-id [hardware address 1]"),
        ("pci 0000:00:14.0: [8086:a0ed] at 10:12:33", "pci 0000:00:14.0: [8086:a0ed] at 10:12:33"),
        (
            "DHCPACK of 192.168.1.20 from 192.168.1.1, again 192.168.1.20",
            "DHCPACK of [network address 1] from [network address 2], again [network address 1]",
        ),
        ("range 192.168.1.10-192.168.1.50.", "range [network address 1]-[network address 2]."),
        ("on 127.0.0.1:631 and 0.0.0.0, mDNS 224.0.0.251", "on 127.0.0.1:631 and 0.0.0.0, mDNS 224.0.0.251"),
        ("kernel 7.1.0.5-200.fc45, lib-1.2.3.4, 1.2.3.4.5", "kernel 7.1.0.5-200.fc45, lib-1.2.3.4, 1.2.3.4.5"),
        ("address fe80::3e06:30ff:fe12:abcd%wlp3s0, ::1", "address [network address 1]%wlp3s0, ::1"),
        (
            "2001:db8:0:0:0:0:0:17 [2a02:e0::17]:443 fe80::/64",
            "[network address 1] [[network address 2]]:443 [network address 3]/64",
        ),
        ("from ::ffff:192.168.1.20 port 22", "from [network address 1] port 22"),
        ("QObject::connect, std::string, at 23:59:59.123", "QObject::connect, std::string, at 23:59:59.123"),
        ("root=UUID=8c1a0b52-77aa-4d1c-9e3f-0123456789ab ro", "root=UUID=[id 1] ro"),
        (
            "cryptsetup@luks\\x2d8c1a0b52\\x2d77aa\\x2d4d1c\\x2d9e3f\\x2d0123456789ab.service",
            "cryptsetup@luks\\x2d[id 1].service",
        ),
        ("UUID=1A2B-3C4D /boot/efi", "UUID=[id 1] /boot/efi"),
        ("Expecting device /dev/disk/by-uuid/1A2B-3C4D...", "Expecting device /dev/disk/by-uuid/[id 1]..."),
        (
            "systemd-fsck@dev-disk-by\\x2duuid-1A2B\\x2d3C4D.service: /dev/disk/by-uuid/1A2B-3C4D",
            "systemd-fsck@dev-disk-by\\x2duuid-[id 1].service: /dev/disk/by-uuid/[id 1]",
        ),
        (
            "/dev/disk/by-uuid/8c1a0b52-77aa-4d1c-9e3f-0123456789ab is \
             dev-disk-by\\x2duuid-8c1a0b52\\x2d77aa\\x2d4d1c\\x2d9e3f\\x2d0123456789ab.device",
            "/dev/disk/by-uuid/[id 1] is dev-disk-by\\x2duuid-[id 1].device",
        ),
        ("Machine ID: 0123456789abcdef0123456789abcdef", "Machine ID: [id 1]"),
        ("write to seyma.kaya@example.com.tr.", "write to [e-mail address 1]."),
        ("şule@example.org", "[e-mail address 1]"),
        ("user@1000.service, getty@tty1.service, a@b", "user@1000.service, getty@tty1.service, a@b"),
    ] {
        assert_eq!(clean(line), wanted);
    }
    let digest = "sha256:0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    assert_eq!(clean(digest), digest, "the version of the system is no secret");
}

#[test]
fn serial_numbers_go_and_other_numbers_stay() {
    for (line, wanted) in [
        ("usb 1-2: SerialNumber: 4C530001160510115270", "usb 1-2: SerialNumber: [serial number 1]"),
        (
            "usb 1-2: New USB device strings: Mfr=1, Product=2, SerialNumber=3",
            "usb 1-2: New USB device strings: Mfr=1, Product=2, SerialNumber=3",
        ),
        (
            "/dev/sda, WDC WD10, S/N:WD-WCC4J1234567, WWN:5-0014ee-2b0d3f2a1, FW:01.01A01",
            "/dev/sda, WDC WD10, S/N:[serial number 1], WWN:[serial number 2], FW:01.01A01",
        ),
        ("wwn-0x5000c500a1b2c3d4 nvme-eui.0025388b01b2c3d4", "wwn-[serial number 1] nvme-eui.[serial number 2]"),
        ("Serial: 8250/16550 driver, 32 ports", "Serial: 8250/16550 driver, 32 ports"),
        (
            "/dev/disk/by-id/usb-SanDisk_Cruzer_4C530001160510115270-0:0-part1",
            "/dev/disk/by-id/usb-SanDisk_Cruzer_[serial number 1]-0:0-part1",
        ),
        (
            "dev-disk-by\\x2did-usb\\x2dSanDisk_Cruzer_4C530001160510115270\\x2d0:0.device",
            "dev-disk-by\\x2did-usb\\x2dSanDisk_Cruzer_[serial number 1]\\x2d0:0.device",
        ),
        ("serial-getty@ttyS0.service", "serial-getty@ttyS0.service"),
    ] {
        assert_eq!(clean(line), wanted);
    }
}

#[test]
fn files_of_the_person_are_cut_and_settings_stay() {
    for (line, wanted) in [
        ("open \"/home/sdenizk/Belgeler/Eski sevgilim.odt\" failed", "open \"/home/[user 1]/[file]\" failed"),
        (
            "cannot read /home/sdenizk/Resimler/yaz 2025.jpg: No such file",
            "cannot read /home/[user 1]/[file]: No such file",
        ),
        ("/home/sdenizk/.config/kwinrc changed", "/home/[user 1]/.config/kwinrc changed"),
        ("/home/sdenizk/.local/share/Trash/files/mektup.txt", "/home/[user 1]/.local/share/Trash/[file]"),
        (
            "Mounted /dev/sdb1 at /run/media/sdenizk/KASA on behalf of uid 1000",
            "Mounted /dev/sdb1 at /run/media/[user 1]/[file]",
        ),
        ("PWD=/home/baska ; USER=root", "PWD=/home/[user 1] ; USER=root"),
        ("/var/home/sdenizk", "/var/home/[user 1]"),
        ("/home/ is a folder", "/home/ is a folder"),
        ("/dev/disk/by-label/YAZ\\x20TATILI: ok", "/dev/disk/by-label/[device name 1]: ok"),
        ("dev-disk-by\\x2dlabel-YAZ.device", "dev-disk-by\\x2dlabel-[device name 1].device"),
    ] {
        assert_eq!(clean(line), wanted);
    }
}

#[test]
fn networks_go_even_if_nobody_knows_them_any_more() {
    for (line, wanted) in [
        (
            "wlp3s0: SME: Trying to authenticate with 3c:06:30:12:ab:cd (SSID='Kafe Mola' freq=5180 MHz)",
            "wlp3s0: SME: Trying to authenticate with [hardware address 1] (SSID='[network name 1]' freq=5180 MHz)",
        ),
        ("Config: added 'ssid' value 'Ali'nin evi'", "Config: added 'ssid' value '[network name 1]'"),
        (
            "Activation: (wifi) connection 'Kafe Mola' has security, and secrets exist.",
            "Activation: (wifi) connection '[network name 1]' has security, and secrets exist.",
        ),
        ("Connected to wireless network \"Kafe Mola\"", "Connected to wireless network \"[network name 1]\""),
        (
            "policy: set 'Kafe Mola' (wlp3s0) as default for IPv4 routing and DNS",
            "policy: set '[network name 1]' (wlp3s0) as default for IPv4 routing and DNS",
        ),
        (
            "audit: op=\"connection-activate\" uuid=\"8c1a0b52-77aa-4d1c-9e3f-0123456789ab\" name=\"Mola\" pid=9",
            "audit: op=\"connection-activate\" uuid=\"[id 1]\" name=\"[network name 1]\" pid=9",
        ),
        (
            "event: connect-info, ssid: Kafe Mola, bss: 3c:06:30:12:ab:cd",
            "event: connect-info, ssid: [network name 1], bss: [hardware address 1]",
        ),
        ("SSID=''", "SSID=''"),
    ] {
        assert_eq!(clean(line), wanted);
    }
}

#[test]
fn numbers_hold_over_all_parts_and_are_counted() {
    let mut r = Redactor::new(Lang::Tr, &names());
    assert_eq!(r.clean("a 3c:06:30:12:ab:cd"), "a [donanım adresi 1]");
    assert_eq!(r.clean("b 3c:06:30:12:ab:ce 3C:06:30:12:AB:CD"), "b [donanım adresi 2] [donanım adresi 1]");
    assert_eq!(r.clean("seyma-dizustu"), "[bilgisayar adı]");
    assert_eq!(r.counts(), [(Kind::Host, 1), (Kind::Hardware, 2)]);
}

/// Puts every secret between all kinds of neighbours; none may survive, and nothing may panic.
#[test]
fn no_secret_survives_any_neighbour() {
    let secrets = [
        "sdenizk",
        "Şeyma",
        "seyma-dizustu",
        "Kayalar 5G",
        "Köşk",
        "S64DNX0R312345",
        "3c:06:30:12:ab:cd",
        "192.168.1.20",
        "fe80::3e06:30ff:fe12:abcd",
        "8c1a0b52-77aa-4d1c-9e3f-0123456789ab",
        "a.b@example.org",
    ];
    let around = [
        "", " ", "\"", "'", "(", ")", "[", "]", "<", ">", "/", ":", ",", ";", "=", "\t", "\n", "ı ", "ş", "‘", "’",
        "\\x20", "%",
    ];
    for secret in secrets {
        for left in around {
            for right in around {
                let text = format!("x {left}{secret}{right} y");
                let out = clean(&text);
                // With a letter beside it a short name is another word.
                let short = secret.chars().count() < 6 && right.starts_with(char::is_alphabetic);
                if left != "ş" && !short {
                    assert!(!out.contains(secret), "{text:?} became {out:?}");
                }
            }
        }
    }
}
