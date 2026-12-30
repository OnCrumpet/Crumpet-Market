//! Music as the screen shows it: what `albums.rs` knows, in the words and the shapes of the
//! interface, and the cover that is drawn for an album without a picture.

use crate::albums::{Listening, Opened, Page, Songs, Step};
use crate::albums_pictures::{kept_cover, kept_photo};
use crate::cards::tint_for;
use crate::i18n::{tr, trn};
use crate::text::{initials, l};
use crate::watch_show::{dotted, length, put, ADD_SERVER};
use crate::{
    AlbumCard, AlbumMaker, AlbumPage, AlbumRow, AlbumSong, Albums, App, AppWindow, WatchCredit, WatchHint, WatchWay,
};
use crumpet_fetch::music::front::{self, At, Card, Opens, OwnWay, Row, Shown};
use crumpet_fetch::music::services::Leads;
use crumpet_fetch::music::{Track, CREDITS};
use slint::{Color, Global, Model, ModelRc, SharedString, VecModel};
use std::sync::Arc;

/// How many blank covers stand in a row that is on its way.
const BLANKS: usize = 8;
/// How many of the songs a search found stand among its rows; the rest are a page of their own.
const SONGS: usize = 8;

/// The cover drawn for an album that has no picture: a figure and two colours, made from what
/// tells it from the others. The same album always has the same.
struct Look {
    tint: Color,
    ink: Color,
    figure: i32,
}

fn look(of: &str) -> Look {
    // (FNV, with its bits stirred once more: the ids of a list may differ in a digit alone.)
    let mut hash = of.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3));
    hash ^= hash >> 29;
    hash = hash.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    hash ^= hash >> 32;
    let hue = (hash % 360) as f32;
    // (How far the ink is from the paper round the circle of colours: kin to it, or across.)
    let turn = [25.0, 140.0, 180.0, 215.0, 330.0][(hash >> 10) as usize % 5];
    Look {
        tint: Color::from_hsva(hue, 0.62, 0.8, 1.0),
        ink: Color::from_hsva((hue + turn) % 360.0, 0.42, 1.0, 1.0),
        figure: (hash >> 20) as i32 & 0x3ff,
    }
}

/// What a card's look is made from: its album's id, or the names of one that has none.
fn look_of(card: &Card) -> Look {
    match &card.opens {
        Opens::Album(id) | Opens::Artist(id) => look(&id.to_string()),
        Opens::Own(_) => look(&format!("{} {}", card.name, card.by)), // (not shown)
    }
}

/// A card. `of_one`: it stands on the page of who made it, where only its year is news.
fn card(card: &Card, own_row: bool, of_one: bool) -> AlbumCard {
    let person = matches!(card.opens, Opens::Artist(_));
    let yours = if card.own && !own_row { tr("Yours") } else { String::new() };
    let year = card.year.map(|year| year.to_string()).unwrap_or_default();
    let kind = card.kind.map(|kind| tr(kind.label())).unwrap_or_default();
    let (note, spoken) = if person {
        (yours.clone(), yours.clone())
    } else if of_one {
        (dotted([year.clone(), kind.clone()]), dotted([year, kind, yours.clone()]))
    } else {
        (card.by.clone(), dotted([card.by.clone(), kind, year, yours.clone()]))
    };
    let Look { tint, ink, figure } = look_of(card);
    AlbumCard {
        key: card.key.as_str().into(),
        name: card.name.as_str().into(),
        note: note.into(),
        spoken: spoken.into(),
        // (On a circle there is no corner for it: it is the line under the name.)
        badge: if person { SharedString::new() } else { yours.into() },
        picture: kept_cover(&card.key).unwrap_or_default(),
        tint,
        ink,
        figure,
        round: person,
        initials: persons_letters(&card.name),
    }
}

/// The letters of an artist without a photo. Both are capitals, as in a person's own
/// initials: "JV", where a service's tile says "Sp".
fn persons_letters(name: &str) -> SharedString {
    initials(name).to_uppercase().into()
}

