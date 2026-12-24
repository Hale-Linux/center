use super::*;
use crate::model::events;
use std::os::unix::fs::PermissionsExt;

/// A computer that exists only in a folder, full of things nobody else has to know.
struct Made(PathBuf);

impl Made {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("hale-center-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let made = Made(root);
        made.write("etc/os-release", "NAME=\"Hale\"\nVERSION=\"0.1\"\n");
        made.write("etc/passwd", "sdenizk:x:1000:1000:Şeyma Kaya:/home/sdenizk:/bin/bash\n");
        made.write("etc/hostname", "seyma-dizustu\n");
        made.write("proc/sys/kernel/osrelease", "7.1.0-200.fc45.x86_64\n");
        made.write("proc/cmdline", "root=UUID=8c1a0b52-77aa-4d1c-9e3f-0123456789ab rw quiet\n");
        made.write("proc/meminfo", "MemTotal: 8000000 kB\nMemAvailable: 5000000 kB\n");
        made.write("proc/cpuinfo", "processor\t: 0\nmodel name\t: Fast CPU\nprocessor\t: 1\nmodel name\t: Fast CPU\n");
        made.write("sys/class/dmi/id/product_name", "Laptop 7\n");
        made.write("sys/block/sda/device/serial", "WX91A1234567\n");
        made.tool("lspci", "echo '00:02.0 VGA compatible controller [0300]: Intel'");
        made.tool("lsblk", "echo 'sda 240G disk ext4 SSD 0'");
        made.tool("nmcli", "case \"$*\" in *connection*) echo '802-11-wireless:Kaya Evi';; *general*) echo 'connected:full';; *DEVICE*) echo 'wlp3s0:wifi:connected';; esac");
        made.tool(
            "journalctl",
            r#"cat <<'END'
{"__REALTIME_TIMESTAMP":"1766534400000000","MESSAGE":"wlp3s0: associate with 3c:06:30:12:ab:cd at Kaya Evi","SYSLOG_IDENTIFIER":"kernel"}
{"__REALTIME_TIMESTAMP":"1766534400000000","MESSAGE":"ata1: SATA disk WX91A1234567 on seyma-dizustu","SYSLOG_IDENTIFIER":"kernel"}
{"__REALTIME_TIMESTAMP":"1766534400000000","MESSAGE":"cannot open /home/sdenizk/Belgeler/dilekçe.odt","SYSLOG_IDENTIFIER":"baloo"}
{"__REALTIME_TIMESTAMP":"1766534400000000","MESSAGE":"cannot open /home/sdenizk/Belgeler/dava.odt","SYSLOG_IDENTIFIER":"baloo"}
{"__REALTIME_TIMESTAMP":"1766534400000000","MESSAGE":"USER_CMD pid=9 uid=1000 msg='cwd=\"/\" cmd=6D6F756E742064696C656BC3A765'","SYSLOG_IDENTIFIER":"audit"}
{"__REALTIME_TIMESTAMP":"1766534400000000","MESSAGE":"\u202egerçek sden\u200bizk","SYSLOG_IDENTIFIER":"x"}
END"#,
        );
        made
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn tool(&self, name: &str, script: &str) {
        self.write(&format!("bin/{name}"), &format!("#!/bin/sh\n{script}\n"));
        fs::set_permissions(self.0.join("bin").join(name), fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn report(&self, lang: Lang) -> Report {
        let said = Said {
            images: None,
            events: events(r#"[{"id":"1","time":1766534400000,"tool":"sys_systemd_manage","action":"restart","state":"done",
                "title":{"tr":"Bluetooth yeniden başlatıldı","en":"Bluetooth restarted"},"reason":"kulaklığım Kaya Evi’nde kaldı"}]"#).unwrap(),
        };
        let tools = Tools { folder: Some(self.0.join("bin")) };
        collect(&Place { root: &self.0, tools, lang }, &said, 1_766_534_400_000)
    }
}

impl Drop for Made {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_report_tells_about_the_computer_and_not_about_the_person() {
    let made = Made::new("report");
    for lang in [Lang::Tr, Lang::En] {
        let report = made.report(lang);
        let text = report.text();
        for wanted in [
            "Hale 0.1",
            "7.1.0-200.fc45.x86_64",
            "2 x Fast CPU",
            "Laptop 7",
            "VGA compatible",
            "240G",
            "wlp3s0",
            "associate with",
        ] {
            assert!(text.contains(wanted), "{wanted} is missing in\n{text}");
        }
        for secret in [
            "sdenizk",
            "Şeyma",
            "Kaya",
            "seyma-dizustu",
            "3c:06:30",
            "WX91A1234567",
            "8c1a0b52",
            "dilekçe",
            "kulaklığım",
            "64696C656BC3A765",
            "\u{202e}",
            "\u{200b}",
        ] {
            assert!(!text.contains(secret), "{secret} is still in\n{text}");
        }
        assert_eq!(report.parts.len(), 7);
        assert!(report.parts.iter().all(|p| p.lines == p.text.lines().count()));
    }
    let hidden = made.report(Lang::Tr).hidden();
    assert!(hidden.tr.contains("1 ağ adı") && hidden.en.contains("1 network name"), "{hidden:?}");
    assert!(hidden.tr.contains("2 dosya, 1 komut"), "every file counts: {hidden:?}");
}

/// The page promises that nothing of what Memo wrote is in a report. haled describes a command by its
/// first eighty letters, and a restore point by the name it was given.
#[test]
fn commands_and_labels_are_not_in_a_report() {
    let made = Made::new("commands");
    let one = |tool: &str, action: &str, detail: &str| {
        format!(
            r#"{{"id":"{action}","tool":"{tool}","action":"{action}","state":"done","title":{{"tr":"Bir iş","en":"A thing"}},
            "detail":{{"tr":"{detail}","en":"{detail}"}}}}"#
        )
    };
    let all = [
        one("sys_network_security", "sandbox_run", "curl -u ali:gizli1 example.org"),
        one("sys_package_env", "distrobox_exec", "mysql -pgizli2"),
        one("sys_btrfs_snapshot", "create", "gizli3 öncesi"),
        one("sys_systemd_manage", "restart", "Yeniden açıldı, çalışıyor."),
    ];
    let said = Said { images: None, events: events(&format!("[{}]", all.join(","))).unwrap() };
    let tools = Tools { folder: Some(made.0.join("bin")) };
    let text = collect(&Place { root: &made.0, tools, lang: Lang::Tr }, &said, 0).text();
    assert!(text.contains("sandbox_run  done  Bir iş") && text.contains("Yeniden açıldı, çalışıyor."), "{text}");
    assert!(!text.contains("gizli"), "{text}");
}

#[test]
fn a_computer_that_tells_nothing_still_gets_a_report() {
    let made = Made::new("silent");
    fs::remove_dir_all(&made.0).unwrap();
    let report = made.report(Lang::Tr);
    assert_eq!(report.parts.len(), 7);
    assert!(report.parts[1].text.contains("Bilgi alınamadı."));
}

#[test]
fn a_report_is_kept_where_documents_are_and_touches_nothing_there() {
    let made = Made::new("save");
    made.write(
        "home/.config/user-dirs.dirs",
        "# comment\nXDG_DESKTOP_DIR=\"$HOME/Masaüstü\"\nXDG_DOCUMENTS_DIR=\"$HOME/Belgeler\"\n",
    );
    let home = made.0.join("home");
    let report = made.report(Lang::Tr);
    let first = save(&report, &home).unwrap();
    let second = save(&report, &home).unwrap();
    assert!(first.starts_with(home.join("Belgeler")) && first != second);
    assert!(first.file_name().unwrap().to_str().unwrap().starts_with("Hale raporu 2025-12-2"));
    assert_eq!(fs::read_to_string(&first).unwrap(), report.text());
    assert_eq!(fs::metadata(&first).unwrap().permissions().mode() & 0o777, 0o600);
    made.write("other/.config/user-dirs.dirs", "XDG_DOCUMENTS_DIR=\"$HOME/\"\n");
    assert_eq!(documents(&made.0.join("other")), made.0.join("other"));
    assert_eq!(documents(&made.0.join("nobody")), made.0.join("nobody/Documents"));
}

#[test]
fn a_report_that_cannot_be_written_says_why() {
    let made = Made::new("full");
    made.write("home/Documents", "a file, not a folder");
    assert!(save(&made.report(Lang::En), &made.0.join("home")).is_err());
    assert_eq!(why(&ErrorKind::StorageFull.into()).tr, "Diskte yer kalmadı.");
    assert_eq!(plural("network address"), "network addresses");
    assert_eq!(plural("user"), "users");
}
