//! What lies on a colour can be read there: the words, dots and rings Crumpet Market puts
//! on an app's own colour, on a picture, or over a source's colour.
//!
//! Crumpet Kit's own test does this for the theme's plain colours. Here the strengths are
//! read from the `.slint` files themselves and the colours from the running theme, so
//! changing either is what this checks. Measured as the Web Content Accessibility
//! Guidelines do: 4.5 to 1 for words, 3 to 1 for what is not words or is large.

use crumpet_market::{AppWindow, SourceHues, Theme};
use slint::{ComponentHandle, Model};

type Rgb = [f64; 3];

const LISTS: &str = include_str!("../ui/lists.slint");
const OVERLAYS: &str = include_str!("../ui/overlays.slint");
const DETAILS: &str = include_str!("../ui/details.slint");
const WIDGETS: &str = include_str!("../ui/widgets.slint");
const TV: &str = include_str!("../ui/tv.slint");
const BANNERS: &str = include_str!("../ui/tv-banners.slint");
const PLUGINS: &str = include_str!("../ui/plugin-settings.slint");

const WHITE: Rgb = [255.0; 3];
const BLACK: Rgb = [0.0; 3];

fn luminance(c: Rgb) -> f64 {
    let linear =
        |c: f64| if c / 255.0 <= 0.03928 { c / 255.0 / 12.92 } else { ((c / 255.0 + 0.055) / 1.055).powf(2.4) };
    0.2126 * linear(c[0]) + 0.7152 * linear(c[1]) + 0.0722 * linear(c[2])
}

fn contrast(a: Rgb, b: Rgb) -> f64 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// One colour over another at so much of its strength.
fn over(top: Rgb, under: Rgb, strength: f64) -> Rgb {
    [0, 1, 2].map(|i| top[i] * strength + under[i] * (1.0 - strength))
}

/// Slint's `darker`: the brightness divided, the hue kept.
fn darker(c: Rgb, by: f64) -> Rgb {
    c.map(|part| part / (1.0 + by))
}

/// A colour written `0d3b26` or, with a strength, `ffffffd0`.
fn hex(text: &str) -> (Rgb, f64) {
    let part = |at: usize| u8::from_str_radix(&text[at..at + 2], 16).unwrap() as f64;
    ([part(0), part(2), part(4)], if text.len() == 8 { part(6) / 255.0 } else { 1.0 })
}

/// What stands between two texts, the first time they come after `place`.
fn between<'a>(file: &'a str, place: &str, before: &str, after: &str) -> &'a str {
    let start = file.find(place).unwrap_or_else(|| panic!("no “{place}”: this test has to follow what moved"));
    let rest = &file[start..];
    let rest = &rest[rest.find(before).unwrap_or_else(|| panic!("no “{before}” after “{place}”")) + before.len()..];
    &rest[..rest.find(after).unwrap_or_else(|| panic!("no “{after}” after “{before}”"))]
}

/// The same as a number, a percentage as its share of one.
fn number(file: &str, place: &str, before: &str, after: &str) -> f64 {
    let text = between(file, place, before, after);
    match text.strip_suffix('%') {
        Some(percent) => percent.parse::<f64>().unwrap() / 100.0,
        None => text.parse().unwrap_or_else(|_| panic!("“{text}” after “{before}” is no number")),
    }
}

fn plain(c: slint::Color) -> Rgb {
    [c.red() as f64, c.green() as f64, c.blue() as f64]
}

fn assert_reads(what: &str, on: Rgb, colour: Rgb, least: f64) {
    let ratio = contrast(colour, on);
    assert!(ratio >= least, "{what}: {colour:.0?} on {on:.0?} is {ratio:.2} to 1, of {least}");
}

/// The colours of one theme that are needed here.
struct Shade {
    name: &'static str,
    ui: AppWindow,
}

