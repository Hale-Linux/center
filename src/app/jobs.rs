//! What the person asked for, from the key press to the end.

use super::{Center, Msg, Page, Topic};
use crate::{
    model::{Answer, Event, Known, Mode, State, Status, Trouble},
    pages::look::Sure,
    work::{Ask, Deed},
};
use hale_ui::{Words, prelude::*};

/// A job that nobody hears of any more is looked for this often, in milliseconds. The signals of
/// haled are quicker; this is for the one that got lost.
const WATCH: f64 = 20_000.0;

/// How far something the person asked for is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The system has not said anything yet.
    Asked,
    /// The person has to allow it on the approval screen.
    Waiting,
    /// It is being done.
    Running,
    /// It is done; the page still shows how things were before.
    Settling,
}

/// Something the person asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// Names it.
    pub number: u64,
    /// What was asked for.
    pub deed: Deed,
    /// Where.
    pub page: Page,
    /// What haled wrote down about it; empty as long as it did not.
    pub event: String,
    /// How far it is.
    pub step: Step,
    /// The approval screen was opened for it.
    shown: bool,
}

/// Something the person has to know: it did not go as asked.
#[derive(Clone, Debug, PartialEq)]
pub struct News {
    /// Where it was asked for.
    pub page: Page,
    /// How bad it is.
    pub tone: Tone,
    /// What did not happen.
    pub title: Words,
    /// Why.
    pub detail: Words,
    /// It can only be done after Memo is unlocked.
    pub locked: bool,
}

impl Deed {
    /// Whether it goes on for a while, so that the page tells about it.
    fn lasts(&self) -> bool {
        use Deed::{GoBack, Look, Mode, Protect, Restyle, Retry, Revoke, Undo, Upgrade};
        matches!(self, Restyle(_) | Look | Upgrade | GoBack | Protect | Undo(..) | Retry(..) | Mode(_) | Revoke(_))
    }

    /// Whether it changes the system itself, which nobody may while the assistant is locked.
    fn is_held_by_lock(&self) -> bool {
        matches!(self, Deed::Upgrade | Deed::GoBack | Deed::Protect | Deed::Undo(..) | Deed::Retry(..))
    }

    /// Whether it is about the version of the system.
    pub fn is_about_image(&self) -> bool {
        matches!(self, Deed::Look | Deed::Upgrade | Deed::GoBack)
    }

    /// What is going on while it is done.
    pub fn doing(&self) -> Words {
        match self {
            Deed::Look | Deed::Upgrade => t("Yeni sürüm aranıyor", "Looking for a new version"),
            Deed::GoBack => t("Önceki sürüme dönülüyor", "Going back to the previous version"),
            Deed::Protect => t("Güvenlik duvarı açılıyor", "Turning the firewall on"),
            Deed::Undo(..) => t("Geri alınıyor", "Undoing it"),
            Deed::Retry(..) => t("Yeniden deneniyor", "Trying again"),
            Deed::Mode(_) => t("Memo’nun yetkisi değişiyor", "Changing what Memo may do"),
            Deed::Revoke(_) => t("İzin geri alınıyor", "Taking the permission back"),
            Deed::Restyle(_) => t("Görünüm değişiyor", "Changing the look"),
            _ => Words::default(),
        }
    }

    /// What did not happen.
    fn failed(&self) -> Words {
        match self {
            Deed::Look => t("Yeni sürüm aranamadı.", "It was not possible to look for a new version."),
            Deed::Upgrade => t("Yeni sürüm indirilemedi.", "The new version was not downloaded."),
            Deed::GoBack => t("Önceki sürüme dönülemedi.", "The computer did not go back to the previous version."),
            Deed::Protect => t("Güvenlik duvarı açılamadı.", "The firewall was not turned on."),
            Deed::Undo(..) => t("Geri alınamadı.", "It was not undone."),
            Deed::Retry(..) => t("Yeniden denenemedi.", "It was not tried again."),
            Deed::Cancel(..) => t("Durdurulamadı.", "It was not stopped."),
            Deed::Mode(_) => t("Memo’nun yetkisi değişmedi.", "What Memo may do has not changed."),
            Deed::Revoke(_) => t("İzin geri alınamadı.", "The permission was not taken back."),
            Deed::Stop => t("Memo durdurulamadı.", "Memo was not stopped."),
            Deed::ShowApproval => t("Onay ekranı açılamadı.", "The approval screen did not open."),
            Deed::OpenAssistant | Deed::Prepare(_) => t("Memo açılamadı.", "Memo did not open."),
            Deed::Choose(_) => t("Yanıtlayan değişmedi.", "The assistant that answers has not changed."),
            Deed::Restart => t("Bilgisayar yeniden başlatılamadı.", "The computer did not restart."),
            Deed::Restyle(_) => t("Görünüm değişmedi.", "The look has not changed."),
            Deed::ShowFile(_) => t("Klasör açılamadı.", "The folder did not open."),
        }
    }

