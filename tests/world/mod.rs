//! A computer that exists only in the tests: it answers every question the window asks and
//! remembers them.

#![allow(dead_code)] // every test file uses another part of it

use hale_center::{
    app::{Center, Msg, Page},
    facts::{Facts, SecureBoot, Space},
    model::{
        Answer, Assistant, Design, Event, Grant, Images, Mode, Pending, Rules, Status, Trouble, events, grants,
        pending, read,
    },
    report::{Kind, Part, Report},
    work::{Ask, Backend, Deed, Source, Tell, Told},
};
use hale_ui::{Lang, Mood, Options, headless::Stage, t};
use std::{cell::RefCell, rc::Rc, sync::Arc};

/// 24 December 2026, 23:47 in Istanbul.
pub const NOW: i64 = 1_798_145_220_000;
const MINUTE: i64 = 60_000;
const DAY: i64 = 24 * 60 * MINUTE;

/// What the services would say.
#[derive(Clone)]
pub struct World {
    pub facts: Facts,
    pub firewall: Result<bool, Trouble>,
    pub mode: Result<Mode, Trouble>,
    pub rules: Result<Rules, Trouble>,
    pub grants: Result<Vec<Grant>, Trouble>,
    pub images: Result<Images, Trouble>,
    pub events: Result<Vec<Event>, Trouble>,
    pub flow: Result<Vec<Event>, Trouble>,
    pub pending: Result<Vec<Pending>, Trouble>,
    pub assistant: Result<Assistant, Trouble>,
    pub report: Report,
    pub design: Result<Design, Trouble>,
    /// Nobody answers at all.
    pub silent: bool,
    /// Every question so far.
    pub asked: Vec<Ask>,
}

pub fn event(id: &str, ago: i64, actor: &str, words: [&str; 4], state: &str, undo: &str) -> String {
    let [title, title_en, detail, detail_en] = words;
    serde_json::json!({
        "id": id, "time": NOW - ago, "actor": actor, "uid": 1000, "tool": "sys_systemd_manage", "action": "restart",
        "title": {"tr": title, "en": title_en}, "detail": {"tr": detail, "en": detail_en},
        "state": state, "undo": undo, "reason": "",
    })
    .to_string()
}

/// The same event about the version of the system: `bootc_upgrade` or `bootc_rollback`.
pub fn about_image(event: &str, action: &str) -> String {
    event.replace("sys_systemd_manage", "sys_package_env").replace("\"restart\"", &format!("\"{action}\""))
}

/// The same event with who asked: a name haled has checked, or a program at this path.
pub fn by(event: &str, who: &str, known: bool, path: &str) -> String {
    let mut e: serde_json::Value = serde_json::from_str(event).unwrap();
    e["asked"] = serde_json::json!({"who": who, "known": known, "path": path, "account": ""});
    e.to_string()
}

fn upgrade(event: &str) -> String {
    about_image(event, "bootc_upgrade")
}

/// What haled answers to a request.
pub fn answer(status: Status, id: &str, words: (&str, &str)) -> Answer {
    Answer { status, snapshot_id: id.into(), text: t(words.0.to_owned(), words.1.to_owned()), ..Answer::default() }
}

pub fn list(all: &[String]) -> Vec<Event> {
    events(&format!("[{}]", all.join(","))).unwrap()
}

/// A usual evening, as the services tell about it.
pub fn evening() -> Vec<String> {
    vec![
        event("7", 0, "memo", ["Belgeler yedekleniyor", "Backing up documents", "", ""], "running", "no"),
        event(
            "6",
            4 * MINUTE,
            "memo",
            [
                "Kablosuz kartın güç tasarrufu kapatıldı",
                "Wi-Fi power saving turned off",
                "Onayınla yapıldı, o zamandan beri kopmadı.",
                "Done with your approval, no drops since.",
            ],
            "done",
            "yes",
        ),
        event(
            "5",
            156 * MINUTE,
            "user",
            [
                "Bluetooth yeniden başlatıldı",
                "Bluetooth restarted",
                "Kulaklık yeniden bağlandı.",
                "The headphones connected again.",
            ],
            "undone",
            "done",
        ),
        event(
            "4",
            315 * MINUTE,
            "memo",
            [
                "Yazıcı eklenemedi",
                "The printer was not added",
                "Ağda görünmüyor, hiçbir şey değişmedi.",
                "It does not show up on the network. Nothing was changed.",
            ],
            "failed",
            "no",
        ),
        event(
            "3",
            582 * MINUTE,
            "user",
            [
                "Eski kurulum dosyaları silindi",
                "Old installation files deleted",
                "İndirilenler’de 2,1 GB yer açıldı.",
                "This made 2.1 GB of room in Downloads.",
            ],
            "done",
            "no",
        ),
        upgrade(&event(
            "2",
            DAY + 867 * MINUTE,
            "system",
            [
                "Sistem güncellendi",
                "The system was updated",
                "Önceki sürüm duruyor.",
                "The previous version is still there.",
            ],
            "done",
            "yes",
        )),
        event(
            "1",
            DAY + 900 * MINUTE,
            "memo",
            [
                "Güvenlik duvarına 8080 kapısı eklenmek istendi",
                "Opening port 8080 in the firewall was asked for",
                "İzin vermedin, hiçbir şey değişmedi.",
                "You did not allow it. Nothing was changed.",
            ],
            "refused",
            "no",
        ),
        event("0", 40 * DAY, "user", ["GIMP kuruldu", "GIMP installed", "", ""], "done", "yes"),
    ]
}