impl Shade {
    fn both() -> [Shade; 2] {
        i_slint_backend_testing::init_no_event_loop();
        [("light", 1), ("dark", 2)].map(|(name, mode)| {
            let ui = AppWindow::new().unwrap();
            ui.global::<Theme>().set_mode(mode);
            Shade { name, ui }
        })
    }
    fn theme(&self) -> Theme<'_> {
        self.ui.global::<Theme>()
    }
    /// Every source's colour, without the first, which is none.
    fn hues(&self) -> Vec<Rgb> {
        let more = self.ui.global::<SourceHues>().get_more();
        self.theme().get_source_hues().iter().skip(1).chain(more.iter()).map(plain).collect()
    }
}

/// The ten colours an app without a picture gets.
fn tints() -> Vec<Rgb> {
    let cards = include_str!("../src/cards.rs");
    let list = between(cards, "const TINTS", "=\n", "];");
    let list = list.split("0x").skip(1).map(|rest| u32::from_str_radix(&rest[..6], 16).expect("0xRRGGBB"));
    let tints: Vec<Rgb> = list.map(|c| [(c >> 16 & 255) as f64, (c >> 8 & 255) as f64, (c & 255) as f64]).collect();
    assert_eq!(tints.len(), 10);
    tints
}

/// Every colour a banner can start from: a source's, a made-up one, or an icon's own.
fn banner_colours(shade: &Shade) -> Vec<Rgb> {
    let mut all: Vec<Rgb> = shade.theme().get_source_banners().iter().skip(1).map(plain).collect();
    all.extend(tints());
    // An icon's, as src/pictures.rs makes them: as bright as white words allow once it
    // is darkened by 55%, and at most 0.85.
    for hue in (0..360).step_by(3) {
        for strong in [0.35, 0.5, 0.65, 0.8] {
            let mut value: f64 = 0.85;
            let colour = |value: f64| {
                let part = |n: f64| {
                    let k = (n + hue as f64 / 60.0) % 6.0;
                    255.0 * value * (1.0 - strong * k.min(4.0 - k).clamp(0.0, 1.0))
                };
                [part(5.0), part(3.0), part(1.0)]
            };
            while value > 0.4 && contrast(WHITE, darker(colour(value), 0.55)) < 4.5 {
                value -= 0.02;
            }
            all.push(colour(value));
        }
    }
    all
}

/// The lightest ground white words get on each banner.
fn banner_grounds(shade: &Shade) -> Vec<Rgb> {
    let rule = "public pure function under-words";
    let (night, _) = hex(between(LISTS, rule, "mix(#", ","));
    // (`a.mix(b, share)` keeps that share of a.)
    let kept = number(LISTS, rule, "#07090d, ", ")");
    let lightest = |place: &str| {
        let stops = between(LISTS, place, "deg, ", ";");
        let stops = stops.split("under-words(app, ").skip(1).map(|rest| rest.split('%').next().unwrap());
        stops.map(|stop| stop.parse::<f64>().unwrap() / 100.0).fold(f64::MAX, f64::min)
    };
    let how = lightest("(100deg, CardLook.under-words").min(lightest("(140deg, CardLook.under-words"));
    assert!(how < 0.3, "the light end of the gradients was not found");
    banner_colours(shade).into_iter().map(|colour| over(darker(colour, how), night, kept)).collect()
}

