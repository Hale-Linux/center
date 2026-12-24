//! Presses everything on every page, by mouse and by key. A picture shows that a button is there, not that
//! it does something.

mod world;

use hale_center::app::{Center, Msg, Page};
use hale_ui::{
    App, Code, Cx, Env, Event, Key, Lang, Mood, Node, Options,
    headless::{Reach, Reached, Stage},
};
use std::{cell::RefCell, collections::HashSet, rc::Rc};
use world::World;

/// The program, until it is deaf: then it only writes down what it is told, so that the page stays.
struct Deaf(Center, Rc<RefCell<Option<Vec<String>>>>);

impl App for Deaf {
    type Msg = Msg;

    fn view(&self, env: &Env) -> Node<Msg> {
        self.0.view(env)
    }

    fn start(&mut self, cx: &mut Cx<Msg>) {
        self.0.start(cx);
    }

    fn update(&mut self, msg: Msg, cx: &mut Cx<Msg>) {
        match &mut *self.1.borrow_mut() {
            // The program says this to itself after a while.
            Some(_) if matches!(msg, Msg::Late(_)) => {}
            Some(all) => all.push(format!("{msg:?}")),
            None => self.0.update(msg, cx),
        }
    }

    fn key(&mut self, key: &Key, cx: &mut Cx<Msg>) {
        self.0.key(key, cx);
    }
}

/// Goes there with Tab, which also brings it into view, and says where it is.
fn walk(stage: &mut Stage<Deaf>, r: &Reach) -> (f32, f32) {
    let steps = (0..500)
        .take_while(|_| {
            stage.focus() != Some(r.id) && {
                stage.press(Code::Tab);
                true
            }
        })
        .count();
    assert!(steps < 500, "Tab does not come to {r:?}");
    let [x, y, w, h] = stage.reach().into_iter().find(|n| n.id == r.id).unwrap().seen;
    assert!(w > 4.0 && h > 4.0, "{r:?} cannot be brought into view");
    (x + w / 2.0, y + h / 2.0)
}

fn press_all(world: World, page: Page, first: &[Msg], size: (u32, u32), lang: Lang) {
    let heard = Rc::new(RefCell::new(None));
    let app = Deaf(world::center(&Rc::new(RefCell::new(world)), page), heard.clone());
    let mut stage = Stage::new(app, size.0, size.1, 1.0, Options { lang, mood: Mood::Night, still: false });
    stage.advance(500.0);
    for msg in first {
        stage.engine().send(msg.clone());
        stage.advance(700.0);
    }
    *heard.borrow_mut() = Some(Vec::new());
    let mut said = HashSet::new();
    for r in stage.reach() {
        let Reached::Press { hold, .. } = r.kind else { continue };
        let take = || heard.borrow_mut().as_mut().map(std::mem::take).unwrap_or_default();
        let long = f64::from(hold) + 100.0;
        let (x, y) = walk(&mut stage, &r);
        stage.event(Event::Move { screen: 0, x, y });
        stage.event(Event::Button(true));
        stage.advance(long);
        stage.event(Event::Button(false));
        let by_mouse = take();
        assert_eq!(by_mouse.len(), 1, "{page:?} {lang:?}: {r:?} by mouse says {by_mouse:?}");
        for code in [Code::Enter, Code::Space] {
            walk(&mut stage, &r);
            stage.hold(code);
            stage.advance(long);
            stage.release(code);
            assert_eq!(take(), by_mouse, "{page:?} {lang:?}: {r:?} by {code:?}");
        }
        said.extend(by_mouse);
    }
    for other in Page::ALL {
        assert!(said.contains(&format!("{:?}", Msg::Go(other))), "{page:?}: no way to {other:?}");
    }
}

#[test]
fn everything_on_every_page_can_be_pressed() {
    std::thread::scope(|all| {
        for page in Page::ALL {
            all.spawn(move || {
                for world in [World::ordinary, World::long, World::empty, World::broken] {
                    press_all(world(), page, &[], (1000, 720), Lang::Tr);
                    press_all(world(), page, &[], (760, 520), Lang::En);
                }
            });
        }
    });
    press_all(World::ordinary(), Page::Help, &[Msg::Collect, Msg::Part(6)], (1000, 720), Lang::Tr);
}