/// A song that opens its album.
fn song(card: &Card) -> AlbumSong {
    AlbumSong {
        key: card.key.as_str().into(),
        name: card.name.as_str().into(),
        by: card.by.as_str().into(),
        spoken: card.by.as_str().into(),
        ..AlbumSong::default()
    }
}

/// "3:42", "1:03:05".
fn clock(seconds: u32) -> String {
    match (seconds / 3600, seconds / 60 % 60, seconds % 60) {
        (0, minutes, seconds) => format!("{minutes}:{seconds:02}"),
        (hours, minutes, seconds) => format!("{hours}:{minutes:02}:{seconds:02}"),
    }
}

/// The same for someone who has it read out.
fn clock_in_words(seconds: u32) -> String {
    let (minutes, seconds) = (seconds / 60, seconds % 60);
    let part = |n: u32, said: String| if n == 0 { String::new() } else { said };
    let minutes = part(minutes, trn("{n} minute", "{n} minutes", minutes as usize));
    let seconds = part(seconds, trn("{n} second", "{n} seconds", seconds as usize));
    [minutes, seconds].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(" ")
}

fn tracks(tracks: &[Track]) -> Vec<AlbumSong> {
    let discs = tracks.iter().any(|track| track.disc > 1);
    let one = |track: &Track| {
        let number = if discs { format!("{}-{}", track.disc, track.number) } else { track.number.to_string() };
        AlbumSong {
            key: number.as_str().into(),
            number: number.into(),
            name: track.name.as_str().into(),
            by: track.by.as_str().into(),
            length: track.seconds.map(clock).unwrap_or_default().into(),
            spoken: [track.by.clone(), track.seconds.map(clock_in_words).unwrap_or_default()]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
                .into(),
        }
    };
    tracks.iter().map(one).collect()
}

fn own_way(way: &OwnWay) -> WatchWay {
    let songs = way.songs.map(|n| trn("{n} song", "{n} songs", n as usize));
    WatchWay {
        name: way.server.as_str().into(),
        how: dotted([tr("In your own library"), way.software.name().to_string()].into_iter().chain(songs)).into(),
        action: l("Open"),
        best: true,
        initials: initials(&way.server).into(),
        tint: tint_for(&format!("x:{}", way.software.name())), // (not shown)
        ..WatchWay::default()
    }
}

/// A service: its button says whether it opens the thing itself or a search for it.
fn service_way(at: &At, person: bool) -> WatchWay {
    let action = match at.way.leads {
        Leads::Title if person => "Open the artist",
        Leads::Title => "Open the album",
        Leads::Search => "Search there",
        Leads::Front => "Open its website",
        Leads::List => "See who has it",
    };
    let name = at.service.name;
    WatchWay {
        name: name.into(),
        how: if at.way.leads == Leads::Title { "".into() } else { l("It may not have it") },
        action: l(action),
        initials: initials(name).into(),
        tint: tint_for(name),
        ..WatchWay::default()
    }
}

fn blanks(round: bool) -> Vec<AlbumCard> {
    let grey = Color::from_rgb_u8(0x6e, 0x72, 0x78);
    vec![AlbumCard { tint: grey, ink: grey, figure: -1, round, ..AlbumCard::default() }; BLANKS]
}

/// A row, or `None` for one that has nothing.
fn row(row: &Row, shown: &Shown, coming: bool) -> Option<AlbumRow> {
    let made = AlbumRow { key: row.key().into(), title: l(row.title()), ..AlbumRow::default() };
    if shown.cards.is_empty() {
        let blank = || ModelRc::new(VecModel::from(blanks(matches!(row, Row::Artists))));
        return coming.then(|| AlbumRow { coming: true, cards: blank(), ..made });
    }
    if matches!(row, Row::SongsFound(_)) {
        let songs: Vec<AlbumSong> = shown.cards.iter().take(SONGS).map(song).collect();
        let more = shown.cards.len() > SONGS;
        return Some(AlbumRow { songs: ModelRc::new(VecModel::from(songs)), more, ..made });
    }
    let own = matches!(row, Row::Own | Row::OwnFound(_));
    let cards: Vec<AlbumCard> = shown.cards.iter().map(|of| card(of, own, false)).collect();
    Some(AlbumRow { cards: ModelRc::new(VecModel::from(cards)), more: shown.more, ..made })
}