#[test]
fn everything_on_an_apps_own_colour_can_be_read_whatever_that_colour_is() {
    for shade in Shade::both() {
        let (faint, strength) = hex(between(LISTS, "text: PickWords.label(app)", "color: #", ";"));
        let dots =
            number(LISTS, "background: compact ? Theme.text.with-alpha", "white.with-alpha(i == root.at ? 1 : ", ")");
        let label = hex(between(LISTS, "component SourceChip", "background: root.on-picture ? #", " "));
        let mixed = number(LISTS, "component SourceChip", ".mix(white, ", ")");
        let dark = shade.theme().get_dark();
        for ground in banner_grounds(&shade) {
            assert_reads("the name", ground, WHITE, 4.5);
            assert_reads("the summary", ground, over(faint, ground, strength), 4.5);
            // (The ring round the banner, and round a kind word in it, is white as well.)
            assert_reads("a dot of the row", ground, over(WHITE, ground, dots), 3.0);
            // The label of where it is from, and the dot in that source's colour.
            let label = over(label.0, ground, label.1);
            assert_reads("a source's name", label, WHITE, 4.5);
            for hue in shade.hues() {
                let dot = if dark { hue } else { over(hue, WHITE, mixed) };
                assert_reads(&format!("{}: a source's dot on a banner", shade.name), label, dot, 3.0);
            }
        }
        // A sale's price has a ground of its own.
        let said = [
            "background: root.grounded ? #0d3b26",
            "color: !root.sale ? root.ink : root.on-picture ? #7be3b0 : Theme.ok;",
            "property <color> grey: root.on-picture ? #b9c8c0 : Theme.text-dim;",
            "background: root.on-picture ? #ffffff24 : Theme.ok.with-alpha(0.14);",
            "color: root.on-picture ? #7be3b0 : Theme.ok; font-size",
        ];
        for words in said {
            assert!(LISTS.contains(words), "{words}");
        }
        let (ground, price) = (hex("0d3b26").0, hex("7be3b0").0);
        assert_reads("a sale's price", ground, price, 4.5);
        assert_reads("the usual price", ground, hex("b9c8c0").0, 4.5);
        assert_reads("how much is off", over(WHITE, ground, hex("ffffff24").1), price, 4.5);
        // On a phone the dots lie on the plain card.
        let dots = number(LISTS, "background: compact ? Theme.text.with-alpha", "i == root.at ? 1 : ", ")");
        let card = plain(shade.theme().get_surface());
        let ok = plain(shade.theme().get_ok());
        assert_reads("how much is off, on a card", over(ok, card, 0.14), ok, 4.5);
        assert_reads("a dot of the row on a phone", card, over(plain(shade.theme().get_text()), card, dots), 3.0);
    }
}

/// The banners among a TV's rows: each on a ground of its own colour, strongest at the left
/// while the remote is on it.
#[test]
fn a_tvs_banners_can_be_read_on_their_own_colours() {
    let [_, shade] = Shade::both();
    let theme = shade.theme();
    theme.set_far(true);
    let own = |name: &str| hex(between(BANNERS, &format!("<color> {name}: "), "#", ";")).0;
    let tones = [
        ("on sale", plain(theme.get_ok())),
        ("a new version", plain(theme.get_accent())),
        ("the chart", plain(theme.get_tv_gold())),
        ("news", plain(theme.get_tv_violet())),
        ("side by side", own("beside")),
        ("room", own("room")),
    ];
    let kept = number(BANNERS, "<color> from: ", "root.focused ? ", " :");
    let mark = number(BANNERS, "background: root.tone", ".with-alpha(", ")");
    let (theirs, theirs_on) = (
        number(BANNERS, "ground: i == 0", "Theme.bg.mix(root.tone, ", ")"),
        number(BANNERS, "ground-on: i == 0", "Theme.surface-2.mix(root.tone, ", ")"),
    );
    for (what, tone) in tones {
        // (`a.mix(b, share)` keeps that share of a.)
        let ground = over(plain(theme.get_surface()), tone, kept);
        assert_reads(&format!("{what}: its name"), ground, plain(theme.get_text()), 4.5);
        assert_reads(&format!("{what}: how it was made"), ground, plain(theme.get_text_dim()), 4.5);
        assert_reads(&format!("{what}: its mark"), over(tone, ground, mark), tone, 3.0);
    }
    // The app the person has, in the banner's colour, with a sale's green on it.
    for ground in [
        over(plain(theme.get_bg()), own("beside"), theirs),
        over(plain(theme.get_surface_2()), own("beside"), theirs_on),
    ] {
        for (what, words) in [("a fact", theme.get_text_dim()), ("a price", theme.get_ok())] {
            assert_reads(&format!("side by side: {what}"), ground, plain(words), 4.5);
        }
        assert_reads("side by side: “Installed”", ground, own("beside"), 4.5);
    }
    // White words on an app's own colour are no fainter than on the day's picks, which
    // the test above holds to it.
    let lightest = number(BANNERS, "from: CardLook.under-words", "root.focused ? ", " :");
    assert!(lightest >= 0.2, "{lightest}");
}