/// The same as the program knows it.
pub fn flow() -> Vec<Event> {
    let mut all = list(&evening());
    all[1].reason = "wifi sürekli kopuyor, bak bakalım".into();
    all
}

pub const RULES: &str = r#"{"updates":"auto","kinds":[
        {"title":{"tr":"Bakmak ve okumak","en":"Looking and reading"},"locked":"run","hybrid":"run","autonomous":"run"},
        {"title":{"tr":"Uygulama kurmak ve kaldırmak","en":"Installing and removing apps"},"locked":"hold","hybrid":"run","autonomous":"run"},
        {"title":{"tr":"Ses, ekran, görünüm, güç","en":"Sound, display, looks, power"},"locked":"hold","hybrid":"run","autonomous":"run"},
        {"title":{"tr":"Ayrı bir ortamda komut çalıştırmak","en":"Running commands in a separate place"},"locked":"hold","hybrid":"run","autonomous":"run"},
        {"title":{"tr":"Dosyaların için geri dönüş noktası almak","en":"Making a restore point of your files"},"locked":"hold","hybrid":"run","autonomous":"run"},
        {"title":{"tr":"Hizmetler","en":"Services"},"locked":"refuse","hybrid":"hold","autonomous":"run"},
        {"title":{"tr":"Güvenlik duvarı","en":"Firewall"},"locked":"refuse","hybrid":"hold","autonomous":"run"},
        {"title":{"tr":"Sistemin sürümü","en":"The version of the system"},"locked":"refuse","hybrid":"hold","autonomous":"run"},
        {"title":{"tr":"Geri alınamayan ya da korunan işler","en":"What cannot be undone or is protected"},"locked":"refuse","hybrid":"password","autonomous":"password"}]}"#;

pub fn rules() -> Rules {
    read(RULES).unwrap()
}

/// What `GetWidgetGrants` says after the person allowed something to two widgets.
pub const GRANTS: &str = r#"{
    "ajanda": {"allows": ["calendar", "tasks"], "title": {"tr": "Bugün", "en": "Today"}, "time": 1798140000000, "text": [
        {"tr": "Takvimini okuyabilir. Değiştiremez, internete gönderemez.", "en": "It can read your calendar. It cannot change it or send it over the internet."},
        {"tr": "Görevlerini okuyabilir. Değiştiremez, internete gönderemez.", "en": "It can read your tasks. It cannot change them or send them over the internet."}]},
    "kur": {"allows": ["host:api.example.org"], "title": {"tr": "Döviz", "en": "Currency"}, "time": 1798140000000, "text": [
        {"tr": "İnternette yalnızca api.example.org adresine bağlanabilir. Adresin sahibi bağlandığını görür.", "en": "It can connect to api.example.org on the internet only. Its owner sees that you connect."}]}}"#;

pub fn allowed() -> Vec<Grant> {
    grants(GRANTS).unwrap()
}

/// The versions on this computer, with more of them behind the previous one.
pub fn versions(more: &str) -> String {
    format!(
        r#"{{"running":{{"version":"0.2","time":"2026-12-23T18:04:11Z","digest":"sha256:1f2e3d4c5b6a"}},
            "previous":{{"version":"0.1","time":"2026-12-12T10:00:00Z","digest":"sha256:0a1b2c3d4e5f"}}{more}}}"#
    )
}

pub fn images(more: &str) -> Images {
    read(&versions(more)).unwrap()
}