    /// What it may have changed.
    fn touches(&self) -> &'static [Topic] {
        match self {
            Deed::Look | Deed::Upgrade | Deed::GoBack => &[Topic::Images],
            Deed::Protect => &[Topic::Firewall],
            Deed::Undo(..) | Deed::Retry(..) | Deed::Cancel(..) => {
                &[Topic::Images, Topic::Firewall, Topic::Mode, Topic::Flow]
            }
            Deed::Mode(_) | Deed::Stop => &[Topic::Mode],
            Deed::Revoke(_) => &[Topic::Grants],
            Deed::Restyle(_) => &[Topic::Design],
            Deed::Choose(_) => &[Topic::Assistant],
            _ => &[],
        }
    }
}

impl Center {
    /// Starts something the person asked for.
    pub(super) fn begin(&mut self, deed: Deed, cx: &mut Cx<Msg>) {
        if self.jobs.iter().any(|j| j.deed == deed) {
            return;
        }
        self.news = None;
        if matches!(deed, Deed::Restyle(_)) {
            (self.look.sure, self.look.done) = (Sure::No, None);
        }
        self.numbers += 1;
        let number = self.numbers;
        self.jobs.push(Job {
            number,
            deed: deed.clone(),
            page: self.page,
            event: String::new(),
            step: Step::Asked,
            shown: false,
        });
        if deed.lasts() {
            cx.after(WATCH, Msg::Watch(number));
        }
        self.backend.ask(Ask::Do(number, deed));
    }

    /// The jobs the pages tell about.
    pub fn going_on(&self) -> impl Iterator<Item = &Job> {
        self.jobs.iter().filter(|j| j.deed.lasts())
    }

    /// Whether something about the version of the system was asked for here.
    pub fn image_job(&self) -> Option<&Job> {
        self.jobs.iter().find(|j| j.deed.is_about_image())
    }

    /// The mode the person chose and that is not in force yet.
    pub fn wanted_mode(&self) -> Option<Mode> {
        self.jobs.iter().find_map(|j| if let Deed::Mode(m) = j.deed { Some(m) } else { None })
    }

    /// The system answered.
    pub(super) fn answered(&mut self, number: u64, answer: Result<Answer, Trouble>, cx: &mut Cx<Msg>) {
        let Some(i) = self.jobs.iter().position(|j| j.number == number) else { return };
        let answer = match answer {
            Ok(a) => a,
            Err(trouble) => {
                let why = if self.jobs[i].deed == Deed::Restart {
                    t("Uygulama menüsünden yeniden başlatabilirsin.", "You can restart it from the application menu.")
                } else if matches!(self.jobs[i].deed, Deed::Choose(_))
                    && matches!(trouble, Trouble::Failed(_) | Trouble::Gone)
                {
                    t(
                        "Şu an hazır değil. Listeden yeniden dene.",
                        "It is not ready right now. Try again from the list.",
                    )
                } else {
                    trouble.words()
                };
                return self.failed(i, why, cx);
            }
        };
        if matches!(self.jobs[i].deed, Deed::Restyle(_)) {
            // haled has no part in it and is left asleep.
            self.jobs.remove(i);
            self.look.done = Some((answer.text, answer.snapshot_id));
            return self.want(Topic::Design, cx);
        }
        match answer.status {
            Status::Ok => self.succeeded(i, cx),
            Status::Failed => self.failed(i, answer.text, cx),
            Status::Denied => self.refused(i, answer.text, cx),
            Status::Running | Status::PendingApproval => {
                self.jobs[i].event = answer.snapshot_id;
                self.jobs[i].step = if answer.status == Status::Running { Step::Running } else { Step::Waiting };
                self.want(Topic::Events, cx);
                self.want(Topic::Pending, cx);
                if answer.status == Status::PendingApproval {
                    self.show_approval(i);
                }
            }
        }
    }