#[test]
fn the_word_for_what_an_app_was_made_for_reads_on_every_sources_colour() {
    for shade in Shade::both() {
        let strengths =
            between(LISTS, "// (No stronger than its word can be read on.", "with-alpha(root.on-picture ? ", ")");
        // (Between them is the one under somebody's own theme, where it is fainter.)
        let (on_picture, on_card) = (strengths.split(" : ").next().unwrap(), strengths.rsplit(" : ").next().unwrap());
        let (on_picture, on_card): (f64, f64) = (on_picture.parse().unwrap(), on_card.parse().unwrap());
        let theme = shade.theme();
        for hue in shade.hues() {
            for card in [theme.get_surface(), theme.get_surface_2()].map(plain) {
                // The label is the source's colour faintly, and this end of it stronger.
                let ground = over(hue, over(hue, card, 0.2), on_card);
                assert_reads(&format!("{}: “Mobile” on a card", shade.name), ground, plain(theme.get_text()), 4.5);
            }
            let ground = over(hue, hex("0b0d12").0, on_picture);
            assert_reads("“Mobile” on a picture", ground, WHITE, 4.5);
        }
    }
}

#[test]
fn initials_in_place_of_a_picture_read_on_every_made_up_colour() {
    let stop = number(WIDGETS, "tint.darker(", "tint.darker(", ")");
    for tint in tints() {
        assert_reads("an app's initials", darker(tint, stop), WHITE, 4.5);
    }
}

#[test]
fn a_sources_initials_read_on_its_own_colour() {
    let stop = number(WIDGETS, "tint.darker(", "tint.darker(", ")");
    let dark = number(PLUGINS, "Theme.dark ? SourceHues.of(plugin.hue)", ".darker(", ")");
    // (Said in one place, for a card and for the page it opens.)
    assert_eq!(PLUGINS.matches("SourceHues.of(").count(), 2);
    assert_eq!(PLUGINS.matches("tint: Letters.ground(").count(), 1);
    for shade in Shade::both() {
        for hue in shade.hues() {
            let tint = if shade.name == "dark" { darker(hue, dark) } else { hue };
            assert_reads(&format!("{}: a source's initials", shade.name), darker(tint, stop), WHITE, 4.5);
        }
    }
}

#[test]
fn the_makers_name_reads_on_a_white_and_on_a_black_picture() {
    let place = "linear-gradient(180deg, Theme.bg.with-alpha(0.10) 0%";
    let half = number(DETAILS, place, "words-on-art ? ", " ");
    let after = &DETAILS[DETAILS.find(place).unwrap()..];
    let low = number(after, " 50%", "words-on-art ? ", " ");
    // (The line stands about two thirds of the way down the art.)
    let strength = half + (low - half) * (0.678 - 0.5) / 0.3;
    for shade in Shade::both() {
        let theme = shade.theme();
        for art in [WHITE, BLACK] {
            let ground = over(plain(theme.get_bg()), art, strength);
            assert_reads(&format!("{}: the maker's name", shade.name), ground, plain(theme.get_text_dim()), 4.5);
        }
    }
}

#[test]
fn a_running_downloads_note_reads_where_the_bar_has_filled() {
    assert!(DETAILS.contains("root.progress >= 0 ? Theme.text : Theme.text-dim"));
    let filled = number(DETAILS, "if root.progress >= 0 : Rectangle", "Theme.accent.with-alpha(", ")");
    for shade in Shade::both() {
        let theme = shade.theme();
        for bar in [theme.get_surface(), theme.get_surface_2()].map(plain) {
            let ground = over(plain(theme.get_accent()), bar, filled);
            assert_reads(shade.name, ground, plain(theme.get_text()), 4.5);
        }
    }
}

