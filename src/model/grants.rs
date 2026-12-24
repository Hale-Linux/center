//! What the person allowed to the widgets on their desktop.

use super::{Trouble, list, read, shorten, title};
use hale_ui::Words;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::BTreeMap;

/// What one widget was allowed.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Grant {
    /// Names it for haled.
    #[serde(skip)]
    pub name: String,
    /// What the person calls it.
    pub title: Words,
    /// One sentence for each thing it may do, in the words of the approval screen.
    #[serde(deserialize_with = "sentences")]
    pub text: Vec<Words>,
}

/// More widgets than fit on a desktop, and more wishes than there are.
const MOST: usize = 40;
const MOST_TEXTS: usize = 8;
const TITLE: usize = 60;
const TEXT: usize = 300;

fn sentences<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Words>, D::Error> {
    Option::<Vec<Value>>::deserialize(d).map(list)
}

/// Reads the answer of `GetWidgetGrants`: the grants by the names of the widgets.
pub fn grants(json: &str) -> Result<Vec<Grant>, Trouble> {
    let all: Option<BTreeMap<String, Value>> = read(json)?;
    let one = |(name, v): (String, Value)| {
        let mut g: Grant =
            serde_json::from_value(v).inspect_err(|e| eprintln!("hale-center: a permission: {e}")).ok()?;
        title(&mut g.title, TITLE);
        if g.title.is_empty() {
            g.title = hale_ui::same(name.clone());
            title(&mut g.title, TITLE);
        }
        g.text.truncate(MOST_TEXTS);
        g.text.iter_mut().for_each(|t| shorten(t, TEXT));
        g.name = name;
        Some(g)
    };
    Ok(all.unwrap_or_default().into_iter().filter_map(one).take(MOST).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use hale_ui::{same, t};

    #[test]
    fn permissions_are_read_and_nonsense_is_left_out() {
        let all = grants(
            r#"{"saat": {"allows": ["calendar"], "title": {"tr": "Saat", "en": "Clock"}, "time": 5,
                         "text": [{"tr": "Takvimini okuyabilir.", "en": "It can read your calendar."}, 4]},
                "bozuk": 7, "adsiz": {"text": null}}"#,
        )
        .unwrap();
        assert_eq!(all.iter().map(|g| g.name.as_str()).collect::<Vec<_>>(), ["adsiz", "saat"]);
        assert_eq!(all[0].title, same("adsiz"));
        assert_eq!((all[1].title.clone(), all[1].text.len()), (t("Saat", "Clock"), 1));
        assert_eq!(grants("null"), Ok(Vec::new()));
        assert!(grants("[]").is_err());
    }
}