    /// Compares the open jobs with what haled wrote down.
    pub(super) fn follow(&mut self, cx: &mut Cx<Msg>) {
        let Some(events) = self.events.get() else { return };
        let found = |j: &Job| events.iter().find(|e| !j.event.is_empty() && e.id == j.event).cloned();
        let news: Vec<(u64, Event)> = self.jobs.iter().filter_map(|j| Some((j.number, found(j)?))).collect();
        for (number, event) in news {
            let Some(i) = self.jobs.iter().position(|j| j.number == number) else { continue };
            if self.jobs[i].step == Step::Settling {
                continue;
            }
            match event.state {
                State::Running => self.jobs[i].step = Step::Running,
                State::Waiting => {
                    self.jobs[i].step = Step::Waiting;
                    self.show_approval(i);
                }
                State::Failed => self.failed(i, event.detail, cx),
                State::Refused => self.refused(i, event.detail, cx),
                State::Done | State::Undone | State::Other => self.succeeded(i, cx),
            }
        }
    }

    /// Something waits for the person. If they asked for it here a moment ago, the approval screen
    /// opens by itself: that is what they are waiting for.
    pub(super) fn something_waits(&mut self) {
        let Some([first, rest @ ..]) = self.pending.get().map(Vec::as_slice) else { return };
        // As long as haled has not answered, nobody knows the name of a job; then it is most likely this.
        let asked = |j: &Job| match j.step {
            Step::Asked => j.deed.lasts(),
            _ => first.id == j.event || rest.iter().any(|p| p.id == j.event),
        };
        if let Some(i) = self.jobs.iter().position(|j| !j.shown && asked(j)) {
            self.jobs[i].step = Step::Waiting;
            self.show_approval(i);
        }
    }

    fn show_approval(&mut self, i: usize) {
        if !std::mem::replace(&mut self.jobs[i].shown, true) {
            // Nobody has to hear of it when this fails: the page has a button for the same thing.
            self.backend.ask(Ask::Do(0, Deed::ShowApproval));
        }
    }

    /// Looks once more for a job nobody said anything about for a while.
    pub(super) fn watch(&mut self, number: u64, cx: &mut Cx<Msg>) {
        if self.jobs.iter().any(|j| j.number == number) {
            self.want(Topic::Events, cx);
            cx.after(WATCH, Msg::Watch(number));
        }
    }

    fn succeeded(&mut self, i: usize, cx: &mut Cx<Msg>) {
        if matches!(self.jobs[i].deed, Deed::Look | Deed::Upgrade) {
            self.looked = Some(self.now());
        }
        for topic in self.jobs[i].deed.touches() {
            self.want(*topic, cx);
        }
        self.want(Topic::Events, cx);
        self.want(Topic::Pending, cx);
        if self.jobs[i].deed.is_about_image() {
            // The page would say for a moment how things were before.
            self.jobs[i].step = Step::Settling;
        } else {
            self.jobs.remove(i);
        }
    }

    /// The versions are known again: whatever changed them is over.
    pub(super) fn settled(&mut self) {
        self.jobs.retain(|j| j.step != Step::Settling);
    }

    fn failed(&mut self, i: usize, why: Words, cx: &mut Cx<Msg>) {
        let job = self.jobs.remove(i);
        let title = job.deed.failed();
        self.news = Some(News { page: job.page, tone: Tone::Bad, title, detail: why, locked: false });
        self.look_after(&job.deed, cx);
    }

    fn refused(&mut self, i: usize, why: Words, cx: &mut Cx<Msg>) {
        let job = self.jobs.remove(i);
        let title = if why.is_empty() { t("İzin vermedin.", "You did not allow it.") } else { why };
        // Without a question the rules said no. haled then speaks of Memo, but it was the person who
        // asked, and they have to know what that has to do with them.
        let asked = job.shown || job.step == Step::Waiting;
        let locked = !asked && job.deed.is_held_by_lock() && self.mode == Known::Yes(Mode::Locked);
        let detail = if locked {
            t(
                "Kilitliyken sistem buradan da değiştirilemez.",
                "While it is locked, the system cannot be changed from here either.",
            )
        } else {
            Words::default()
        };
        self.news = Some(News { page: job.page, tone: Tone::Plain, title, detail, locked });
        self.look_after(&job.deed, cx);
    }

    fn look_after(&mut self, deed: &Deed, cx: &mut Cx<Msg>) {
        for topic in deed.touches().iter().chain(&[Topic::Events, Topic::Pending]) {
            self.want(*topic, cx);
        }
    }
}