fn put_cards(shown: ModelRc<AlbumCard>, made: Vec<AlbumCard>, set: impl FnOnce(ModelRc<AlbumCard>)) {
    put(shown, made, |before, now| before.key == now.key, set);
}

fn put_songs(shown: ModelRc<AlbumSong>, made: Vec<AlbumSong>, set: impl FnOnce(ModelRc<AlbumSong>)) {
    put(shown, made, |before, now| before.key == now.key, set);
}

impl App {
    /// Show whatever page the person is on, as it now stands.
    pub(crate) fn paint_albums(self: &Arc<Self>, ui: &AppWindow) {
        let albums = Albums::get(ui);
        {
            let listening = self.listening.lock().unwrap();
            paint_rows(&albums, &listening);
            if let Some(whole) = &listening.whole {
                albums.set_whole_title(l(whole.row.title()));
                let songs = matches!(whole.row, Row::SongsFound(_));
                let own = matches!(whole.row, Row::Own | Row::OwnFound(_));
                let (cards, list): (Vec<AlbumCard>, Vec<AlbumSong>) = match songs {
                    true => (Vec::new(), whole.cards.iter().map(song).collect()),
                    false => (whole.cards.iter().map(|of| card(of, own, false)).collect(), Vec::new()),
                };
                put_cards(albums.get_whole(), cards, |cards| albums.set_whole(cards));
                put_songs(albums.get_whole_songs(), list, |songs| albums.set_whole_songs(songs));
                albums.set_whole_more(whole.more);
                albums.set_whole_coming(whole.asking);
            }
            if let Some(opened) = listening.page() {
                paint_page(&albums, opened);
            }
            albums.set_in_whole(listening.whole.is_some());
            albums.set_view(match listening.on() {
                None => 0,
                Some(Step::Whole(_)) => 1,
                Some(Step::Found(_)) => 2,
                Some(Step::Artist(_) | Step::Album(_)) => 3,
            });
        }
        self.album_page_pictures(ui);
    }
}

fn paint_rows(albums: &Albums, listening: &Listening) {
    // (Under a page that was opened from it as well: Back comes to it.)
    let found = matches!(listening.trail.first(), Some(Step::Found(_)));
    // The first time the list is on its way, its rows stand there blank, and also while they
    // are laid out anew.
    let first = listening.asking && listening.list.is_none() || !listening.laid;
    let coming = if found { listening.found.is_none() } else { first };
    let none = Vec::new();
    let these = if found { listening.found.as_ref().unwrap_or(&none) } else { &listening.rows };
    let mut rows: Vec<AlbumRow> = these.iter().filter_map(|(of, shown)| row(of, shown, first && !found)).collect();
    if first && !found && these.is_empty() {
        let all = front::rows(&listening.theirs);
        rows = all.iter().filter_map(|of| row(of, &Shown::default(), true)).collect();
    }
    // (Where there was no list to look through, that is what is said.)
    albums.set_nothing(found && !coming && rows.is_empty() && !listening.unread);
    // (The cards of a row that is there already are changed in place: the keyboard may be on
    // one of them.)
    let rows = rows.into_iter().enumerate().map(|(at, mut row)| {
        if let Some(before) = albums.get_rows().row_data(at).filter(|before| before.key == row.key) {
            let mut fresh = None;
            put_cards(before.cards.clone(), row.cards.iter().collect(), |cards| fresh = Some(cards));
            row.cards = fresh.unwrap_or(before.cards);
            let mut fresh = None;
            put_songs(before.songs.clone(), row.songs.iter().collect(), |songs| fresh = Some(songs));
            row.songs = fresh.unwrap_or(before.songs);
        }
        row
    });
    let rows: Vec<AlbumRow> = rows.collect();
    put(albums.get_rows(), rows, |before, now| before.key == now.key, |rows| albums.set_rows(rows));
    albums.set_rows_tick(albums.get_rows_tick().wrapping_add(1));
    albums.set_coming(coming);
    albums.set_unread(listening.unread);
    albums.set_searched(match listening.trail.first() {
        Some(Step::Found(words)) => words.as_str().into(),
        _ => SharedString::new(),
    });
    put(albums.get_hints(), hints(listening), |a, b| a.id == b.id, |hints| albums.set_hints(hints));
    let credits: Vec<WatchCredit> =
        CREDITS.iter().map(|(text, page)| WatchCredit { text: l(text), page: (*page).into() }).collect();
    put(albums.get_credits(), credits, |a, b| a == b, |credits| albums.set_credits(credits));
}