pub const NEXT: &str = r#","next":{"version":"0.3","time":"2026-12-24T17:30:00Z","digest":"sha256:aa"}"#;
pub const AVAILABLE: &str = r#","available":{"version":"0.2","time":"2026-12-24T17:30:00Z","digest":"sha256:aa"}"#;

pub fn waiting(all: &[(&str, &str, &str)]) -> Vec<Pending> {
    let one = |(id, tr, en): &(&str, &str, &str)| {
        serde_json::json!({"id": id, "title": {"tr": tr, "en": en}, "asked": {"who": "Memo", "known": true}})
            .to_string()
    };
    pending(&format!("[{}]", all.iter().map(one).collect::<Vec<_>>().join(","))).unwrap()
}

pub fn report() -> Report {
    let part =
        |tr: &'static str, en: &'static str, text: String| Part { title: t(tr, en), lines: text.lines().count(), text };
    let log = (0..12_480).map(|i| {
        format!("23:{:02}:{:02}.123 kernel: wlp3s0: associate with [donanım adresi 1] (try {i})", i / 60 % 60, i % 60)
    });
    Report {
        made: NOW,
        lang: Lang::Tr,
        parts: vec![
            part("Sistem", "System", "Sürüm: Hale 0.2\nÇalışan: 0.2  2026-12-23T18:04:11Z  sha256:1f2e3d4c5b6a\nÇekirdek: 7.1.0-200.fc45.x86_64\nBaşlatma satırı: root=UUID=[kimlik 1] rw rhgb quiet lockdown=integrity\nMasaüstü: KDE wayland\nDil: tr_TR.UTF-8\nAçık kaldığı süre: 3:12\nBoş yer: 412 GB / 512 GB\nBoş bellek: 5,1 GB / 8,2 GB\nGüvenli önyükleme: açık\nSELinux: enforcing".into()),
            part("Donanım", "Hardware", "Bilgisayar: LENOVO ThinkPad".into()),
            part("Diskler", "Disks", "NAME SIZE TYPE".into()),
            part("Hata veren hizmetler", "Failed services", "Hata veren hizmet yok.".into()),
            part("Ağ", "Network", "connected:full\nwlp3s0:wifi:connected".into()),
            part("Yapılanlar", "What was done", "2026-12-24 23.43  sys_systemd_manage.restart  done  Bluetooth yeniden başlatıldı".into()),
            part("Kayıtlar", "Log", log.collect::<Vec<_>>().join("\n")),
        ],
        hidden: vec![(Kind::User, 1), (Kind::Host, 1), (Kind::Network, 2), (Kind::Hardware, 4), (Kind::Serial, 1)],
    }
}

/// What `hale-design` prints on a computer with its ready designs.
pub const SHOW: &str = include_str!("show.json");
pub const LOOKS: &str = include_str!("list.json");
pub const CHANGES: &str = include_str!("history.json");

/// A look that the person has made their own.
pub fn design() -> Design {
    Design::read(SHOW, LOOKS, CHANGES).unwrap()
}

impl World {
    /// Everything is there and fine.
    pub fn ordinary() -> Self {
        let gb = 1_000_000_000;
        let flow = flow();
        World {
            facts: Facts {
                system: "Hale 0.2".into(),
                disk: Some(Space { free: 412 * gb, total: 512 * gb }),
                memory: Some(Space { free: 5_100_000_000, total: 8_200_000_000 }),
                secure_boot: SecureBoot::On,
            },
            firewall: Ok(true),
            mode: Ok(Mode::Hybrid),
            rules: Ok(rules()),
            grants: Ok(Vec::new()),
            images: Ok(images("")),
            events: Ok(flow.iter().filter(|e| !["7", "4", "3"].contains(&e.id.as_str())).cloned().collect()),
            flow: Ok(flow),
            pending: Ok(Vec::new()),
            assistant: Ok(Assistant {
                state: "idle".into(),
                word: "Hazır".into(),
                ready: true,
                configured: true,
                model_kind: "free".into(),
                model_name: "Llama 3.3 70B".into(),
                ..Assistant::default()
            }),
            report: report(),
            design: Ok(design()),
            silent: false,
            asked: Vec::new(),
        }
    }