/// Crumpet Fetch measures other people's themes against the colours no theme changes, and
/// has its own copy of them so that whoever makes one can check it at a terminal.
#[test]
fn themes_are_measured_against_the_colours_there_are() {
    for (shade, around) in Shade::both().iter().zip(crumpet_fetch::themes::AROUND) {
        let theme = shade.theme();
        let is = |what: &str, ours: slint::Color, copy: [u8; 3]| {
            assert_eq!(
                [ours.red(), ours.green(), ours.blue()],
                copy,
                "{}: {what}, in crumpet_fetch::themes",
                shade.name
            );
        };
        is("good", theme.get_ok(), around.good);
        is("careful", theme.get_warn(), around.careful);
        is("wrong", theme.get_bad(), around.wrong);
        is("the ring of focus", theme.get_focus(), around.focus);
        let hues: Vec<slint::Color> = theme.get_source_hues().iter().skip(1).collect();
        assert_eq!(hues.len(), around.sources.len());
        hues.into_iter().zip(around.sources).for_each(|(hue, copy)| is("a source", hue, copy));
    }
}

#[test]
fn what_lies_on_a_picture_or_a_video_stands_out() {
    // The arrows at a picture's edges, on a phone where they lie on it.
    let (ground, strength) =
        hex(between(OVERLAYS, "background: root.on-picture ?", ": #", ")").split(' ').next().unwrap());
    assert_reads("an arrow on a white picture", over(ground, WHITE, strength), WHITE, 3.0);
    // The part of a video that has played, on the rest of its line.
    let (played, _) = hex(between(OVERLAYS, "background: #86b1ff", "#", ";"));
    let rest = over(WHITE, over(BLACK, hex("0b0d12").0, 0.5), 0x38 as f64 / 255.0);
    assert_reads("the played part of a video", rest, played, 3.0);
}

#[test]
fn an_empty_place_of_the_pin_can_be_seen() {
    assert!(OVERLAYS.contains("filled ? Theme.accent : Theme.edge"), "the dots' outline");
    for shade in Shade::both() {
        let theme = shade.theme();
        assert_reads(shade.name, plain(theme.get_surface()), plain(theme.get_edge()), 3.0);
    }
}

/// Found by Crumpet OS's audience in two rounds: the button of a TV's first page only
/// turned white, and was not told from the other pale things of the picture behind it.
#[test]
fn a_ring_round_the_first_pages_button_is_seen_on_any_picture() {
    let button = between(TV, "// With the remote on it: what OK does.", "Rectangle {", "@tr(\"View\")");
    let wide = number(button, "if root.focused : Rectangle", "border-width: ", " * u");
    let off = number(button, "if root.focused : Rectangle", "x: -", " * u");
    // (As thick as a tile's own, and with a gap between it and the button it is round.)
    assert!(wide >= 2.0 && off >= wide + 2.0, "{wide} wide, {off} off its edge");
    assert!(button.contains("border-color: Theme.focus;"));
    let [_, dark] = Shade::both();
    let ring = plain(dark.theme().get_focus());
    // The picture is darkened there, by a fade or, where that is costly, evenly.
    let fade = hex(between(TV, "// The words are on the picture's darkened left", "90deg, #", " "));
    let even = hex(between(TV, "// The words are on the picture's darkened left", "background: #", ";"));
    for (over_it, strength) in [fade, even] {
        assert!(contrast(ring, over(over_it, WHITE, strength)) >= 3.0);
    }
}

/// In high contrast the first ring is lost against the accent, so whatever is filled with
/// it has a second one, drawn over its progress and not under it.
#[test]
fn what_is_filled_with_the_accent_shows_where_the_remote_is_in_high_contrast() {
    let part = |file: &'static str, name: &str| {
        let from = file.split(&format!("component {name} inherits")).nth(1);
        from.unwrap_or_else(|| panic!("no {name}")).split("\ncomponent ").next().unwrap()
    };
    let (progress, ring) = ("if root.progress >= 0 : Rectangle", ": SecondRing {");
    for (name, inside) in [("TvButton", part(TV, "TvButton")), ("MainBar", part(DETAILS, "MainBar"))] {
        let inside = inside.split("\nexport component ").next().unwrap();
        let at = |what: &str| inside.find(what).unwrap_or_else(|| panic!("{name} has no “{what}”"));
        assert!(at(ring) > at(progress), "{name}: the progress covers the ring");
    }
    assert!(TV.contains("if key-box.on && k.go : SecondRing {"), "the keyboard's Go");
}
