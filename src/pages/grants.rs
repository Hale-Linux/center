//! What the person allowed to the widgets on their desktop, and the way to take it back.

use crate::{
    app::{Center, Msg, parts},
    model::Grant,
    work::Deed,
};
use hale_ui::prelude::*;

/// The list. Without a permission, or with a haled that knows none, there is nothing to show.
pub fn draw(app: &Center) -> Option<Node<Msg>> {
    let all = app.grants.get().filter(|all| !all.is_empty())?;
    let hint = t(
        "Bir parçanın iznini alırsan masaüstünde kalır, ama buradakilere artık ulaşamaz.",
        "A widget without its permission stays on the desktop, but no longer reaches what is listed here.",
    );
    let rows = column(all.iter().map(|g| line(app, g))).gap(18.0).width(FILL);
    let hint = text(hint).size(14.0).ink(Ink::Text3).max_width(parts::READABLE);
    let name = parts::group(t("İzin verdiğin parçalar", "Widgets you gave permission to"));
    Some(column([name, rows, hint]).gap(12.0).width(FILL).max_width(parts::READABLE))
}

fn line(app: &Center, g: &Grant) -> Node<Msg> {
    let deed = Deed::Revoke(g.name.clone());
    let busy = app.jobs.iter().any(|j| j.deed == deed);
    let mut words = vec![text(&g.title).medium().lines(2).node()];
    words.extend(g.text.iter().map(|s| text(s).size(15.0).ink(Ink::Text2).lines(4).node()));
    let back = link(t("İzni geri al", "Take back"), Msg::Do(deed)).id(&*format!("revoke {}", g.name)).size(15.0);
    row([column(words).gap(3.0).width(FILL), back.enabled(!busy).node()]).gap(24.0).items(Align::Baseline).width(FILL)
}