    /// A fresh installation: nothing was done yet, no assistant, an older haled.
    pub fn empty() -> Self {
        let images = r#"{"running":{"version":"","time":"","digest":"sha256:1f2e3d4c5b6a79"}}"#;
        World {
            facts: Facts { secure_boot: SecureBoot::Absent, ..World::ordinary().facts },
            rules: Err(Trouble::Unknown),
            grants: Err(Trouble::Unknown),
            images: Ok(read(images).unwrap()),
            design: Ok(Design::read("{}", LOOKS, "{}").unwrap()),
            events: Ok(Vec::new()),
            flow: Ok(Vec::new()),
            assistant: Ok(Assistant { state: "off".into(), ..Assistant::default() }),
            ..World::ordinary()
        }
    }

    /// Texts that are longer than anybody hoped.
    pub fn long() -> Self {
        let mut w = World::ordinary();
        let long = |e: &mut Event| {
            e.title = t(
                "Kurulum sırasında indirilen ve artık hiçbir uygulamanın kullanmadığı çok eski dosyalar güvenli biçimde kaldırılamadı",
                "Very old files that were downloaded during the installation and that no app uses any more could not be removed safely",
            );
            e.detail = t(
                "/var/lib/flatpak/repo/objects/8c/1a0b5277aa4d1c9e3f0123456789abcdef0123456789abcdef0123456789ab.filez başka bir uygulama tarafından kullanılıyor, bu yüzden hiçbir şey değişmedi. Uygulamaları kapatıp yeniden deneyebilirsin.",
                "/var/lib/flatpak/repo/objects/8c/1a0b5277aa4d1c9e3f0123456789abcdef0123456789abcdef0123456789ab.filez is in use by another app, so nothing was changed. You can close your apps and try again.",
            );
            e.reason = "geçen hafta indirdiğim ama artık kullanmadığım o büyük dosyaların hepsini bulup siler misin, disk neredeyse doldu".into();
        };
        for list in [&mut w.events, &mut w.flow] {
            list.as_mut().unwrap().iter_mut().for_each(long);
        }
        w.facts.system = "Hale 0.2.20261223.1845-uzun-deneme-sürümü".into();
        w.images = Ok(images(
            r#","next":{"version":"0.3.20261224.2015-uzun-deneme-sürümü","time":"2026-12-24T17:30:00Z","digest":"sha256:aa"}"#,
        ));
        let d = w.design.as_mut().unwrap();
        d.name = "Kışın dağdaki kulübede şöminenin yanında otururken gördüğüm renkler".into();
        d.ready.iter_mut().for_each(|r| {
            r.present = false;
            r.title = t("Kışın dağdaki kulübede akşam", "An evening in the mountain cabin in winter");
            r.about = t(
                "Şöminenin ışığı, camdaki buğu, dışarıda yağan kar ve çok ama çok uzun bir açıklama",
                "The light of the fire, the misty window, the snow outside and a very, very long description",
            );
        });
        w.grants = Ok(allowed());
        w.grants.as_mut().unwrap()[0].title = t(
            "Bugünkü takvim, görevler ve yaklaşan doğum günleri bir arada",
            "Today with calendar, tasks and all the birthdays that come",
        );
        w.pending = Ok(waiting(&[
            (
                "9",
                "Yazıcı ve tarayıcı hizmetleri açılışta kendiliğinden başlayacak, güvenlik duvarında iki kapı açılacak",
                "The printer and scanner services will start with the computer and two ports will be opened in the firewall",
            ),
            ("8", "Bir iş", "A thing"),
        ]));
        let a = w.assistant.as_mut().unwrap();
        a.model_name = "Qwen3-Coder-480B-A35B-Instruct-FP8 (OpenRouter üzerinden, ücretsiz katman)".into();
        (a.state, a.word, a.detail) = (
            "working".into(),
            "Çalışıyor".into(),
            "İndirilenler klasöründeki 4 218 dosyayı türüne göre ayırıyor".into(),
        );
        w
    }

    /// Neither haled nor hale-session is there.
    pub fn broken() -> Self {
        World {
            firewall: Err(Trouble::Missing),
            mode: Err(Trouble::Missing),
            rules: Err(Trouble::Missing),
            grants: Err(Trouble::Missing),
            images: Err(Trouble::Missing),
            events: Err(Trouble::Missing),
            flow: Err(Trouble::Missing),
            pending: Err(Trouble::Missing),
            assistant: Err(Trouble::Missing),
            design: Err(Trouble::Missing),
            ..World::ordinary()
        }
    }