fn paint_page(albums: &Albums, opened: &Opened) {
    let person = matches!(opened.step, Step::Artist(_));
    let key = match &opened.step {
        Step::Artist(id) | Step::Album(id) => id.to_string(),
        _ => return,
    };
    let Look { tint, ink, figure } = look(&key);
    let mut page = AlbumPage { person, tint, ink, figure, ..AlbumPage::default() };
    if let Some(card) = &opened.card {
        (page.name, page.by) = (card.name.as_str().into(), card.by.as_str().into());
    }
    let mut makers = Vec::new();
    let mut made = Vec::new();
    let mut songs = Vec::new();
    let mut ways: Vec<WatchWay> = Vec::new();
    let mut sure = 0;
    let mut where_to = |own: &[OwnWay], at: &[At]| {
        sure = own.len() + at.iter().filter(|at| at.way.leads == Leads::Title).count();
        ways = own.iter().map(own_way).chain(at.iter().map(|at| service_way(at, person))).collect();
    };
    match &opened.page {
        Some(Page::Artist(of)) => {
            where_to(&of.own, &of.at);
            page.name = of.artist.name.as_str().into();
            let since = of.artist.since.map(|year| tr("Since {}").replace("{}", &year.to_string()));
            let albums = match of.how_many_albums() {
                0 => String::new(),
                many => trn("{n} album", "{n} albums", many),
            };
            page.facts = dotted([since.unwrap_or_default(), albums]).into();
            made = of.albums.iter().map(|of| card(of, false, true)).collect();
            // (Whose they are is said where it is somebody else as well.)
            let alone = |card: &Card| {
                song(&Card {
                    by: Some(&card.by).filter(|by| **by != of.artist.name).cloned().unwrap_or_default(),
                    ..card.clone()
                })
            };
            songs = of.songs.iter().map(alone).collect();
        }
        Some(Page::Album(of)) => {
            where_to(&of.own, &of.at);
            let album = &of.album;
            (page.name, page.by) = (album.name.as_str().into(), album.by.as_str().into());
            let mut facts = vec![tr(album.kind.label()), album.released.clone()];
            if let Songs::Here(all) = &opened.songs {
                songs = tracks(all);
                if !all.is_empty() {
                    facts.push(trn("{n} song", "{n} songs", all.len()));
                }
                // (Only where every one of them says how long it is.)
                let seconds: Option<u32> = all.iter().map(|track| track.seconds).sum();
                facts.extend(seconds.filter(|seconds| *seconds >= 60).map(|seconds| length(seconds / 60)));
            }
            page.facts = dotted(facts).into();
            let maker = |artist: &crumpet_fetch::music::Artist| AlbumMaker {
                id: artist.id.to_string().into(),
                name: artist.name.as_str().into(),
            };
            makers = of.artists.iter().map(maker).collect();
        }
        None => {}
    }
    page.initials = persons_letters(&page.name);
    page.genres = opened.more.genres.join(", ").into();
    if let Some(about) = &opened.more.about {
        page.about = about.text.as_str().into();
        page.about_from = dotted([about.credit.source.clone(), about.credit.licence.clone()]).into();
        page.about_page = about.credit.link.as_str().into();
    }
    page.picture = kept_cover(&key).filter(|_| !person).unwrap_or_default();
    if let Some(photo) = opened.more.portrait.as_ref().filter(|_| person) {
        page.photo_credit = tr("Photo: {}").replace("{}", &photo.credit()).into();
        page.photo_page = photo.page.as_str().into();
        page.picture = kept_photo(&photo.url).unwrap_or_default();
    }
    page.key = key.into();
    albums.set_page(page);
    albums.set_page_coming(opened.asking);
    albums.set_page_gone(!opened.asking && opened.page.is_none());
    albums.set_songs_state(match opened.songs {
        _ if person => 0,
        Songs::Asked => 1,
        Songs::Here(_) => 0,
        Songs::Failed => 2,
    });
    albums.set_sure_ways(sure as i32);
    put(albums.get_makers(), makers, |a, b| a.id == b.id, |makers| albums.set_makers(makers));
    put(albums.get_ways(), ways, |a, b| a.name == b.name && a.best == b.best, |ways| albums.set_ways(ways));
    put_cards(albums.get_made(), made, |made| albums.set_made(made));
    put_songs(albums.get_songs(), songs, |songs| albums.set_songs(songs));
}

