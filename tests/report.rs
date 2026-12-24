//! A report of the very computer this test runs on. `HALE_CENTER_OUT` keeps it as `report.txt`.

use hale_center::report::{Place, Said, Tools, collect};
use hale_ui::Lang;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

fn read(path: impl AsRef<Path>) -> String {
    fs::read_to_string(path).unwrap_or_default().trim().to_owned()
}

/// What must not be in it, as far as everybody can read it here.
fn secrets() -> Vec<(&'static str, String)> {
    let mut all = vec![
        ("the name of the computer", read("/proc/sys/kernel/hostname")),
        ("the number of the machine", read("/etc/machine-id")),
    ];
    for user in read("/etc/passwd").lines() {
        let fields: Vec<_> = user.split(':').collect();
        // People, not the names every Linux has.
        if fields.len() == 7 && fields[2].parse::<u32>().is_ok_and(|id| (1000..60_000).contains(&id)) {
            all.push(("a user", format!("/{}/", fields[0])));
        }
    }
    for card in fs::read_dir("/sys/class/net").into_iter().flatten().flatten() {
        all.push(("the address of a network card", read(card.path().join("address"))));
    }
    all.retain(|(_, s)| s.len() > 3 && !s.starts_with("00:00:00") && !["localhost", "fedora"].contains(&&**s));
    all
}

#[test]
fn a_report_of_this_computer_does_not_tell_whose_it_is() {
    let place = Place { root: Path::new("/"), tools: Tools::default(), lang: Lang::Tr };
    let begin = Instant::now();
    let report = collect(&place, &Said::default(), 1_798_145_276_000);
    let (took, text) = (begin.elapsed(), report.text());
    assert!(took < Duration::from_secs(60), "it took {took:?}");
    assert_eq!(report.parts.len(), 7);
    println!("{took:?}, {} KB, hidden: {:?}", text.len() / 1024, report.hidden);
    if let Ok(folder) = std::env::var("HALE_CENTER_OUT") {
        fs::create_dir_all(&folder).unwrap();
        fs::write(Path::new(&folder).join("report.txt"), &text).unwrap();
    }
    let text = text.to_lowercase();
    for (what, secret) in secrets() {
        assert!(!text.contains(&secret.to_lowercase()), "{what} is still in the report");
    }
}
