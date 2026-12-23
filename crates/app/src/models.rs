//! Changing what a list on screen shows without making the list again.
//!
//! The pages are made again whenever something they show may have changed, which is
//! often: every background job that ends asks for it. Handing the interface a new
//! list each time made it take every row and tile down and build them again, in the
//! middle of whatever the person was doing with the remote, though almost always
//! nothing they could see had changed. Crumpet Kit keeps the list that is there and
//! writes only the rows that differ; here is what counts as the same row of a page.

use crate::{AppCard, Section};
use slint::{Model, ModelRc};

pub(crate) use crumpet_kit::models::{put, put_by};

/// As [`put`], for the rows of a page: a row is the same when its heading is and its
/// cards are, whichever list holds them. A row that differs is put in whole, with its
/// own list of cards: the cards of two rows are never written into one another's
/// list (a desktop's rows and a TV's share theirs).
pub(crate) fn put_sections(current: ModelRc<Section>, new: Vec<Section>) -> Option<ModelRc<Section>> {
    put_by(current, new, |was, is| {
        Section { apps: ModelRc::default(), ..was.clone() } == Section { apps: ModelRc::default(), ..is.clone() }
            && same_cards(&was.apps, &is.apps)
    })
}

/// Do two lists hold the same cards, in the same order?
pub(crate) fn same_cards(was: &ModelRc<AppCard>, is: &ModelRc<AppCard>) -> bool {
    was.row_count() == is.row_count() && was.iter().zip(is.iter()).all(|(was, is)| was == is)
}

#[cfg(test)]
mod tests {
    use super::*;
    use slint::VecModel;

    #[test]
    fn a_row_is_the_same_by_what_is_in_it() {
        let card = |name: &str| AppCard { name: name.into(), ..Default::default() };
        let row = |title: &str, names: &[&str]| Section {
            title: title.into(),
            apps: ModelRc::new(VecModel::from(names.iter().map(|name| card(name)).collect::<Vec<_>>())),
            ..Default::default()
        };
        let rows: ModelRc<Section> = ModelRc::new(VecModel::from(vec![row("One", &["a", "b"]), row("Two", &["c"])]));
        let first = rows.row_data(0).unwrap().apps;
        assert!(put_sections(rows.clone(), vec![row("One", &["a", "b"]), row("Two", &["d"])]).is_none());
        // The row that did not change kept its own list of cards; the other has new ones.
        assert!(rows.row_data(0).unwrap().apps == first);
        assert_eq!(rows.row_data(1).unwrap().apps.row_data(0).unwrap().name, "d");
    }
}