/// What would show the person more, while they have not done it.
fn hints(listening: &Listening) -> Vec<WatchHint> {
    if listening.has_server || !listening.laid {
        return Vec::new();
    }
    vec![WatchHint {
        id: ADD_SERVER.into(),
        title: l("Your own music"),
        text: l("Sign in to your Jellyfin, Emby, Plex or Navidrome server, and an album's page says first whether you have it."),
        action: l("Connect your server"),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn albums_look_different_and_each_always_the_same() {
        // (Ids as they are in a list: alike but for a digit.)
        let ids: Vec<String> = (0..60).map(|n| format!("00000000-0000-4000-8b00-{n:012}")).collect();
        let drawn = |id: &String| {
            let look = look(id);
            (look.tint.as_argb_encoded(), look.ink.as_argb_encoded(), look.figure % 40)
        };
        let all: HashSet<_> = ids.iter().map(drawn).collect();
        assert!(all.len() >= 59, "{} of 60 differ", all.len());
        assert_eq!(drawn(&ids[7]), drawn(&ids[7]));
        // Every figure turns up, and none stands beside itself all along a row.
        let figures: Vec<i32> = ids.iter().map(|id| look(id).figure % 8).collect();
        assert_eq!(figures.iter().collect::<HashSet<_>>().len(), 8);
        let twins = figures.windows(2).filter(|pair| pair[0] == pair[1]).count();
        assert!(twins < 15, "{twins} of 59 beside the same");
        assert!(figures.iter().all(|figure| *figure >= 0));
    }

    #[test]
    fn an_artist_has_capitals_until_there_is_a_photo() {
        assert_eq!(["Juno Vale", "Sölvi Ránsson", "湯気", "Ö"].map(persons_letters), ["JV", "SR", "湯気", "Ö"]);
    }

    #[test]
    fn a_songs_length_is_written_and_said() {
        assert_eq!([clock(222), clock(58), clock(3785)], ["3:42", "0:58", "1:03:05"]);
        assert_eq!(clock_in_words(222), "3 minutes 42 seconds");
        assert_eq!([clock_in_words(60), clock_in_words(1)], ["1 minute", "1 second"]);
    }

    #[test]
    fn the_songs_of_two_discs_say_which() {
        let track = |disc, number| Track { disc, number, name: "x".into(), seconds: Some(61), by: "Somebody".into() };
        let numbers = |of: &[Track]| tracks(of).iter().map(|song| song.number.to_string()).collect::<Vec<_>>();
        assert_eq!(numbers(&[track(1, 1), track(1, 2)]), ["1", "2"]);
        assert_eq!(numbers(&[track(1, 1), track(2, 1)]), ["1-1", "2-1"]);
        assert_eq!(tracks(&[track(1, 1)])[0].spoken, "Somebody, 1 minute 1 second");
    }
}