    fn answer(&self, ask: &Ask) -> Option<Told> {
        if self.silent && *ask != Ask::Facts {
            return None;
        }
        Some(match ask {
            Ask::Facts => Told::Facts(self.facts.clone()),
            Ask::Firewall => Told::Firewall(self.firewall.clone()),
            Ask::Mode => Told::Mode(self.mode.clone()),
            Ask::Rules => Told::Rules(self.rules.clone()),
            Ask::Grants => Told::Grants(self.grants.clone()),
            Ask::Images => Told::Images(self.images.clone()),
            Ask::Events(_) => Told::Events(self.events.clone()),
            Ask::Flow(_) => Told::Flow(Source::Session, self.flow.clone()),
            Ask::Pending => Told::Pending(self.pending.clone()),
            Ask::Assistant => Told::Assistant(self.assistant.clone()),
            Ask::Design => Told::Design(self.design.clone()),
            Ask::Report(lang) => Told::Report(Arc::new(Report { lang: *lang, ..self.report.clone() })),
            // The test decides what comes of it.
            Ask::Do(..) | Ask::Save(_) => return None,
        })
    }
}

struct Fake {
    world: Rc<RefCell<World>>,
    tell: Option<Tell>,
}

impl Backend for Fake {
    fn begin(&mut self, tell: Tell) {
        self.tell = Some(tell);
    }

    fn ask(&mut self, ask: Ask) {
        let mut world = self.world.borrow_mut();
        let told = world.answer(&ask);
        world.asked.push(ask);
        if let (Some(tell), Some(told)) = (&self.tell, told) {
            tell(told);
        }
    }

    fn now(&self) -> i64 {
        NOW
    }
}

/// The window on a made-up screen in a made-up world.
pub struct Play {
    pub stage: Stage<Center>,
    pub world: Rc<RefCell<World>>,
}

impl Play {
    pub fn new(world: World, page: Page, size: (u32, u32), scale: f32, lang: Lang, mood: Mood) -> Self {
        let world = Rc::new(RefCell::new(world));
        let app = Center::new(Box::new(Fake { world: world.clone(), tell: None }), page);
        let mut stage = Stage::new(app, size.0, size.1, scale, Options { lang, mood, still: false });
        stage.advance(500.0);
        Play { stage, world }
    }

    pub fn usual(world: World, page: Page) -> Self {
        Self::new(world, page, (1000, 720), 1.0, Lang::Tr, Mood::Night)
    }

    /// Something is said to the window.
    pub fn tell(&mut self, told: Told) {
        self.stage.engine().send(Msg::Told(Box::new(told)));
        self.stage.advance(1200.0);
    }

    /// The world changes, and the window hears of it.
    pub fn change(&mut self, heard: hale_center::bus::Heard, change: impl FnOnce(&mut World)) {
        change(&mut self.world.borrow_mut());
        self.tell(Told::Heard(heard));
    }

    /// The questions since the last call.
    pub fn asked(&mut self) -> Vec<Ask> {
        std::mem::take(&mut self.world.borrow_mut().asked)
    }

    /// What was asked to be done since the last call, with the number of the job.
    pub fn deeds(&mut self) -> Vec<(u64, Deed)> {
        let deed = |a: Ask| if let Ask::Do(number, deed) = a { Some((number, deed)) } else { None };
        self.asked().into_iter().filter_map(deed).collect()
    }

    /// Presses something, and gives the one thing that was asked to be done because of it.
    #[track_caller]
    pub fn press(&mut self, id: &str) -> (u64, Deed) {
        self.asked();
        assert!(self.stage.click(id), "{id:?} cannot be pressed: {:#?}", self.stage.words());
        self.stage.advance(300.0);
        let mut deeds = self.deeds();
        assert_eq!(deeds.len(), 1, "{deeds:?}");
        deeds.remove(0)
    }

    /// Keeps the picture when `HALE_CENTER_OUT` says where.
    pub fn keep(&self, name: &str) {
        if let Ok(dir) = std::env::var("HALE_CENTER_OUT") {
            self.stage.save(format!("{dir}/{name}.png")).unwrap();
        }
    }

    /// Whether a text is on the page, with ordinary spaces instead of those that hold a number and
    /// its unit together.
    pub fn has(&self, text: &str) -> bool {
        self.stage.words().iter().any(|w| w.replace('\u{a0}', " ").contains(text))
    }

    #[track_caller]
    pub fn shows(&self, text: &str) {
        assert!(self.has(text), "{text:?} is not among {:#?}", self.stage.words());
    }

    #[track_caller]
    pub fn hides(&self, text: &str) {
        assert!(!self.has(text), "{text:?} is among {:#?}", self.stage.words());
    }
}
