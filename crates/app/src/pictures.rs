//! App pictures: fetched off the interface's thread, decoded once, and painted onto
//! the tiles that are waiting for them.

use crate::{App, AppCard, AppWindow, Shell, Store, ICON_PNG};
use crumpet_fetch::library::InstalledApp;
use crumpet_fetch::model::{AppId, AppSummary, SourceKind};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};

thread_local! {
    /// How each of the day's picks is shown, by app id, once its pictures are fetched.
    /// `None` while they are being fetched.
    static PICK_LOOKS: RefCell<HashMap<String, Option<PickFound>>> = RefCell::new(HashMap::new());
    /// What the source of a pick says of it, where the pick's card knows only its name.
    static PICK_LISTED: RefCell<HashMap<String, AppSummary>> = RefCell::new(HashMap::new());
    /// What a big new version brings and a picture of it, by app id, once fetched.
    /// `None` while being fetched.
    static UPDATE_LOOKS: RefCell<HashMap<String, Option<(String, slint::Image)>>> = RefCell::new(HashMap::new());
    /// Decoded app pictures by owner. Images belong to the UI thread, so they live here
    /// rather than in `App`, which worker threads share.
    pub(crate) static PICTURES: RefCell<HashMap<String, Picture>> = RefCell::new(HashMap::new());
}

/// A picture as it is drawn in a tile, and where to find it again to draw it larger.
/// The larger ones are decoded only for what is shown large (the open app, the picks,
/// a banner): there are few of those, and hundreds of tiles.
#[derive(Clone)]
pub(crate) struct Picture {
    small: slint::Image,
    path: PathBuf,
    sizes: Sizes,
    /// How many pixels its shorter side was decoded at. A game's wide art is
    /// decoded at the size a tile draws it from the start (see [`first_edge`]).
    edge: u32,
    /// Whether that is as large as a tile draws it, or as large as the file is.
    whole: bool,
}

/// How many pixels across a picture is drawn, on this screen and in this layout: in a
/// tile; at the top of a page (and in a banner, a little smaller); and as a pick that
/// has no picture of its own, the largest anything draws. Each is decoded at its own
/// size because Slint draws a picture larger or smaller by blending the nearest few
/// pixels (Skia and FemtoVG alike, without mipmaps): a picture drawn at much less than
/// its size comes out grainy, and one drawn larger comes out soft.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Sizes {
    pub small: u32,
    pub top: u32,
    pub pick: u32,
    /// The shorter side of a game's wide art as a tile draws it, where a layout has
    /// tiles that are the art (a TV's); elsewhere the same as `small`.
    pub wide: u32,
    /// The shorter side of the same art at the top of a large card (`ArtCard`).
    pub card: u32,
    /// The same of the first of what is given away, which a phone draws across its page;
    /// elsewhere the same as `wide`.
    pub across: u32,
}

thread_local! {
    /// Pictures decoded larger than a tile's, by the same key as `PICTURES` and size.
    static LARGE: RefCell<HashMap<(String, u32), slint::Image>> = RefCell::new(HashMap::new());
    /// Larger pictures something on screen has asked for and that are not decoded
    /// yet: which file, and how large. Decoding is the slow part of showing a
    /// picture (a 616-pixel capsule shrunk with care takes a few milliseconds, a
    /// project's own logo can take fifty), and done as it was asked for it held up
    /// the very frame the person was waiting on: moving along a row of games on a
    /// TV stuttered. So what is asked for is noted here, the tile's own picture
    /// stands in, and the lot is decoded off the interface's thread (`decode_wanted`).
    static WANTED: RefCell<Vec<(String, PathBuf, u32)>> = const { RefCell::new(Vec::new()) };
    /// Those of them being decoded. (They are asked for again with every repaint until they
    /// are there, and one picture was decoded eight times over.)
    static DECODING: RefCell<HashSet<(String, u32)>> = RefCell::default();
    /// What starts that decoding, once whatever asked has finished asking; and
    /// whether it has been told to already.
    static DECODER: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    static DECODER_TOLD: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The sizes the pictures in `PICTURES` were decoded for.
    static DECODED_FOR: std::cell::Cell<Option<Sizes>> = const { std::cell::Cell::new(None) };
}

/// How many larger pictures are kept decoded. A TV's preview of the app pointed at
/// asks for one for every app the person passes, each a megabyte or more on a
/// sharp screen: the ones not asked for longest make way. What is on screen is asked
/// for again at every repaint, so it is never among them.
const LARGE_KEPT: usize = 128;

/// The stores that say where an app's picture is only when asked for it.
const ART_FROM: [SourceKind; 4] = [SourceKind::Steam, SourceKind::Gog, SourceKind::OpenStore, SourceKind::Launchers];

thread_local! {
    /// The larger pictures kept, least recently asked for first.
    static LARGE_ORDER: RefCell<std::collections::VecDeque<(String, u32)>> = const { RefCell::new(std::collections::VecDeque::new()) };
}

/// A larger picture was asked for again: it is the last to go.
fn touch_large(at: &(String, u32)) {
    LARGE_ORDER.with(|order| {
        let mut order = order.borrow_mut();
        if order.back() != Some(at) {
            if let Some(index) = order.iter().position(|kept| kept == at) {
                order.remove(index);
            }
            order.push_back(at.clone());
        }
    });
}

/// Keep a larger picture, and let the ones asked for longest ago go past [`LARGE_KEPT`].
fn keep_large(at: (String, u32), image: slint::Image) {
    LARGE.with(|large| {
        let mut large = large.borrow_mut();
        large.insert(at.clone(), image);
        touch_large(&at);
        LARGE_ORDER.with(|order| {
            let mut order = order.borrow_mut();
            while order.len() > LARGE_KEPT {
                if let Some(oldest) = order.pop_front() {
                    large.remove(&oldest);
                }
            }
        });
    });
}

/// How many games' art is kept decoded at a tile's size at once. Each is some
/// hundreds of kilobytes (402 KB on a 1080p TV, 870 KB at most), and a home page
/// that goes on and on can pass thousands: past this many, the ones not on or near
/// the screen for longest are kept at an icon's size again ([`trim_wide`]), and
/// decoded afresh if the person comes back to them.
const WIDE_KEPT: usize = 320;

thread_local! {
    /// When each picture was last asked for or arrived, by a count that only grows.
    static USED: RefCell<HashMap<String, u64>> = RefCell::new(HashMap::new());
    static USED_NOW: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

fn used(key: &str) {
    let now = USED_NOW.with(|now| {
        now.set(now.get() + 1);
        now.get()
    });
    USED.with(|used| {
        used.borrow_mut().insert(key.to_string(), now);
    });
}

/// Past [`WIDE_KEPT`] pieces of wide art at a tile's size, shrink the ones longest
/// unused to an icon's size. Cheap (a few hundred pixels across, made smaller), so
/// done where it is noticed, on the interface's thread.
fn trim_wide() {
    PICTURES.with(|pictures| {
        let mut pictures = pictures.borrow_mut();
        let mut large: Vec<(u64, String)> = pictures
            .iter()
            .filter(|(_, picture)| picture.edge > picture.sizes.small)
            .map(|(key, _)| (USED.with(|used| used.borrow().get(key).copied().unwrap_or(0)), key.clone()))
            .collect();
        if large.len() <= WIDE_KEPT {
            return;
        }
        large.sort();
        let spare = large.len() - WIDE_KEPT;
        for (_, key) in large.into_iter().take(spare) {
            let Some(picture) = pictures.get_mut(&key) else { continue };
            let Some(pixels) = picture.small.to_rgba8() else { continue };
            let (width, height) = (pixels.width(), pixels.height());
            let shorter = width.min(height).max(1) as f32;
            let edge = picture.sizes.small;
            let (w, h) = (
                ((width as f32 * edge as f32 / shorter).round() as u32).max(1),
                ((height as f32 * edge as f32 / shorter).round() as u32).max(1),
            );
            let Some(whole) = image::RgbaImage::from_raw(width, height, pixels.as_bytes().to_vec()) else { continue };
            let sized = image::imageops::resize(&whole, w, h, image::imageops::FilterType::Triangle);
            picture.small = slint::Image::from_rgba8(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
                sized.as_raw(),
                w,
                h,
            ));
            picture.edge = edge;
            picture.whole = false;
        }
    });
}

/// How many of these apps' pictures are, right now, drawn from fewer pixels than a
/// tile shows them at: a game's art standing in at an icon's size while its
/// tile-size copy is decoded, or shrunk again since ([`trim_wide`]). For a
/// scripted run's report: it should be none once a page has settled.
pub(crate) fn soft_count(ids: &[String]) -> usize {
    ids.iter()
        .filter(|id| {
            let Some(id) = AppId::parse(id) else { return false };
            let key = crumpet_fetch::icons::app_key(&id);
            PICTURES.with(|pictures| {
                pictures.borrow().get(&key).is_some_and(|picture| {
                    let size = picture.small.size();
                    let wide = is_wide(size.width, size.height) || !picture.whole;
                    let file_short = image::image_dimensions(&picture.path).map(|(w, h)| w.min(h)).unwrap_or(0);
                    let wanted = picture.sizes.wide.min(file_short);
                    wide && picture.sizes.wide > picture.sizes.small
                        && picture.edge < wanted
                        && !LARGE.with(|large| large.borrow().contains_key(&(key.clone(), wanted)))
                })
            })
        })
        .count()
}

/// Say what decodes the larger pictures asked for (see `WANTED`). `None` for a run
/// that has no second thread to do it on (a test): there they are decoded as asked.
pub(crate) fn decode_with(decoder: Option<Box<dyn Fn()>>) {
    DECODER.with(|kept| *kept.borrow_mut() = decoder);
}

thread_local! {
    /// The colour each icon was found to have, by app id and the picture's width (a
    /// larger copy of the same picture is not measured again). `None`: no colour of
    /// its own.
    static ICON_TINTS: RefCell<HashMap<(String, u32), Option<slint::Color>>> = RefCell::new(HashMap::new());
}

/// The colour an icon is known by, for a banner behind it: the hue most of its
/// coloured pixels share, averaged over those pixels. Black, white, grey and
/// see-through pixels do not count; an icon with little else has no colour of its
/// own. Kept to the brightness the made-up tints have, so a banner darkened from it
/// stays dark enough for white words and never turns to black.
pub(crate) fn icon_colour(pixels: &[slint::Rgba8Pixel]) -> Option<slint::Color> {
    const BINS: usize = 24;
    let mut weight = [0f32; BINS];
    let mut sums = [[0f32; 3]; BINS];
    let mut opaque = 0usize;
    // (A large picture is sampled: a few thousand pixels say as much as all.)
    let step = (pixels.len() / 4096).max(1);
    for pixel in pixels.iter().step_by(step) {
        if pixel.a < 200 {
            continue;
        }
        opaque += 1;
        let (r, g, b) = (pixel.r as f32 / 255.0, pixel.g as f32 / 255.0, pixel.b as f32 / 255.0);
        let (high, low) = (r.max(g).max(b), r.min(g).min(b));
        let saturation = if high > 0.0 { (high - low) / high } else { 0.0 };
        if saturation < 0.25 || high < 0.2 {
            continue;
        }
        let hue = hue_of_rgb(r, g, b, high, low);
        let bin = ((hue / 360.0) * BINS as f32) as usize % BINS;
        let w = saturation * high;
        weight[bin] += w;
        sums[bin][0] += r * w;
        sums[bin][1] += g * w;
        sums[bin][2] += b * w;
    }
    let total: f32 = weight.iter().sum();
    // Less than a tenth of the icon in colour: a black-and-white icon with a dot.
    if opaque == 0 || total < opaque as f32 * 0.1 * 0.5 {
        return None;
    }
    // The heaviest hue, with its neighbours: a gradient across two bins is one colour.
    let best = (0..BINS).max_by(|a, b| {
        let around = |i: usize| weight[(i + BINS - 1) % BINS] + weight[i] * 2.0 + weight[(i + 1) % BINS];
        around(*a).total_cmp(&around(*b))
    })?;
    let mut sum = [0f32; 3];
    let mut w = 0f32;
    for i in [(best + BINS - 1) % BINS, best, (best + 1) % BINS] {
        w += weight[i];
        (0..3).for_each(|c| sum[c] += sums[i][c]);
    }
    let (r, g, b) = (sum[0] / w, sum[1] / w, sum[2] / w);
    // As bright and as strong as the made-up tints, whatever the icon's own shade.
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let hue = hue_of_rgb(r, g, b, high, low);
    let saturation = ((high - low) / high).clamp(0.35, 0.8);
    let mut value = high.clamp(0.6, 0.85);
    // Deeper still where white words over the banner (darkened from it, as a banner
    // is) would be hard to read: a yellow icon's banner is a deep gold.
    while value > 0.4 && !white_reads_on(rgb_of_hsv(hue, saturation, value / BANNER_SHADE)) {
        value -= 0.02;
    }
    let (r, g, b) = rgb_of_hsv(hue, saturation, value);
    Some(slint::Color::from_rgb_u8((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8))
}

/// How much a banner darkens its colour where its words are (`darker(55%)`, which
/// divides the brightness by 1.55).
const BANNER_SHADE: f32 = 1.55;

/// Whether white words can be read on this colour (WCAG's 4.5 to 1).
fn white_reads_on((r, g, b): (f32, f32, f32)) -> bool {
    let linear = |c: f32| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let luminance = 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
    1.05 / (luminance + 0.05) >= 4.5
}

fn hue_of_rgb(r: f32, g: f32, b: f32, high: f32, low: f32) -> f32 {
    let span = high - low;
    if span <= 0.0 {
        return 0.0;
    }
    let hue = if high == r {
        60.0 * ((g - b) / span)
    } else if high == g {
        60.0 * ((b - r) / span + 2.0)
    } else {
        60.0 * ((r - g) / span + 4.0)
    };
    (hue + 360.0) % 360.0
}

fn rgb_of_hsv(hue: f32, saturation: f32, value: f32) -> (f32, f32, f32) {
    let chroma = value * saturation;
    let x = chroma * (1.0 - ((hue / 60.0) % 2.0 - 1.0).abs());
    let (r, g, b) = match (hue / 60.0) as u32 {
        0 => (chroma, x, 0.0),
        1 => (x, chroma, 0.0),
        2 => (0.0, chroma, x),
        3 => (0.0, x, chroma),
        4 => (x, 0.0, chroma),
        _ => (chroma, 0.0, x),
    };
    let m = value - chroma;
    (r + m, g + m, b + m)
}

/// `card` with its icon's colour as its tint, where the icon is known and has one.
pub(crate) fn tinted(card: AppCard) -> AppCard {
    let width = card.icon.size().width;
    if width == 0 || card.adult {
        return card;
    }
    let key = (card.id.to_string(), width);
    let found = ICON_TINTS.with(|kept| kept.borrow().get(&key).copied());
    let colour = match found {
        Some(colour) => colour,
        None => {
            let colour = card.icon.to_rgba8().and_then(|buffer| icon_colour(buffer.as_slice()));
            ICON_TINTS.with(|kept| kept.borrow_mut().insert(key, colour));
            colour
        }
    };
    match colour {
        Some(tint) if card.tint != tint || !card.tinted => AppCard { tint, tinted: true, ..card },
        Some(_) => card,
        // An icon of no colour: the banner takes its source's.
        None if card.tinted => AppCard { tinted: false, ..card },
        None => card,
    }
}

pub(crate) fn picture_sizes(ui: &AppWindow) -> Sizes {
    let window = ui.window();
    let scale = window.scale_factor().max(1.0);
    let (small, top, pick, wide, card) = match ui.global::<Store>().get_shell() {
        // The TV layout is drawn in 540ths of the screen's height. A tile there is
        // about 120 of them high, and a game's art fills it.
        Shell::Tv => {
            let unit = window.size().height as f32 / 540.0;
            (32.0 * unit, 60.0 * unit, 150.0 * unit, 120.0 * unit, 126.0 * unit)
        }
        Shell::Mobile => (48.0 * scale, 64.0 * scale, 96.0 * scale, 48.0 * scale, 172.0 * scale),
        // A desk's tile is about 180 high, and a game's art fills it (`AppTile`).
        _ => (44.0 * scale, 88.0 * scale, 132.0 * scale, 180.0 * scale, 200.0 * scale),
    };
    // The first of what is given away: a phone draws it from side to side of its page.
    let across = if ui.global::<Store>().get_shell() == Shell::Mobile { 210.0 * scale } else { wide };
    let edge = |size: f32, most: u32| (size.round() as u32).clamp(24, most);
    Sizes {
        small: edge(small, 256),
        top: edge(top, 512),
        pick: edge(pick, 1024),
        wide: edge(wide, 512),
        card: edge(card, 512),
        across: edge(across, 640),
    }
}

/// The largest picture decoded at all, across. A larger one is shrunk first: sources
/// now give pictures up to 616 across, and a project's own logo can be any size.
const LARGEST: u32 = 4096;

/// The most pixels a picture may have, however they lie: read, four bytes are kept for
/// each (eight, in some files), and a small file can hold very many of them. A 4K
/// screenshot has half as many.
const MOST_PIXELS: u64 = 4096 * 4096;

/// From this many pixels on, pictures are read one at a time: a dozen are read at once
/// otherwise, and a phone closes an app that takes that much memory together.
const LARGE_PICTURE: u64 = 1920 * 1080;

/// Read a picture's file, refused before it costs memory where it is absurdly large.
pub(crate) fn read_picture(path: &std::path::Path) -> Option<image::DynamicImage> {
    static ONE_LARGE: Mutex<()> = Mutex::new(());
    let (width, height) = image::image_dimensions(path).ok()?;
    let pixels = u64::from(width) * u64::from(height);
    if pixels == 0 || pixels > MOST_PIXELS {
        return None;
    }
    let _alone = (pixels > LARGE_PICTURE).then(|| ONE_LARGE.lock().unwrap_or_else(|e| e.into_inner()));
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MOST_PIXELS * 10);
    reader.limits(limits);
    reader.decode().ok()
}

/// How long a picture the network would not bring is left before it is asked for
/// again, by how many times it has failed: soon at first (a device just woken has no
/// Wi-Fi yet), then less often.
fn picture_again_after(failed: u8) -> std::time::Duration {
    std::time::Duration::from_secs(match failed {
        0 | 1 => 10,
        2 => 60,
        _ => 600,
    })
}

thread_local! {
    /// Looks at the pictures again when the next one that failed is due.
    static PICTURES_AGAIN: slint::Timer = slint::Timer::default();
}

/// Decode a cached picture at `edge` pixels across, as it is drawn. The drawing code
/// scales a picture by picking pixels, which leaves a 128-pixel icon shown at 44 jagged;
/// scaled here, with care, it is drawn as it is. Absurd sizes are refused before they
/// are decoded: they would only cost memory. Pixels only, so that any thread can do
/// it: a picture as Slint holds one belongs to the interface's thread.
pub(crate) fn decode_pixels(path: &std::path::Path, edge: u32) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let (width, height) = image::image_dimensions(path).ok()?;
    if width == 0 || height == 0 || width > LARGEST || height > LARGEST {
        return None;
    }
    let decoded = read_picture(path)?.into_rgba8();
    let (width, height) = decoded.dimensions();
    // The shorter side fills the square it is shown in; the rest is cropped there.
    // (Wide art, a game's, keeps its shape: where it is drawn wide, all of it shows.)
    // Never enlarged: a picture of 128 across asked for at 256 was only made a blur
    // of, twice over (here, and then by whoever drew it). It is handed on at its own
    // size, and whoever draws it sets it on a plate (see `AppIcon`).
    let shorter = width.min(height) as f32;
    let edge = (edge as f32).min(shorter).round().max(1.0) as u32;
    let (w, h) = (
        ((width as f32 * edge as f32 / shorter).round() as u32).max(1),
        ((height as f32 * edge as f32 / shorter).round() as u32).max(1),
    );
    let sized = if (w, h) == (width, height) {
        decoded
    } else {
        let filter =
            if w < width { image::imageops::FilterType::Lanczos3 } else { image::imageops::FilterType::CatmullRom };
        image::imageops::resize(&decoded, w, h, filter)
    };
    Some(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(sized.as_raw(), w, h))
}

/// The option that has Crumpet Market draw one SVG and close (see `draw_svg`).
#[cfg(target_os = "linux")]
pub const DRAW_SVG: &str = "--draw-svg";

/// An SVG icon as a PNG, drawn by another copy of this program that may work on it for
/// two seconds: a file of 1 KB can ask for minutes of drawing (blurs on blurs, one
/// shape repeated ten thousand times), and a thread cannot be stopped.
#[cfg(target_os = "linux")]
pub(crate) fn draw_svg(svg: &[u8]) -> Option<Vec<u8>> {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let mut other = Command::new(std::env::current_exe().ok()?)
        .arg(DRAW_SVG)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    // (It reads all of it before it says anything: neither waits for the other.)
    let given = other.stdin.take().is_some_and(|mut stdin| stdin.write_all(svg).is_ok());
    let said = other.wait_with_output().ok()?;
    (given && said.status.success() && !said.stdout.is_empty()).then_some(said.stdout)
}

/// That other copy: the SVG comes in, the PNG goes out. The system ends it when it has
/// worked for two seconds, and gives it no more than 1 GB of memory.
#[cfg(target_os = "linux")]
pub fn draw_svg_for_another() -> std::process::ExitCode {
    use std::io::{Read, Write};
    for (what, most) in [(libc::RLIMIT_CPU, 2), (libc::RLIMIT_AS, 1 << 30)] {
        let limit = libc::rlimit { rlim_cur: most, rlim_max: most };
        // SAFETY: a plain call that reads `limit`.
        if unsafe { libc::setrlimit(what, &limit) } != 0 {
            return std::process::ExitCode::FAILURE;
        }
    }
    let mut svg = Vec::new();
    let drawn = std::io::stdin().take(8 << 20).read_to_end(&mut svg).ok().and_then(|_| svg_as_png(&svg));
    match drawn.map(|png| std::io::stdout().write_all(&png)) {
        Some(Ok(())) => std::process::ExitCode::SUCCESS,
        _ => std::process::ExitCode::FAILURE,
    }
}

/// An SVG as a PNG of 256 pixels across. It comes from whoever published the app:
/// nothing outside itself is read for it (no file of this device, no address), and one
/// the drawing code falls over is no picture.
#[cfg(target_os = "linux")]
fn svg_as_png(svg: &[u8]) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    const ACROSS: f32 = 256.0;
    let draw = || {
        let mut options = usvg::Options::default();
        options.image_href_resolver.resolve_string = Box::new(|_, _| None);
        let tree = usvg::Tree::from_data(svg, &options).ok()?;
        let (width, height) = (tree.size().width(), tree.size().height());
        let scale = ACROSS / width.max(height);
        let mut drawn = tiny_skia::Pixmap::new(ACROSS as u32, ACROSS as u32)?;
        // In the middle, where it is not square.
        let at = tiny_skia::Transform::from_scale(scale, scale)
            .post_translate((ACROSS - width * scale) / 2.0, (ACROSS - height * scale) / 2.0);
        resvg::render(&tree, at, &mut drawn.as_mut());
        // One of which nothing is left (all of it was read from elsewhere) shows nothing.
        drawn.data().iter().any(|byte| *byte != 0).then(|| drawn.encode_png().ok()).flatten()
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(draw)).ok().flatten()
}

/// Is the picture at `path` a project's social preview (see
/// `crumpet_fetch::icons::social_preview`), as the note kept beside it says where
/// it came from?
fn social_preview(path: &std::path::Path) -> bool {
    std::fs::read_to_string(path.with_extension("from"))
        .is_ok_and(|from| from.starts_with("https://repository-images.githubusercontent.com/"))
}

/// A social preview (1280x640, made to be shown beside a link) is the first of a
/// project's screenshots. What of it is see-through is set on a plate:
/// light where what is drawn is dark (made for GitHub's white page), dark where it
/// is light, so that its lettering never vanishes into the screen behind it.
fn on_plate(picture: image::RgbaImage) -> image::RgbaImage {
    on_plate_from(picture, 128)
}

/// The same, on the light plate unless what is drawn is lighter than `light` (0 to 255).
pub(crate) fn on_plate_from(picture: image::RgbaImage, light: u64) -> image::RgbaImage {
    let mut picture = picture;
    let (mut sum, mut weight) = (0u64, 0u64);
    for p in picture.pixels() {
        let a = p[3] as u64;
        sum += a * (p[0] as u64 * 3 + p[1] as u64 * 6 + p[2] as u64) / 10;
        weight += a;
    }
    if weight == picture.pixels().len() as u64 * 255 {
        return picture;
    }
    let dark = weight > 0 && sum / weight < light;
    let plate: [u32; 3] = if dark { [0xee, 0xf0, 0xf3] } else { [0x1b, 0x1f, 0x27] };
    for p in picture.pixels_mut() {
        let a = p[3] as u32;
        for c in 0..3 {
            p[c] = ((p[c] as u32 * a + plate[c] * (255 - a)) / 255) as u8;
        }
        p[3] = 255;
    }
    picture
}

/// Is a picture of this shape a game's wide art (a store's capsule), which a TV's
/// tile shows whole, and not an icon?
fn is_wide(width: u32, height: u32) -> bool {
    height > 0 && width as f32 > height as f32 * 1.3
}

/// How large a picture is decoded the first time, by its shorter side: an icon at a
/// tile's icon size; a game's wide art at the size a tile draws it, though never
/// larger than the file is. (It used to be decoded at an icon's size like the rest
/// and stretched three and a half times across its tile until a larger copy had
/// been decoded: every game's tile came up as a blur first, and on a slow machine
/// stayed one for seconds.) Second: whether that is all a tile will ever need.
pub(crate) fn first_edge(path: &std::path::Path, sizes: Sizes) -> (u32, bool) {
    match image::image_dimensions(path) {
        Ok((width, height)) if is_wide(width, height) && sizes.wide > sizes.small => {
            let most = width.min(height);
            (sizes.wide.min(most).max(sizes.small.min(most)), true)
        }
        _ => (sizes.small, true),
    }
}

/// Decode a cached picture at a tile's size, remembering where it is for the larger ones.
pub(crate) fn decode_picture(path: &std::path::Path, sizes: Sizes) -> Option<Picture> {
    let (edge, whole) = first_edge(path, sizes);
    let pixels = decode_pixels(path, edge)?;
    Some(Picture { small: slint::Image::from_rgba8(pixels), path: path.to_path_buf(), sizes, edge, whole })
}

/// The same from pixels decoded elsewhere (see `decode_pixels`).
pub(crate) fn picture_of(
    pixels: slint::SharedPixelBuffer<slint::Rgba8Pixel>,
    path: &std::path::Path,
    sizes: Sizes,
) -> Picture {
    let (edge, whole) = first_edge(path, sizes);
    // (As it was in fact decoded: the file may have been replaced since.)
    let edge = edge.min(pixels.width().min(pixels.height()).max(1));
    Picture { small: slint::Image::from_rgba8(pixels), path: path.to_path_buf(), sizes, edge, whole }
}

/// Decode a cached screenshot, scaled down to what a page can use. Tiny images are
/// not screenshots, and absurd ones are refused before they cost memory.
pub(crate) fn decode_screenshot(path: &std::path::Path) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    decode_shot(path, (1920, 1080))
}

/// The most a pick's picture is drawn at on a desk's banner (300 high), on a screen of twice
/// the usual sharpness.
const DESK_SHOT: (u32, u32) = (1066, 600);

/// The same, no larger than `most`.
pub(crate) fn decode_shot(
    path: &std::path::Path,
    most: (u32, u32),
) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let (width, height) = image::image_dimensions(path).ok()?;
    if width < 200 || height < 120 || width > 8000 || height > 8000 {
        return None;
    }
    let decoded = read_picture(path)?;
    let decoded = match social_preview(path) {
        true => image::DynamicImage::ImageRgba8(on_plate(decoded.into_rgba8())),
        false => decoded,
    };
    // Shrink what is larger than a screen can show; never enlarge. Kept at up to a
    // full 1080p screen, so a picture opened large is sharp and not stretched.
    let decoded = if width > most.0 || height > most.1 {
        decoded.resize(most.0, most.1, image::imageops::FilterType::Triangle)
    } else {
        decoded
    }
    .into_rgba8();
    let (width, height) = decoded.dimensions();
    Some(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(decoded.as_raw(), width, height))
}

/// Which of a picture's sizes is wanted (see `Sizes`).
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Drawn {
    Tile,
    Top,
    Pick,
    /// A game's wide art filling a tile.
    Wide,
    /// The same at the top of a large card.
    Card,
    /// A game's wide art as the first of what is given away.
    Across,
}

thread_local! {
    /// The picture an app without one of its own shows: another source's of the same
    /// software, by its key (see `load_pictures`).
    static BORROWED: std::cell::RefCell<HashMap<String, String>> = Default::default();
}

/// The app's own logo when one is known, else its owner's picture, at the size of a tile.
pub(crate) fn picture_for(id: &str) -> slint::Image {
    picture_at(id, Drawn::Tile)
}

/// The same, at the size it has at the top of a page.
pub(crate) fn large_picture_for(id: &str) -> slint::Image {
    picture_at(id, Drawn::Top)
}

pub(crate) fn picture_at(id: &str, drawn: Drawn) -> slint::Image {
    let Some(id) = AppId::parse(id) else { return slint::Image::default() };
    let own = crumpet_fetch::icons::app_key(&id);
    // The store's own picture is the one it carries, wherever it is shown: not its
    // owner's picture from GitHub, nor a logo that happens to arrive later.
    // (Under either name its repository goes by: see `updates::is_own`.)
    let named = id.to_string();
    if let Some(picture) = OWN_PICTURE.with(|kept| {
        kept.borrow().as_ref().filter(|(store, _)| crate::updates::is_own(Some(store), &named)).map(|(_, p)| p.clone())
    }) {
        return picture;
    }
    let found = PICTURES.with(|p| {
        let pictures = p.borrow();
        pictures
            .get_key_value(&own)
            // The same software from another source: Kodi's page from its makers'
            // website has no picture of its own, and Flathub's is Kodi's.
            .or_else(|| {
                BORROWED.with(|borrowed| borrowed.borrow().get(&own).and_then(|other| pictures.get_key_value(other)))
            })
            .or_else(|| crumpet_fetch::icons::icon_key(&id).and_then(|owner| pictures.get_key_value(&owner)))
            .map(|(key, picture)| (key.clone(), picture.clone()))
    });
    let Some((key, picture)) = found else { return slint::Image::default() };
    at_size(key, picture, drawn)
}

/// A kept picture at the size it is drawn at: decoded again, larger, where it was
/// first decoded smaller (or made smaller since, to save memory).
fn at_size(key: String, picture: Picture, drawn: Drawn) -> slint::Image {
    used(&key);
    let edge = match drawn {
        Drawn::Tile => return picture.small,
        Drawn::Top => picture.sizes.top,
        Drawn::Pick => picture.sizes.pick,
        Drawn::Wide => picture.sizes.wide,
        Drawn::Card => picture.sizes.card,
        Drawn::Across => picture.sizes.across,
    };
    // No larger than it was decoded at the first time: that one.
    if edge <= picture.edge {
        return picture.small;
    }
    // Nor larger than the file itself: a second decode would only be the same
    // pixels stretched here, not there.
    let file_short = image::image_dimensions(&picture.path).map(|(w, h)| w.min(h)).unwrap_or(u32::MAX);
    if picture.edge >= file_short {
        return picture.small;
    }
    let edge = edge.min(file_short);
    let at = (key, edge);
    if let Some(image) = LARGE.with(|kept| kept.borrow().get(&at).cloned()) {
        touch_large(&at);
        return image;
    }
    if DECODER.with(|decoder| decoder.borrow().is_none()) {
        // A file gone from the cache since leaves the tile's picture, drawn larger.
        let image = decode_pixels(&picture.path, edge).map(slint::Image::from_rgba8).unwrap_or(picture.small);
        keep_large(at, image.clone());
        return image;
    }
    if DECODING.with(|decoding| decoding.borrow().contains(&at)) {
        return picture.small;
    }
    // Decoded elsewhere, and painted when it is: the tile's stands in until then.
    WANTED.with(|wanted| {
        let mut wanted = wanted.borrow_mut();
        if !wanted.iter().any(|(key, _, edge)| (key, *edge) == (&at.0, at.1)) {
            wanted.push((at.0, picture.path.clone(), edge));
        }
    });
    if !DECODER_TOLD.replace(true) {
        slint::Timer::single_shot(std::time::Duration::ZERO, || {
            DECODER_TOLD.set(false);
            DECODER.with(|decoder| {
                if let Some(decode) = decoder.borrow().as_ref() {
                    decode();
                }
            });
        });
    }
    picture.small
}

/// What a layout draws larger than a tile (a TV's preview of the app pointed at,
/// what is on sale, a review's app): the app's picture at that size, or the tile's
/// own, `given`, until that is decoded (and for what has no picture at all).
pub(crate) fn picture_drawn(id: &str, given: slint::Image, size: i32) -> slint::Image {
    // Something for adults keeps its logo covered, as its tile does.
    if given.size().width == 0 {
        return given;
    }
    if id == crate::cards::SYSTEM_CARD {
        return crate::system_face::logo_drawn(given, size);
    }
    let found = picture_at(
        id,
        match size {
            4 => Drawn::Card,
            5 => Drawn::Across,
            3 => Drawn::Wide,
            2 => Drawn::Pick,
            _ => Drawn::Top,
        },
    );
    if found.size().width > 0 {
        found
    } else {
        given
    }
}

/// Forget the larger pictures decoded earlier, when their key gets a new picture.
pub(crate) fn forget_large(key: &str) {
    LARGE.with(|kept| kept.borrow_mut().retain(|(kept, _), _| kept != key));
    // (Nor is what is being decoded now the new one.)
    DECODING.with(|decoding| decoding.borrow_mut().retain(|(kept, _)| kept != key));
}

/// A website's picture. Its own, as the site offers it; but many sites offer only a
/// tiny one (Spotify's is 32 pixels across), so where the service has a program of
/// its own on Flathub, with a full-size icon published there, that one is used.
pub(crate) fn site_picture(
    http: &dyn crumpet_fetch::http::Http,
    dir: &std::path::Path,
    key: &str,
    id: &AppId,
) -> crumpet_fetch::Result<Option<PathBuf>> {
    let own = crumpet_fetch::icons::fetch_site(http, dir, key, &id.key);
    let small = |path: &PathBuf| image::image_dimensions(path).is_ok_and(|(width, _)| width < 96);
    if !matches!(&own, Ok(Some(path)) if !small(path)) {
        let families = crumpet_fetch::related::families();
        let programs_icon = crumpet_fetch::related::family_of(families, &id.to_string())
            .and_then(|family| {
                family
                    .members
                    .iter()
                    .find(|m| m.official && m.id.starts_with("flathub:"))
                    .and_then(|m| AppId::parse(&m.id))
            })
            .and_then(|program| crumpet_fetch::icons::own_logo_url(&program));
        if let Some(url) = programs_icon {
            let borrowed = format!("{key}-large");
            if let Ok(Some(path)) = crumpet_fetch::icons::fetch_picture(http, dir, &borrowed, &url, 2 * 1024 * 1024) {
                return Ok(Some(path));
            }
        }
    }
    own
}

/// A code for a phone's camera, as a picture: one dot per square with a clear margin
/// around it, to be drawn large without smoothing.
pub(crate) fn code_image(text: &str) -> slint::Image {
    let Some(code) = crumpet_fetch_accounts::steam_qr::code(text) else { return slint::Image::default() };
    const MARGIN: usize = 2;
    let side = code.size + 2 * MARGIN;
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(side as u32, side as u32);
    for (at, pixel) in pixels.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (at % side, at / side);
        let inside = (MARGIN..MARGIN + code.size).contains(&x) && (MARGIN..MARGIN + code.size).contains(&y);
        let dark = inside && code.dark[(y - MARGIN) * code.size + (x - MARGIN)];
        let shade = if dark { 0 } else { 255 };
        *pixel = slint::Rgba8Pixel { r: shade, g: shade, b: shade, a: 255 };
    }
    slint::Image::from_rgba8(pixels)
}

thread_local! {
    /// The store's own picture, decoded once, with the app it is the picture of.
    pub(crate) static OWN_PICTURE: RefCell<Option<(AppId, slint::Image)>> = const { RefCell::new(None) };
}

/// The store's own picture, for wherever the store itself is shown.
pub(crate) fn own_icon() -> slint::Image {
    if let Some(picture) = OWN_PICTURE.with(|kept| kept.borrow().as_ref().map(|(_, picture)| picture.clone())) {
        return picture;
    }
    let Ok(picture) = image::load_from_memory(ICON_PNG) else { return slint::Image::default() };
    let picture = picture.thumbnail(128, 128).to_rgba8();
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        picture.as_raw(),
        picture.width(),
        picture.height(),
    );
    slint::Image::from_rgba8(buffer)
}

pub(crate) const SITE_ICON: &str = "site:";

/// Stands for "ask the project itself for its logo" (a GitHub project's README).
pub(crate) const PROJECT_LOGO: &str = "project:";
/// The same for a maker's website Crumpet Market lists (debian.org): its picture is
/// that site's own.
pub(crate) const MAKER_SITE: &str = "maker:"; // (not shown)

/// Whether a source draws its things as wide art, and not as an icon.
fn has_wide_art(source: SourceKind) -> bool {
    matches!(
        source,
        SourceKind::Steam
            | SourceKind::Gog
            | SourceKind::Epic
            | SourceKind::Amazon
            | SourceKind::Launchers
            | SourceKind::XboxCloud
    )
}

/// A picture of an app at work, for the large card of one that has only an icon: the
/// first there is of its source's screenshots, or a GitHub project's own social preview,
/// else its README's. No larger than a card draws it (`edge`). Runs off the
/// interface's thread.
fn card_picture(app: &App, id: &AppId, edge: u32) -> Option<slint::SharedPixelBuffer<slint::Rgba8Pixel>> {
    let catalog = app.catalog();
    let http = catalog.http();
    let dir = app.dirs.cache.join("screenshots");
    let github = id.source == SourceKind::GitHub;
    let preview = github.then(|| {
        let icons = app.dirs.cache.join("icons");
        crumpet_fetch::icons::fetch_wide_picture(http.as_ref(), &icons, &crumpet_fetch::icons::app_key(id), id)
    });
    // (Asked for only where the one before it has nothing: each is a question to the source.)
    let shot = preview.flatten().and_then(|path| decode_screenshot(&path)).or_else(|| {
        let mut urls = of_app(app, &catalog, id);
        if urls.is_empty() && github {
            urls = crumpet_fetch::screenshots::from_readme(&catalog.about(id).ok().flatten()?, id);
        }
        // (The first few: where none of those is a picture, no more are fetched to see.)
        urls.iter()
            .take(3)
            .filter_map(|url| crumpet_fetch::screenshots::fetch(http.as_ref(), &dir, url).ok().flatten())
            .find_map(|path| decode_screenshot(&path))
    })?;
    let whole = image::RgbaImage::from_raw(shot.width(), shot.height(), shot.as_bytes().to_vec())?;
    let (width, height) = card_shape(shot.width(), shot.height(), edge);
    if (width, height) == whole.dimensions() {
        return Some(shot);
    }
    let small = image::imageops::resize(&whole, width, height, image::imageops::FilterType::Lanczos3);
    Some(slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(small.as_raw(), width, height))
}

/// How large a screenshot is kept for a large card whose art is `edge` high: enough to
/// fill it, or, of one that stands upright, to be shown whole in it. Never enlarged.
fn card_shape(width: u32, height: u32, edge: u32) -> (u32, u32) {
    let (w, h, edge) = (width as f32, height as f32, edge as f32);
    // (The two shapes of `CardArt` and `ArtCard`.)
    let upright = w < h * 1.2;
    let scale = if upright { edge / h } else { (edge / h).max(edge * 1.745 / w) }.min(1.0);
    (((w * scale).round() as u32).max(1), ((h * scale).round() as u32).max(1))
}

/// The pictures of Home's picks and of its new version are looked for anew: another place may
/// be asked for them now, or one no longer. (What was fetched is kept on disk.)
pub(crate) fn look_again() {
    PICK_LOOKS.with(|looks| looks.borrow_mut().clear());
    UPDATE_LOOKS.with(|looks| looks.borrow_mut().clear());
}

/// Is this where the system's own packages are from?
pub(crate) fn are_the_systems(kind: SourceKind) -> bool {
    matches!(kind, SourceKind::Pacman | SourceKind::Apt | SourceKind::Dnf | SourceKind::Zypper | SourceKind::Apk)
}

/// Where an app's own pictures are. A system package's are at its distribution's server or
/// at GitHub, which are asked for nothing else of it: not where the person has switched
/// that off.
pub(crate) fn of_app(app: &App, catalog: &crumpet_fetch::Catalog, id: &AppId) -> Vec<String> {
    match are_the_systems(id.source) && !app.state().settings.asks(crate::information::PACKAGE_PICTURES) {
        true => Vec::new(),
        false => catalog.pictures(id),
    }
}

/// What a pick is shown with: a game store's wide picture, else up to two of the
/// source's screenshots (or a GitHub README's), else nothing, which leaves its icon.
/// Runs off the interface's thread. `desk`: for a computer's window, where a wide banner has
/// room for more of them, each smaller than a phone's or a TV's; `roomy`: the window is so
/// wide that a game's picture is not at the banner's end but the first of several.
fn pick_pictures(
    app: &App,
    id: &AppId,
    desk: bool,
    roomy: bool,
    large: bool,
) -> (i32, Vec<slint::SharedPixelBuffer<slint::Rgba8Pixel>>, bool) {
    let catalog = app.catalog();
    let http = catalog.http();
    let wide = has_wide_art(id.source);
    let mut urls = of_app(app, &catalog, id);
    if urls.is_empty() && id.source == SourceKind::GitHub {
        let readme = catalog.about(id).ok().flatten().unwrap_or_default();
        urls = crumpet_fetch::screenshots::from_readme(&readme, id);
    }
    let dir = app.dirs.cache.join("screenshots");
    let mut found = urls
        .iter()
        .filter_map(|url| crumpet_fetch::screenshots::fetch(http.as_ref(), &dir, url).ok().flatten())
        .filter_map(|path| match desk {
            true => decode_shot(&path, DESK_SHOT),
            false => decode_screenshot(&path),
        });
    let mut shots: Vec<_> = found.by_ref().take(if wide && !roomy { 1 } else { 2 }).collect();
    // (No more are asked for than there is room for: tall ones, of a phone's app, are narrow.)
    if desk && (roomy || !wide) {
        let tall = shots.iter().any(|shot| shot.height() > shot.width());
        shots.extend(found.take(if tall { 2 } else { usize::from(roomy) }));
    }
    // (A game's others, for when its banner is a large one: small, as they are drawn there.)
    if desk && wide && large {
        let more = urls.iter().skip(shots.len()).take(5usize.saturating_sub(shots.len()));
        let more = more.filter_map(|url| crumpet_fetch::screenshots::fetch(http.as_ref(), &dir, url).ok().flatten());
        shots.extend(more.filter_map(|path| decode_shot(&path, crate::peek::DRAWN)));
    }
    let trailer = wide && !shots.is_empty() && !catalog.videos(id).is_empty();
    let shape = match (shots.is_empty(), wide) {
        (true, _) => 0,
        (false, true) => 1,
        (false, false) => 2,
    };
    (shape, shots, trailer)
}

/// What was found of one of the day's picks.
#[derive(Clone)]
struct PickFound {
    look: crate::PickLook,
    /// Its source's page (see `preview::page_of`), for a desk's wide banner.
    page: Option<(AppSummary, String)>,
    /// Something could not be asked for, so that nothing is known not to be there.
    failed: bool,
    /// When to try that again: `None` while it is being tried.
    again: Option<std::time::Instant>,
}

/// Is the banner of the day's picks drawn as a computer's (or a tablet's), with room for more?
fn on_a_desk(ui: &AppWindow) -> bool {
    [ui.get_effective(), ui.global::<Store>().get_shell()].contains(&Shell::Desktop)
}

/// What a pick's look is kept under after its name: a desk's has more in it, and more
/// pictures in a window as wide as `AppWindow.roomy` says.
fn look_kind(ui: &AppWindow) -> &'static str {
    match (on_a_desk(ui), ui.get_roomy()) {
        (true, true) => " roomy",
        (true, false) => " desk",
        _ => "",
    }
}

/// And after that, for the one that is a large banner, which has more pictures still.
const AS_LARGE: &str = " large";

fn large_kind(card: &AppCard, desk: bool) -> &'static str {
    if desk && card.wanted {
        AS_LARGE
    } else {
        ""
    }
}

thread_local! {
    /// The similar apps on the page, by their place, whose picture was asked for.
    static SIMILAR_ASKED: RefCell<HashSet<usize>> = RefCell::default();
}

/// Show these similar apps. One that was there already (the page went to another source of
/// its app, which has much the same ones) keeps its picture, which would go and come back.
pub(crate) fn show_similar(store: &Store, cards: ModelRc<AppCard>) {
    let had: Vec<(AppCard, slint::Image)> =
        store.get_similar().iter().zip(store.get_similar_pictures().iter()).collect();
    let kept: Vec<slint::Image> = cards
        .iter()
        .map(|card| {
            let before = had.iter().find(|(old, _)| old.id == card.id && !card.adult);
            before.map(|(_, picture)| picture.clone()).unwrap_or_default()
        })
        .collect();
    let has = |picture: &slint::Image| picture.size().width > 0;
    // (The others are asked for once they are in view, also those that were on their way:
    // what was asked for the last source's page is not taken.)
    SIMILAR_ASKED.with(|asked| {
        *asked.borrow_mut() = (0..kept.len()).filter(|row| has(&kept[*row])).collect();
    });
    let any = kept.iter().any(has);
    store.set_similar_pictures(if any { ModelRc::new(VecModel::from(kept)) } else { ModelRc::default() });
    store.set_similar(cards);
}

impl App {
    /// The large card of this similar app has come into view: a picture is fetched for it,
    /// where it has no wide art of its own. Only now, as it stands at the foot of the page
    /// and maybe far along its row, and once for a page; until it arrives, and where there
    /// is none, its icon is shown.
    pub(crate) fn load_similar_picture(self: &Arc<Self>, ui: &AppWindow, row: usize) {
        let store = ui.global::<Store>();
        let cards = store.get_similar();
        let Some(card) = cards.row_data(row) else { return };
        // (Other apps than before: their pictures were let go, see `show_similar`.)
        if store.get_similar_pictures().row_count() != cards.row_count() {
            let none = vec![slint::Image::default(); cards.row_count()];
            store.set_similar_pictures(ModelRc::new(VecModel::from(none)));
            SIMILAR_ASKED.with(|asked| asked.borrow_mut().clear());
        }
        // (Something for adults keeps its cover.)
        let Some(id) = AppId::parse(&card.id).filter(|id| !card.adult && !has_wide_art(id.source)) else { return };
        if !SIMILAR_ASKED.with(|asked| asked.borrow_mut().insert(row)) {
            return;
        }
        let generation = self.details_generation.load(Ordering::SeqCst);
        let edge = picture_sizes(ui).card;
        self.job(
            move |app| card_picture(app, &id, edge),
            move |app, ui, shot| {
                let Some(shot) = shot else { return };
                // (Of the page still open, and of the same app in the same place.)
                let store = ui.global::<Store>();
                let here = store.get_similar().row_data(row).is_some_and(|now| now.id == card.id);
                if here && app.details_generation.load(Ordering::SeqCst) == generation {
                    store.get_similar_pictures().set_row_data(row, slint::Image::from_rgba8(shot));
                }
            },
        );
    }

    /// Fetch the pictures of the day's picks not yet asked for, and show each pick with
    /// what it has. Until they arrive, and where there are none, a pick shows its icon.
    pub(crate) fn load_pick_looks(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let picks: Vec<AppCard> = store.get_picks().iter().collect();
        let (desk, kind) = (on_a_desk(ui), look_kind(ui));
        let roomy = desk && ui.get_roomy();
        // (What was said in another language, or in another country, is let go: a TV's person
        // goes through the languages one by one, and each has its pictures.)
        let now = self.asked_as("");
        PICK_LISTED.with(|kept| kept.borrow_mut().retain(|key, _| key.starts_with(&now)));
        let wanted: Vec<(AppId, bool, bool, String)> = PICK_LOOKS.with(|looks| {
            let mut looks = looks.borrow_mut();
            looks.retain(|key, _| key.starts_with(&now));
            picks
                .iter()
                .filter_map(|card| {
                    let key = self.asked_as(&card.id) + kind + large_kind(card, desk);
                    match looks.get_mut(&key) {
                        // (Not twice at once: it is not due again until this answer is there.)
                        Some(Some(found)) if found.again.is_some_and(|due| due <= std::time::Instant::now()) => {
                            found.again = None;
                        }
                        Some(_) => return None,
                        None => {
                            looks.insert(key, None);
                        }
                    }
                    // A pick from Crumpet Market's own list knows only its name and words; its
                    // source is asked for the rest (what it costs, what people think).
                    // ("Free" is said of such a pick before its source is asked.)
                    let bare = card.rating.is_empty() && card.headline.is_empty();
                    AppId::parse(&card.id).map(|id| (id, bare, card.wanted, card.summary.to_string()))
                })
                .collect()
        });
        self.show_pick_looks(ui);
        for (id, bare, large, summary) in wanted {
            let kind = if desk && large { format!("{kind}{AS_LARGE}") } else { kind.to_string() };
            let named = self.asked_as(&id.to_string());
            self.job(
                move |app| {
                    let (shape, shots, trailer) = pick_pictures(app, &id, desk, roomy, large);
                    let catalog = app.catalog();
                    // (What fills a desk's wide banner; the others have no room for it.)
                    let page = if desk { crate::preview::page_of(&catalog, &id) } else { None };
                    let about = if desk { catalog.about(&id) } else { Ok(None) };
                    // (A source may answer that there is no description when it was not reached:
                    // its page is then not there either.)
                    let failed =
                        about.is_err() || desk && page.is_none() && crate::preview::may_ask(&catalog, id.source);
                    let about = about.ok().flatten().unwrap_or_default();
                    let about = crate::text::about_brief(&about, &summary);
                    let listed = match &page {
                        Some((page, _)) => Some(page.clone()),
                        None if bare || !desk && crate::preview::may_ask(&catalog, id.source) => {
                            catalog.source_summary(&id).ok()
                        }
                        None => None,
                    };
                    // (Of one with figures already only that it is not to be put forward after
                    // all counts: see `pages::with_its_page`.)
                    let listed = listed.filter(|listed| bare || listed.adult || listed.restricted);
                    // What kind of thing it is, for its banner (see `tags::shown`).
                    let tags = catalog.tags_of(&id);
                    ((shape, shots, trailer), (listed, page, failed), tags, about)
                },
                move |app, ui, ((shape, shots, trailer), (listed, page, failed), tags, about)| {
                    let shots: Vec<slint::Image> = shots.into_iter().map(slint::Image::from_rgba8).collect();
                    let look = crate::PickLook {
                        shape,
                        first: shots.first().cloned().unwrap_or_default(),
                        second: shots.get(1).cloned().unwrap_or_default(),
                        trailer,
                        icon: slint::Image::default(),
                        tags: ModelRc::new(VecModel::from(
                            tags.into_iter().take(4).map(SharedString::from).collect::<Vec<_>>(),
                        )),
                        shots: ModelRc::new(VecModel::from(if desk { shots } else { Vec::new() })),
                        figures: ModelRc::default(),
                        about: about.into(),
                        told: ModelRc::default(),
                    };
                    let again = failed.then(|| std::time::Instant::now() + crate::preview::AGAIN);
                    let no_pick = listed.as_ref().is_some_and(|listed| listed.adult || listed.restricted);
                    if let Some(listed) = listed {
                        PICK_LISTED.with(|kept| kept.borrow_mut().insert(named.clone(), listed));
                    }
                    let found = PickFound { look, page, failed, again };
                    PICK_LOOKS.with(|looks| looks.borrow_mut().insert(named + &kind, Some(found)));
                    if no_pick {
                        app.refresh(ui);
                    }
                    app.show_pick_looks(ui);
                },
            );
        }
    }

    /// The big new version's banner: what the new version brings, from its release
    /// notes (the GitHub release's text, the Mac App Store's "what's new"), and a
    /// picture, as a pick has. Asked for once for each app; nothing is said where the
    /// source has neither. [Flathub's release notes are not read: its listing gives
    /// none to Crumpet Market today.]
    fn load_update_look(self: &Arc<Self>, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let big = store.get_sections().iter().find(|row| row.look == 2).and_then(|row| row.apps.row_data(0));
        let Some(card) = big else {
            store.set_update_brief(SharedString::new());
            store.set_update_shot(slint::Image::default());
            return;
        };
        let id = card.id.to_string();
        let known = UPDATE_LOOKS.with(|looks| {
            let mut looks = looks.borrow_mut();
            let known = looks.get(&id).cloned();
            if known.is_none() {
                looks.insert(id.clone(), None);
            }
            known
        });
        match known {
            Some(found) => {
                let (brief, shot) = found.unwrap_or_default();
                if store.get_update_brief() != brief.as_str() {
                    store.set_update_brief(brief.into());
                }
                if store.get_update_shot() != shot {
                    store.set_update_shot(shot);
                }
            }
            None => {
                let Some(app_id) = AppId::parse(&id) else { return };
                let installed = self.state().installed(&id).map(|installed| installed.version.clone());
                self.job(
                    move |app| {
                        let details = app.catalog().details_for(&app_id, installed.as_deref()).ok();
                        let notes = details.and_then(|d| d.release).map(|r| r.notes).unwrap_or_default();
                        let (_, shots, _) = pick_pictures(app, &app_id, false, false, false);
                        (id, crate::text::brief_notes(&notes), shots.into_iter().next())
                    },
                    |app, ui, (id, brief, shot)| {
                        let shot = shot.map(slint::Image::from_rgba8).unwrap_or_default();
                        UPDATE_LOOKS.with(|looks| looks.borrow_mut().insert(id, Some((brief, shot))));
                        app.load_update_look(ui);
                    },
                );
            }
        }
    }

    /// What a pick's source said of it, where that was asked and has answered.
    pub(crate) fn pick_listed(&self, id: &str) -> Option<AppSummary> {
        PICK_LISTED.with(|kept| kept.borrow().get(&self.asked_as(id)).cloned())
    }

    /// A pick's card with what its source said of it, where the list it is from knows only its
    /// name (which is what it is again whenever that list is put up anew).
    pub(crate) fn filled_pick(&self, old: AppCard) -> AppCard {
        let bare = old.rating.is_empty() && old.headline.is_empty();
        let listed = self.pick_listed(&old.id).filter(|_| bare);
        let Some(listed) = &listed else { return old };
        let fresh = crate::cards::at_the_top(self.card(listed));
        AppCard {
            price: fresh.price,
            was: fresh.was,
            discount: fresh.discount,
            rating: fresh.rating,
            rating_mark: fresh.rating_mark,
            rating_said: fresh.rating_said,
            rating_count: fresh.rating_count,
            headline: fresh.headline,
            size: fresh.size,
            fig2: fresh.fig2,
            fig2_note: fresh.fig2_note,
            popularity: fresh.popularity,
            downloads: fresh.downloads,
            // (Its maker, where only the source knows it.)
            byline: match old.author.is_empty() && !fresh.author.is_empty() {
                true => fresh.byline,
                false => old.byline.clone(),
            },
            ..old
        }
    }

    /// Put each pick's look beside it, in the picks' order.
    pub fn show_pick_looks(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let (desk, kind) = (on_a_desk(ui), look_kind(ui));
        let uncovered = {
            let state = self.state.lock().unwrap();
            state.settings.adult_uncovered && !state.settings.family_mode
        };
        let picks = store.get_picks();
        let found: Vec<Option<PickFound>> = PICK_LOOKS.with(|looks| {
            let looks = looks.borrow();
            let kept = |card: &AppCard, kind| {
                let plain = self.asked_as(&card.id) + kind;
                // (Until a large banner's own pictures are there, what it had as a small one.)
                let large = looks.get(&(plain.clone() + large_kind(card, desk))).cloned().flatten();
                large.or_else(|| looks.get(&plain).cloned().flatten())
            };
            // (A window just made wider, or narrower, keeps what it had until the rest is there.)
            let other = if kind == " roomy" { " desk" } else { " roomy" };
            picks.iter().map(|card| kept(&card, kind).or_else(|| kept(&card, other).filter(|_| desk))).collect()
        });
        let mut looks: Vec<crate::PickLook> = Vec::new();
        for (row, found) in found.into_iter().enumerate() {
            let Some(mut card) = picks.row_data(row) else { continue };
            let filled = self.filled_pick(card.clone());
            if filled != card {
                picks.set_row_data(row, filled.clone());
                card = filled;
            }
            // What is for adults, and covered, shows nothing more than its card does.
            let page = found.as_ref().and_then(|found| found.page.as_ref());
            let listed = self.pick_listed(&card.id);
            let adult = listed.as_ref().is_some_and(|app| app.adult);
            let covered = !uncovered && (card.adult || adult || page.is_some_and(|(app, _)| app.adult));
            // Its description was asked for, and there is none.
            let none = found.as_ref().is_some_and(|found| !found.failed && found.look.about.is_empty());
            let look = found.as_ref().filter(|_| !covered).map(|found| found.look.clone()).unwrap_or_default();
            // A pick with no picture of its own is drawn as its icon, large.
            let icon = if look.shape == 0 && !covered { picture_at(&card.id, Drawn::Pick) } else { Default::default() };
            // (Made afresh each time: in the language of now, and by what the card says now.)
            let figures = match desk && !covered && found.is_some() {
                true => self.pick_figures(&card, page),
                false => Vec::new(),
            };
            let told = match AppId::parse(&card.id).filter(|_| desk && !covered && none) {
                Some(id) => self.pick_told(id.source, page.map(|(app, _)| app).or(listed.as_ref())),
                None => ModelRc::default(),
            };
            looks.push(crate::PickLook { icon, told, figures: ModelRc::new(VecModel::from(figures)), ..look });
        }
        let shown = store.get_pick_looks();
        let same = shown.row_count() == looks.len()
            && shown.iter().zip(&looks).all(|(a, b)| {
                let pictures = a.shape == b.shape
                    && a.trailer == b.trailer
                    && a.icon == b.icon
                    && a.shots.iter().eq(b.shots.iter());
                let words =
                    a.about == b.about && a.tags.iter().eq(b.tags.iter()) && a.figures.iter().eq(b.figures.iter());
                let told = a.told.iter().map(|fact| fact.text).eq(b.told.iter().map(|fact| fact.text));
                pictures && a.first == b.first && words && told
            });
        if !same {
            store.set_pick_looks(ModelRc::new(slint::VecModel::from(looks)));
        }
    }

    /// The same a moment later, once for all that ask meanwhile: a start has dozens of
    /// jobs ending one after another, and each look goes through every tile and asks the
    /// disk about most of them, on the interface's thread.
    pub(crate) fn load_pictures_soon(self: &Arc<Self>, ui: &AppWindow) {
        thread_local!(static DUE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
        if DUE.replace(true) {
            return;
        }
        let (app, weak) = (self.clone(), ui.as_weak());
        slint::Timer::single_shot(std::time::Duration::from_millis(60), move || {
            DUE.set(false);
            if let Some(ui) = weak.upgrade() {
                app.load_pictures(&ui);
            }
        });
    }

    /// Where the long lists of the Library are looked at.
    #[doc(hidden)]
    pub fn near_tiles_for_tests(&self) -> std::sync::MutexGuard<'_, std::collections::HashMap<String, usize>> {
        self.near_tiles.lock().unwrap()
    }

    /// Has an app's own picture been asked for? (Public for the tests: a website's comes
    /// from the site, which learns of the visit.)
    #[doc(hidden)]
    pub fn asked_for_picture(&self, id: &str) -> bool {
        let key = AppId::parse(id).map(|id| crumpet_fetch::icons::app_key(&id));
        key.is_some_and(|key| self.pictures_requested.lock().unwrap().contains(&key))
    }

    /// Fetch pictures for every app on screen that does not have one yet. Runs after
    /// each job, so whatever a job put on screen gets its pictures; owners already asked
    /// for are skipped, which is also what ends the chain.
    pub fn load_pictures(self: &Arc<Self>, ui: &AppWindow) {
        // (And what players report of the Windows games among the cards shown.)
        self.ask_proton(ui);
        self.load_pick_looks(ui);
        self.load_update_look(ui);
        self.load_yours();
        self.load_side_by_side();
        self.load_home_news();
        self.load_home_review(ui);
        self.load_plugin_pictures(ui);
        self.load_room();
        self.load_top_this_week();
        let store = ui.global::<Store>();
        // The window is another size than the pictures were decoded for (a TV's
        // window went full screen after the first of them arrived, or was moved to a
        // sharper screen): they are decoded again from the files kept, or every one
        // of them would be drawn stretched for as long as the store stays open.
        let sizes = picture_sizes(ui);
        if DECODED_FOR.replace(Some(sizes)).is_some_and(|before| before != sizes) {
            PICTURES.with(|pictures| pictures.borrow_mut().clear());
            LARGE.with(|large| large.borrow_mut().clear());
            self.pictures_requested.lock().unwrap().clear();
        }
        // Those the network would not bring, and whose time to be asked again has come.
        for (key, (failed, at)) in self.picture_failures.lock().unwrap().iter_mut() {
            if at.elapsed() >= picture_again_after(*failed) {
                // (From now, so that it is not asked for twice while it is on its way.)
                *at = std::time::Instant::now();
                self.pictures_requested.lock().unwrap().remove(key);
            }
        }
        let mut shown: Vec<String> = Vec::new();
        // The home page's rows the person has had in view: a website's own icon is
        // fetched from the site, which learns of the visit, so not for rows never seen.
        let seen_rows = self.seen_rows.lock().unwrap().clone();
        let mut seen: HashSet<String> = HashSet::new();
        for section in store.get_sections().iter().chain(store.get_tv_rows().iter()) {
            shown.extend(section.apps.iter().map(|c| c.id.to_string()));
            if seen_rows.contains(section.title.as_str()) {
                seen.extend(section.apps.iter().map(|c| c.id.to_string()));
            }
        }
        shown.extend(store.get_everything().iter().map(|r| r.card.id.to_string()));
        // What an account owns can be a thousand games, nearly all out of view: only the first
        // of each list, and those the remote has come near. (All of them were decoded at every
        // start, a minute's work for the whole processor.)
        let near = self.near_tiles.lock().unwrap().clone();
        let in_library: Vec<String> = store
            .get_tv_library_rows()
            .iter()
            .flat_map(|section| to_picture(&section.apps, near.get(section.title.as_str()).copied()))
            .collect();
        shown.extend(in_library.iter().cloned());
        // And of what an account owns, those on the screen. They wait for the rest: whoever
        // goes through the page comes by hundreds.
        let mut owned: HashSet<String> = self.on_the_shelf().into_iter().collect();
        shown.extend(owned.iter().cloned());
        for section in store.get_sections().iter().chain(store.get_tv_rows().iter()) {
            for card in section.apps.iter() {
                owned.remove(card.id.as_str());
            }
        }
        // (These were never looked through: a favourite, a pick or an add-on showed
        // a picture only where another list happened to have fetched it.)
        // (A TV shows the favourites as a row of its Library, above.)
        let favourites = match store.get_shell() {
            Shell::Tv => ModelRc::default(),
            _ => store.get_favourites(),
        };
        for cards in
            [favourites, store.get_picks(), store.get_add_ons(), store.get_also_installed(), store.get_updates_ready()]
        {
            for card in cards.iter() {
                owned.remove(card.id.as_str());
                shown.push(card.id.to_string());
            }
        }
        shown.push(store.get_app().id.to_string());
        shown.extend(store.get_similar().iter().map(|c| c.id.to_string()));
        // The other ways to use a service, once their list was opened: a website's picture
        // is the site's own, and it need not learn of whoever only looked at another app.
        let ways: Vec<String> = match store.get_ways_seen() == store.get_app().id {
            true => store.get_tv_ways().iter().map(|way| way.card.id.to_string()).collect(),
            false => Vec::new(),
        };
        shown.extend(ways.iter().cloned());
        // The home page, the library and the open app: few enough that a project's
        // own logo is looked for. A page of search results is not.
        let few: HashSet<String> = shown.iter().cloned().collect();
        // What is on a page of its own before the person: the open app, its like, the
        // library, and the day's picks at the top of the home page.
        let mut on_a_page: HashSet<String> = HashSet::new();
        on_a_page.extend(store.get_everything().iter().map(|r| r.card.id.to_string()));
        on_a_page.extend(store.get_picks().iter().map(|c| c.id.to_string()));
        on_a_page.extend(in_library);
        on_a_page.insert(store.get_app().id.to_string());
        on_a_page.extend(store.get_similar().iter().map(|c| c.id.to_string()));
        on_a_page.extend(ways);
        shown.extend(store.get_results().iter().map(|c| c.id.to_string()));
        // (And a category's page, whose websites are Crumpet Market's own list. A search's
        // results are not such a page: anyone's address can be among them.)
        if self.browsing_page.load(Ordering::SeqCst) && self.browsing.lock().unwrap().is_some() {
            on_a_page.extend(store.get_results().iter().map(|c| c.id.to_string()));
        }
        // What the person has just opened or searched for.
        let mut opened: HashSet<String> = HashSet::new();
        for card in store.get_results().iter().chain(store.get_similar().iter()).chain([store.get_app()]) {
            owned.remove(card.id.as_str());
            opened.insert(card.id.to_string());
        }

        let before_them = |id: &AppId| seen.contains(&id.to_string()) || on_a_page.contains(&id.to_string());

        // For each app: its own logo (an address the source gave, or one found earlier
        // and kept on disk), and its owner's picture to fall back on.
        // Steam games known by their number and name only (one installed, a
        // favourite, one in "Continue playing"): no list from Steam has said where
        // their picture is, and for most newer games that cannot be worked out.
        // OpenStore's apps that came with the phone or were installed before, the same.
        let mut unpictured: Vec<AppId> = Vec::new();
        let mut borrowed_now = false;
        let mut wanted: Vec<(String, AppId, Option<String>)> = {
            let mut requested = self.pictures_requested.lock().unwrap();
            let urls = self.icon_urls.lock().unwrap();
            let mut wanted = Vec::new();
            let icons = self.dirs.cache.join("icons");
            for id in shown.iter().filter_map(|id| AppId::parse(id)) {
                let own = crumpet_fetch::icons::app_key(&id);
                match urls.get(&id.to_string()) {
                    Some(url) => {
                        if requested.insert(own.clone()) {
                            wanted.push((own, id.clone(), Some(url.clone())));
                        }
                    }
                    // No address yet. A logo found on an earlier visit is used; otherwise
                    // the question stays open, because the address may still arrive.
                    // A website's picture comes from the site itself: only for one
                    // Crumpet Market lists, or one on a page the person has before them. Not
                    // for an address typed into a search: the site would learn of it.
                    None if id.source == SourceKind::Web => {
                        if before_them(&id) && requested.insert(own.clone()) {
                            wanted.push((own, id.clone(), Some(SITE_ICON.to_string())));
                        }
                    }
                    // A maker's website on Crumpet Market's list, without a picture of
                    // its own in its recipe: the site's.
                    None if id.source == SourceKind::Recipe
                        && crumpet_fetch::icons::cached(&icons, &own).is_none()
                        && requested.insert(own.clone()) =>
                    {
                        wanted.push((own, id.clone(), Some(MAKER_SITE.to_string())));
                    }
                    None if requested.contains(&own) => {}
                    None => {
                        if ART_FROM.contains(&id.source) {
                            unpictured.push(id.clone());
                        }
                        let kept = crumpet_fetch::icons::cached(&icons, &own);
                        // Where the address follows from the app's name, or the project
                        // can be asked for its logo, a list shows it without the app's
                        // page having been opened first.
                        // One kept that can change (a Flathub icon, a project's logo) goes
                        // the same way: the kept file at once, asked for again after a week.
                        let has = matches!(kept, Some(Some(_)));
                        let how = if let Some(url) = crumpet_fetch::icons::own_logo_url(&id) {
                            Some(url)
                        } else if id.source == SourceKind::GitHub
                            && (has || kept.is_none() && few.contains(&id.to_string()))
                        {
                            Some(PROJECT_LOGO.to_string())
                        } else if has {
                            Some(String::new())
                        } else {
                            None
                        };
                        if let Some(how) = how {
                            requested.insert(own.clone());
                            wanted.push((own, id.clone(), Some(how)));
                        }
                    }
                }
                if let Some(owner) = crumpet_fetch::icons::icon_key(&id) {
                    if requested.insert(owner.clone()) {
                        wanted.push((owner, id, None));
                    }
                }
            }
            // An app shown from a source with no picture of its own to ask for
            // (Kodi from its makers' website): another source of the same software
            // may have one (Flathub's, at an address from its id), and its page and
            // cards show that (see `picture_at`). Asked again as more of its sources
            // become known, which they do after its page has opened.
            // (One that has its own here already needs no look at the disk.)
            let here = |id: &AppId| {
                PICTURES.with(|pictures| pictures.borrow().contains_key(&crumpet_fetch::icons::app_key(id)))
            };
            for id in shown.iter().chain(on_a_page.iter()).filter_map(|id| AppId::parse(id)) {
                if here(&id) {
                    continue;
                }
                if crumpet_fetch::icons::own_logo_url(&id).is_some()
                    || matches!(id.source, SourceKind::GitHub | SourceKind::Web)
                {
                    continue;
                }
                if matches!(crumpet_fetch::icons::cached(&icons, &crumpet_fetch::icons::app_key(&id)), Some(Some(_))) {
                    continue;
                }
                let sibling = self
                    .sources_of(&id.to_string())
                    .iter()
                    .filter_map(|(member, _)| AppId::parse(member))
                    .find_map(|member| crumpet_fetch::icons::own_logo_url(&member).map(|url| (member, url)))
                    // An app on Google Play, whose own pages are not read: the same
                    // software's picture on Flathub, or its makers' website's (which
                    // learns of the visit: asked only as for a web app, see above).
                    .or_else(|| {
                        let by = crumpet_fetch::icons::pictured_by(&id)?;
                        if by.source == SourceKind::Web && !before_them(&id) {
                            return None;
                        }
                        let from = crumpet_fetch::icons::own_logo_url(&by).unwrap_or_else(|| SITE_ICON.to_string());
                        Some((by, from))
                    });
                if let Some((member, url)) = sibling {
                    let key = crumpet_fetch::icons::app_key(&member);
                    let before = BORROWED
                        .with(|borrowed| borrowed.borrow_mut().insert(crumpet_fetch::icons::app_key(&id), key.clone()));
                    // Borrowed anew, of a picture already here (shown for its own
                    // source): drawn at once, with no fetching to wait for.
                    borrowed_now |= before.as_ref() != Some(&key);
                    if requested.insert(key.clone()) {
                        if opened.contains(&id.to_string()) {
                            opened.insert(member.to_string());
                        }
                        wanted.push((key, member, Some(url)));
                    }
                }
            }
            wanted
        };
        if borrowed_now {
            self.repaint_pictures(ui);
        }
        self.ask_for_art(unpictured);
        if wanted.is_empty() {
            return;
        }
        // Those there is no room for now are not forgotten: this runs again as each group
        // arrives.
        let later = put_off(&mut wanted, self.pictures_under_way.load(Ordering::SeqCst), |(_, id, _)| {
            let id = id.to_string();
            match (opened.contains(&id), owned.contains(&id)) {
                (true, _) => Turn::First,
                (_, true) => Turn::Last,
                _ => Turn::Then,
            }
        });
        if !later.is_empty() {
            let mut requested = self.pictures_requested.lock().unwrap();
            for (key, _, _) in later {
                requested.remove(&key);
            }
        }
        // More of them than are kept at a tile's size ([`trim_wide`]) are decoded at an
        // icon's from the start, not made smaller again on the interface's thread; a tile
        // that comes near asks for its own (see `at_size`).
        let many = owned.len() > WIDE_KEPT;
        let owned = Arc::new(owned);
        // A few at a time, each group on its own: a slow site holds up only its group,
        // and pictures appear as they arrive instead of all at the end. (What an account
        // owns in groups of its own: it waits for its turn to be decoded.)
        let is_owned = |(_, id, _): &(String, AppId, Option<String>)| owned.contains(&id.to_string());
        let groups = wanted.chunk_by(|a, b| is_owned(a) == is_owned(b)).flat_map(|alike| alike.chunks(4));
        for group in groups.map(<[_]>::to_vec) {
            let dir = self.dirs.cache.join("icons");
            let owned = owned.clone();
            let group: Vec<_> =
                group.into_iter().map(|picture| (picture, UnderWay::new(&self.pictures_under_way))).collect();
            self.job(
                move |app| {
                    let http = app.catalog().http();
                    group
                        .into_iter()
                        .filter_map(|((key, id, own), _under_way)| {
                            let out_of_view = owned.contains(&id.to_string());
                            let fetched = match own {
                                // No address: only what an earlier visit to its page left on disk.
                                Some(url) if url.is_empty() && id.source != SourceKind::Web => {
                                    Ok(crumpet_fetch::icons::cached(&dir, &key).flatten())
                                }
                                Some(url) if url.is_empty() || url == SITE_ICON => {
                                    site_picture(http.as_ref(), &dir, &key, &id)
                                }
                                // Its recipe's own picture where it names one: a card can
                                // come without it (a list that knows only the app's id), and
                                // the site's root is then often its company's, not the
                                // app's (Google's "G" for Chrome, from www.google.com).
                                Some(url) if url == MAKER_SITE => {
                                    let site = app.catalog().source_summary(&id).ok();
                                    let named = site.as_ref().and_then(|site| site.icon_url.clone());
                                    match (named, site.and_then(|site| crumpet_fetch::recipe::host_of(&site.homepage)))
                                    {
                                        (Some(url), _) => crumpet_fetch::icons::fetch_picture(
                                            http.as_ref(),
                                            &dir,
                                            &key,
                                            &url,
                                            2 * 1024 * 1024,
                                        ),
                                        (None, Some(host)) => {
                                            crumpet_fetch::icons::fetch_site(http.as_ref(), &dir, &key, &host)
                                        }
                                        (None, None) => Ok(None),
                                    }
                                }
                                Some(url) if url == PROJECT_LOGO => {
                                    crumpet_fetch::icons::fetch_project_logo(http.as_ref(), &dir, &key, &id)
                                }
                                Some(url) => crumpet_fetch::icons::fetch_picture(
                                    http.as_ref(),
                                    &dir,
                                    &key,
                                    &url,
                                    2 * 1024 * 1024,
                                ),
                                None => crumpet_fetch::icons::fetch(http.as_ref(), &dir, &id),
                            };
                            match fetched {
                                // Decoded here, off the interface's thread: a file
                                // that will not decode is simply not shown.
                                Ok(path) => {
                                    app.picture_failures.lock().unwrap().remove(&key);
                                    let path = path?;
                                    let far = many && out_of_view;
                                    let edge = if far { sizes.small } else { first_edge(&path, sizes).0 };
                                    let _turn = out_of_view.then(|| OWNED_DECODING.turn());
                                    let pixels = decode_pixels(&path, edge)?;
                                    Some((key, path, pixels))
                                }
                                // The network let it down, which says nothing about the
                                // picture: it is asked for again after a while. (Asked again
                                // at once, as it was, every try was spent within moments of the
                                // connection going, and the picture stayed missing.)
                                Err(_) => {
                                    let mut failures = app.picture_failures.lock().unwrap();
                                    let now = std::time::Instant::now();
                                    let (count, at) = failures.entry(key).or_insert((0, now));
                                    (*count, *at) = (count.saturating_add(1), now);
                                    None
                                }
                            }
                        })
                        .collect::<Vec<_>>()
                },
                move |app, ui, found| {
                    app.ask_for_pictures_again();
                    if found.is_empty() {
                        return;
                    }
                    // Decoded for a window that has changed size since: asked for
                    // again at the next look, not shown at the wrong size.
                    if DECODED_FOR.get() != Some(sizes) {
                        let mut requested = app.pictures_requested.lock().unwrap();
                        for (key, _, _) in &found {
                            requested.remove(key);
                        }
                        return;
                    }
                    PICTURES.with(|pictures| {
                        for (key, path, pixels) in found {
                            forget_large(&key);
                            used(&key);
                            pictures.borrow_mut().insert(key, picture_of(pixels, &path, sizes));
                        }
                    });
                    trim_wide();
                    app.repaint_pictures(ui);
                },
            );
        }
    }

    /// How the person's own games are played (a controller, Valve's Deck test) and what
    /// players think of them, which only the stores' lists said: asked once a run, for
    /// those known from their library or account alone, so that Continue playing and
    /// the library say what a list's tile says. Steam takes them in one batch.
    pub(crate) fn ask_how_played(&self) {
        let Some(me) = self.me.get().and_then(std::sync::Weak::upgrade) else { return };
        let (steam, gog) = {
            let state = self.state.lock().unwrap();
            let elsewhere = self.elsewhere.read().unwrap();
            let mut asked = self.controls_asked.lock().unwrap();
            let mut not_asked = |prefix: &str, ids: Vec<&String>| -> Vec<String> {
                ids.into_iter()
                    .filter_map(|id| Some((id, id.strip_prefix(prefix)?.to_string())))
                    .filter(|(id, _)| asked.insert(id.to_string()))
                    .map(|(_, key)| key)
                    .collect()
            };
            let of_steam =
                state.library.iter().map(|app| &app.id).chain(elsewhere.apps.iter().map(|(id, _)| id)).collect();
            // GOG is asked one game at a time, and only of those that were played: the
            // last ones first, as many as Continue playing shows.
            let of_gog = last_played(&state.library, "gog:", 10);
            (not_asked("steam:", of_steam), not_asked("gog:", of_gog))
        };
        for (source, keys) in [(SourceKind::Steam, steam), (SourceKind::Gog, gog)] {
            if keys.is_empty() {
                continue;
            }
            me.job(
                move |app| app.catalog().note_controls(source, &keys),
                |app, ui, noted: usize| {
                    if noted > 0 {
                        app.refresh(ui);
                    }
                },
            );
        }
    }

    /// Have the pictures looked at again when the next that failed is due, whether or
    /// not anything else goes on until then.
    fn ask_for_pictures_again(self: &Arc<Self>) {
        if self.inline {
            return;
        }
        let failures = self.picture_failures.lock().unwrap();
        let left =
            failures.values().map(|(failed, at)| picture_again_after(*failed).saturating_sub(at.elapsed())).min();
        drop(failures);
        let Some(left) = left else { return PICTURES_AGAIN.with(slint::Timer::stop) };
        let (app, weak) = (self.clone(), self.ui.clone());
        let left = left.max(std::time::Duration::from_secs(1));
        PICTURES_AGAIN.with(|timer| {
            timer.start(slint::TimerMode::SingleShot, left, move || {
                if let Some(ui) = weak.upgrade() {
                    app.load_pictures(&ui);
                    app.ask_for_pictures_again();
                }
            });
        });
    }

    /// Ask the stores where the pictures of these apps are, once for each app while
    /// Crumpet Market is open. What they say is kept as the address a list from the
    /// store would have given, and the picture is then fetched like any other (and
    /// takes the place of a smaller one kept from before).
    fn ask_for_art(self: &Arc<Self>, apps: Vec<AppId>) {
        for source in ART_FROM {
            self.ask_for_art_of(source, apps.iter().filter(|app| app.source == source).cloned().collect());
        }
    }

    fn ask_for_art_of(self: &Arc<Self>, source: SourceKind, apps: Vec<AppId>) {
        let keys: Vec<String> = {
            let mut asked = self.art_asked.lock().unwrap();
            // (By the whole id: a number at Steam can be another game's at GOG.)
            apps.into_iter().filter(|app| asked.insert(app.to_string())).map(|app| app.key).collect()
        };
        if keys.is_empty() {
            return;
        }
        self.job(
            move |app| app.catalog().art(source, &keys),
            move |app, _, found| {
                let mut urls = app.icon_urls.lock().unwrap();
                let mut requested = app.pictures_requested.lock().unwrap();
                for (key, url) in found {
                    let id = AppId::new(source, key);
                    // Looked for again, now that there is somewhere to look. (This
                    // runs before the look that follows every job.)
                    requested.remove(&crumpet_fetch::icons::app_key(&id));
                    urls.entry(id.to_string()).or_insert(url);
                }
            },
        );
    }

    /// Decode the larger pictures that were asked for while something was being
    /// shown (see `WANTED`), off the interface's thread, and paint them.
    pub(crate) fn decode_wanted(self: &Arc<Self>) {
        let wanted = WANTED.with(|wanted| std::mem::take(&mut *wanted.borrow_mut()));
        if wanted.is_empty() {
            return;
        }
        DECODING
            .with(|decoding| decoding.borrow_mut().extend(wanted.iter().map(|(key, _, edge)| (key.clone(), *edge))));
        self.job(
            move |_| {
                wanted
                    .into_iter()
                    .map(|(key, path, edge)| {
                        let pixels = decode_pixels(&path, edge);
                        (key, edge, pixels)
                    })
                    .collect::<Vec<_>>()
            },
            |app, ui, decoded| {
                for (key, edge, pixels) in decoded {
                    DECODING.with(|decoding| decoding.borrow_mut().remove(&(key.clone(), edge)));
                    // A file gone from the cache since: the tile's own stays.
                    let image = pixels
                        .map(slint::Image::from_rgba8)
                        .or_else(|| PICTURES.with(|pictures| pictures.borrow().get(&key).map(|p| p.small.clone())));
                    if let Some(image) = image {
                        keep_large((key, edge), image);
                    }
                }
                // What draws a picture by asking for it (`Store.picture-at`) asks again.
                let store = ui.global::<Store>();
                store.set_pictures_tick(store.get_pictures_tick().wrapping_add(1));
                app.repaint_pictures(ui);
            },
        );
    }

    /// Put pictures that have just arrived into the tiles already on screen. Only the
    /// tiles whose picture changed are touched: the lists stay as they are, where a
    /// full redraw would work every list out again and build every tile anew, once
    /// for each handful of pictures.
    pub(crate) fn repaint_pictures(&self, ui: &AppWindow) {
        let store = ui.global::<Store>();
        let own = self.store_app.clone();
        // The store's own tile keeps the picture it was built with.
        let fresh = |card: &AppCard| -> Option<slint::Image> {
            if crate::updates::is_own(own.as_ref(), card.id.as_str()) {
                return None;
            }
            // The system's own card has the system's logo, which is not kept with the apps'.
            if card.id == crate::cards::SYSTEM_CARD {
                return None;
            }
            // Something for adults keeps its logo covered in a list.
            if card.adult {
                return None;
            }
            let icon = picture_for(&card.id);
            (icon != card.icon).then_some(icon)
        };
        let repaint = |cards: ModelRc<AppCard>| {
            for row in 0..cards.row_count() {
                let Some(mut card) = cards.row_data(row) else { continue };
                if let Some(icon) = fresh(&card) {
                    card.icon = icon;
                    cards.set_row_data(row, card);
                }
            }
        };
        // The cards shown large: the open page's, the day's picks, and a row of one
        // app drawn as a banner (a big new version, a pick between the rows).
        let large = |card: &AppCard| {
            let own_card = crate::updates::is_own(own.as_ref(), card.id.as_str());
            let icon = large_picture_for(&card.id);
            (!own_card && icon.size().width > 0 && icon != card.icon).then_some(icon)
        };
        let repaint_large = |cards: ModelRc<AppCard>| {
            for row in 0..cards.row_count() {
                let Some(card) = cards.row_data(row) else { continue };
                if let Some(icon) = large(&card) {
                    cards.set_row_data(row, AppCard { icon, ..card });
                }
            }
        };
        for rows in [store.get_sections(), store.get_tv_rows(), store.get_tv_library_rows()] {
            for section in rows.iter() {
                if crate::cards::drawn_large(&section) {
                    repaint_large(section.apps);
                } else {
                    repaint(section.apps);
                }
            }
        }
        repaint_given(&store.get_home_giveaways(), picture_for);
        repaint(store.get_results());
        repaint(store.get_similar());
        let ways = store.get_tv_ways();
        for row in 0..ways.row_count() {
            let Some(mut way) = ways.row_data(row) else { continue };
            // (Large, as the one the remote is on is drawn.)
            if let Some(icon) = large(&way.card).filter(|_| !way.card.adult) {
                way.card.icon = icon;
                ways.set_row_data(row, way);
            }
        }
        self.repaint_shelf(ui);
        repaint(store.get_favourites());
        repaint(store.get_add_ons());
        repaint(store.get_also_installed());
        repaint(store.get_updates_ready());
        for library in [store.get_library(), store.get_everything()] {
            for row in 0..library.row_count() {
                let Some(mut entry) = library.row_data(row) else { continue };
                if let Some(icon) = fresh(&entry.card) {
                    entry.card.icon = icon;
                    library.set_row_data(row, entry);
                }
            }
        }
        let app = store.get_app();
        if let Some(icon) = large(&app) {
            store.set_app(AppCard { icon, ..app });
        }
        repaint_large(store.get_picks());
        self.show_pick_looks(ui);
        tint_banners(ui);
    }
}

/// The same in the banner of what is given away, which has no cards.
fn repaint_given(given: &ModelRc<crumpet_kit::ui::Giveaway>, picture_of: impl Fn(&str) -> slint::Image) {
    for row in 0..given.row_count() {
        let Some(one) = given.row_data(row) else { continue };
        let picture = picture_of(&one.id);
        if picture != one.picture {
            given.set_row_data(row, crumpet_kit::ui::Giveaway { picture, ..one });
        }
    }
}

/// How many of a long list in the Library get their pictures before anybody is near them.
const FIRST_TILES: usize = 12;

/// How many on both sides of what is on the screen have theirs too.
pub(crate) const TO_SPARE: usize = 8;

/// The apps of a list in the Library whose pictures are wanted: the first few, and those
/// about the tile that is at the left of the screen.
fn to_picture(cards: &ModelRc<AppCard>, near: Option<usize>) -> Vec<String> {
    let about = match near {
        None => 0..0,
        // (More than a screen after it, beside those to spare: a held button is soon there.)
        Some(at) => at.saturating_sub(TO_SPARE)..at.saturating_add(TO_SPARE + 16),
    };
    let wanted = cards.iter().enumerate().filter(|(n, _)| *n < FIRST_TILES || about.contains(n));
    wanted.map(|(_, card)| card.id.to_string()).collect()
}

/// When a picture has its turn: what the person has just opened, the rest of what is shown,
/// and last what an account owns.
#[derive(PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Turn {
    First,
    Then,
    Last,
}

/// Put those that are to be asked for now in their order, and take out the ones there is no
/// room for beside those `under_way`. No more than a number are fetched at once: a long list
/// (everything an account owns in a store) would otherwise start hundreds of fetches
/// together. (Not counting those under way, 48 more were started for each group that
/// arrived, and a library of 800 games was decoded all at once, with the window standing
/// still for it.) Some places are kept for what has just been opened, so that it doesn't
/// wait for a slow server that holds up the rest. And what an account owns takes no more than
/// half of the places, so that it hasn't filled them all when a page's list arrives.
fn put_off<T>(wanted: &mut Vec<T>, under_way: usize, turn: impl Fn(&T) -> Turn) -> Vec<T> {
    const AT_ONCE: usize = 48;
    const KEPT_FREE: usize = 16;
    const LAST: usize = AT_ONCE / 2;
    wanted.sort_by_key(&turn);
    let first = wanted.iter().take_while(|one| turn(one) == Turn::First).count();
    let room = first.min((AT_ONCE + KEPT_FREE).saturating_sub(under_way)).max(AT_ONCE.saturating_sub(under_way));
    let before_last = wanted.iter().take_while(|one| turn(one) != Turn::Last).count();
    let room = room.min(LAST.saturating_sub(under_way).max(before_last));
    wanted.split_off(room.min(wanted.len()))
}

/// A picture being fetched or decoded, counted until this is dropped: also when that breaks off.
struct UnderWay(Arc<AtomicUsize>);

impl UnderWay {
    fn new(counted: &Arc<AtomicUsize>) -> UnderWay {
        counted.fetch_add(1, Ordering::SeqCst);
        UnderWay(counted.clone())
    }
}

impl Drop for UnderWay {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// What an account owns is decoded on half the processor's cores. Kept on disk from an
/// earlier visit, dozens of pictures were ready to decode at the same moment, and the
/// window, which needs a core as well, opened seconds later for it. What is shown elsewhere
/// too, or was just opened, does not wait for a turn here.
static OWNED_DECODING: LazyLock<Turns> =
    LazyLock::new(|| Turns::new(std::thread::available_parallelism().map_or(1, |cores| cores.get() / 2)));

/// So many at a time, and the others wait.
struct Turns {
    free: Mutex<usize>,
    given_back: Condvar,
}

/// One of the [`Turns`], given back when this is dropped.
struct ATurn<'a>(&'a Turns);

impl Turns {
    /// (At least one, or nobody would ever have a turn.)
    fn new(at_once: usize) -> Turns {
        Turns { free: Mutex::new(at_once.max(1)), given_back: Condvar::new() }
    }

    fn turn(&self) -> ATurn<'_> {
        let mut free = self.given_back.wait_while(self.free.lock().unwrap(), |free| *free == 0).unwrap();
        *free -= 1;
        ATurn(self)
    }
}

impl Drop for ATurn<'_> {
    fn drop(&mut self) {
        *self.0.free.lock().unwrap() += 1;
        self.0.given_back.notify_one();
    }
}

/// Give the apps shown as banners (the day's picks, a big new version, what is on
/// sale) their icons' colours, once the icons are here.
pub(crate) fn tint_banners(ui: &AppWindow) {
    let store = ui.global::<Store>();
    let tint = |cards: ModelRc<AppCard>| {
        for row in 0..cards.row_count() {
            let Some(card) = cards.row_data(row) else { continue };
            let after = tinted(card.clone());
            if after.tint != card.tint || after.tinted != card.tinted {
                cards.set_row_data(row, after);
            }
        }
    };
    tint(store.get_picks());
    for rows in [store.get_sections(), store.get_tv_rows()] {
        for section in rows.iter().filter(|section| matches!(section.look, 1..=4)) {
            tint(section.apps);
        }
    }
    let app = store.get_app();
    let after = tinted(app.clone());
    if after.tint != app.tint || after.tinted != app.tinted {
        store.set_app(after);
    }
}

/// The apps of one source that were played last, the latest first. Crumpet Market asks
/// GOG about one game at a time, so only about as many as Continue playing shows, and
/// never about one that was only installed.
fn last_played<'a>(library: &'a [InstalledApp], source: &str, most: usize) -> Vec<&'a String> {
    let mut played: Vec<_> = library.iter().filter(|app| app.last_played > 0 && app.id.starts_with(source)).collect();
    played.sort_by_key(|app| std::cmp::Reverse(app.last_played));
    played.into_iter().take(most).map(|app| &app.id).collect()
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "linux")]
    use super::svg_as_png;
    use super::{card_shape, icon_colour};
    use slint::Rgba8Pixel;

    /// A pixel's red, green, blue and how opaque it is.
    type Rgba = (u8, u8, u8, u8);

    fn icon(parts: &[(Rgba, usize)]) -> Vec<Rgba8Pixel> {
        parts.iter().flat_map(|&((r, g, b, a), n)| std::iter::repeat_n(Rgba8Pixel { r, g, b, a }, n)).collect()
    }

    #[test]
    fn a_large_cards_picture_fills_it_and_is_no_larger() {
        // A desktop's screenshot covers art of 349 by 200, whatever its own shape.
        assert_eq!(card_shape(1920, 1080, 200), (356, 200));
        assert_eq!(card_shape(1600, 1200, 200), (349, 262));
        // A phone's stands upright in it, whole.
        assert_eq!(card_shape(1080, 1920, 200), (113, 200));
        // A small one is not enlarged.
        assert_eq!(card_shape(320, 180, 200), (320, 180));
    }

    #[test]
    fn an_icon_is_known_by_the_colour_most_of_it_is() {
        // Hulu's: a green letter on black.
        let found = icon_colour(&icon(&[((0, 0, 0, 255), 700), ((28, 231, 131, 255), 300)])).unwrap();
        assert!(found.green() > found.red() && found.green() > found.blue(), "{found:?}");
        // Mostly blue with a little orange: blue.
        let found = icon_colour(&icon(&[((40, 110, 220, 255), 600), ((240, 120, 20, 255), 150)])).unwrap();
        assert!(found.blue() > found.red(), "{found:?}");
        // What cannot be seen does not count.
        let found = icon_colour(&icon(&[((240, 30, 30, 0), 900), ((30, 160, 60, 255), 100)])).unwrap();
        assert!(found.green() > found.red(), "{found:?}");
    }

    #[test]
    fn pictures_on_their_way_count_among_those_asked_for_at_once_and_what_was_opened_goes_first() {
        use super::{put_off, Turn};
        let turn = |one: &(char, usize)| match one.0 {
            'o' => Turn::First,
            'g' => Turn::Last,
            _ => Turn::Then,
        };
        let some = |what: char, many: usize| (0..many).map(move |n| (what, n));
        // Of a library of 800, 24 at first; as many as arrive after that, not 24 anew.
        let mut now: Vec<_> = some('g', 800).collect();
        assert_eq!((put_off(&mut now, 0, turn).len(), now.len()), (776, 24));
        let mut now: Vec<_> = some('g', 776).collect();
        assert_eq!((put_off(&mut now, 20, turn).len(), now.len()), (772, 4));
        assert_eq!(now, some('g', 4).collect::<Vec<_>>(), "in the order of the list");
        // Home goes before the library, and the page just opened before both.
        let mut now: Vec<_> = some('g', 40).chain(some('h', 40)).chain(some('o', 3)).collect();
        put_off(&mut now, 0, turn);
        assert_eq!(now, some('o', 3).chain(some('h', 40)).collect::<Vec<_>>());
        let mut now: Vec<_> = some('g', 40).chain(some('h', 10)).collect();
        put_off(&mut now, 0, turn);
        assert_eq!(now, some('h', 10).chain(some('g', 14)).collect::<Vec<_>>());
        // Home finds places left, also with the library's pictures on their way.
        let mut now: Vec<_> = some('g', 40).chain(some('h', 40)).collect();
        put_off(&mut now, 24, turn);
        assert_eq!(now, some('h', 24).collect::<Vec<_>>());
        // That page also where the rest is held up, by itself.
        let mut now: Vec<_> = some('h', 40).chain(some('o', 3)).collect();
        put_off(&mut now, 48, turn);
        assert_eq!(now, some('o', 3).collect::<Vec<_>>());
        let mut now: Vec<_> = some('o', 60).collect();
        put_off(&mut now, 48, turn);
        assert_eq!(now.len(), 16);
        put_off(&mut now, 64, turn);
        assert!(now.is_empty());
    }

    #[test]
    fn no_more_have_a_turn_at_once_than_there_are_and_a_turn_that_broke_off_is_given_back() {
        use super::{Arc, AtomicUsize, Ordering};
        for (asked, at_once) in [(2, 2), (0, 1)] {
            let turns: &'static super::Turns = Box::leak(Box::new(super::Turns::new(asked)));
            let broke = std::thread::spawn(|| {
                let _turn = turns.turn();
                panic!("a picture nobody can read");
            });
            assert!(broke.join().is_err());
            let (now, most) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
            let (done, all) = std::sync::mpsc::channel();
            for _ in 0..12 {
                let (now, most, done) = (now.clone(), most.clone(), done.clone());
                std::thread::spawn(move || {
                    let turn = turns.turn();
                    most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    now.fetch_sub(1, Ordering::SeqCst);
                    drop(turn);
                    let _ = done.send(());
                });
            }
            for _ in 0..12 {
                all.recv_timeout(std::time::Duration::from_secs(20)).expect("everyone has a turn in the end");
            }
            assert_eq!(most.load(Ordering::SeqCst), at_once);
        }
    }

    #[test]
    fn a_picture_is_no_longer_under_way_once_it_is_done_or_broke_off() {
        let counted = std::sync::Arc::default();
        let under_way = || std::sync::atomic::AtomicUsize::load(&counted, super::Ordering::SeqCst);
        let (done, breaks) = (super::UnderWay::new(&counted), super::UnderWay::new(&counted));
        assert_eq!(under_way(), 2);
        drop(done);
        assert_eq!(under_way(), 1);
        let broke = std::thread::spawn(move || {
            let _breaks = breaks;
            panic!("a picture nobody can read");
        });
        assert!(broke.join().is_err());
        assert_eq!(under_way(), 0);
    }

    #[test]
    fn gog_is_asked_only_of_the_games_played_last() {
        let game = |id: &str, last_played: u64| -> super::InstalledApp {
            let said = serde_json::json!({ "id": id, "name": id, "version": "1", "last_played": last_played });
            serde_json::from_value(said).unwrap()
        };
        let library = [game("gog:1", 5), game("steam:2", 9), game("gog:3", 0), game("gog:4", 8), game("gog:5", 2)];
        assert_eq!(super::last_played(&library, "gog:", 2), ["gog:4", "gog:1"]);
        assert_eq!(super::last_played(&library, "gog:", 10), ["gog:4", "gog:1", "gog:5"]);
    }

    #[test]
    fn a_games_wide_art_is_decoded_at_its_tiles_size_the_first_time() {
        use super::{decode_pixels, first_edge, Sizes};
        let dir = std::env::temp_dir().join(format!("crumpet-wide-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save = |name: &str, w: u32, h: u32| {
            let path = dir.join(name);
            image::RgbaImage::from_pixel(w, h, image::Rgba([40, 90, 200, 255])).save(&path).unwrap();
            path
        };
        // A 1080p TV: an icon is 64 across, a tile's art 240 high.
        let tv = Sizes { small: 64, top: 120, pick: 300, wide: 240, card: 252, across: 240 };
        let capsule = save("capsule.png", 616, 353);
        assert_eq!(first_edge(&capsule, tv), (240, true));
        let pixels = decode_pixels(&capsule, first_edge(&capsule, tv).0).unwrap();
        // Whole, in its own shape, and as high as the tile: never an icon stretched.
        assert_eq!((pixels.width(), pixels.height()), (419, 240));
        // A small strip from an old cache is not blown up: it is as large as it is.
        let strip = save("strip.png", 231, 87);
        assert_eq!(first_edge(&strip, tv).0, 87);
        // An icon is an icon, and a layout with no such tiles treats art as one.
        let logo = save("logo.png", 256, 256);
        assert_eq!(first_edge(&logo, tv).0, 64);
        let phone = Sizes { small: 48, top: 64, pick: 96, wide: 48, card: 172, across: 48 };
        assert_eq!(first_edge(&capsule, phone).0, 48);
        // A desk's tile is a game's art too, about 180 high: decoded at that, whole.
        let desk = Sizes { small: 44, top: 88, pick: 132, wide: 180, card: 200, across: 180 };
        assert_eq!(first_edge(&capsule, desk), (180, true));
        assert_eq!(first_edge(&logo, desk).0, 44, "an app's icon stays an icon's size");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_picture_that_arrives_late_is_put_in_the_banner_of_giveaways() {
        use slint::Model;
        let one = |id: &str| crumpet_kit::ui::Giveaway { id: id.into(), ..Default::default() };
        let given = slint::ModelRc::new(slint::VecModel::from(vec![one("epic:a"), one("epic:b")]));
        let drawn = slint::Image::from_rgba8(slint::SharedPixelBuffer::new(16, 9));
        super::repaint_given(&given, |id| if id == "epic:b" { drawn.clone() } else { slint::Image::default() });
        let across: Vec<u32> = given.iter().map(|one| one.picture.size().width).collect();
        assert_eq!(across, [0, 16]);
    }

    /// A picture that could not be had is asked for again, ever more seldom and never
    /// given up on.
    #[test]
    fn a_picture_that_failed_is_asked_for_again() {
        let waits: Vec<u64> = (1..=5).map(|failed| super::picture_again_after(failed).as_secs()).collect();
        assert_eq!(waits, [10, 60, 600, 600, 600]);
    }

    /// A small file can hold very many pixels: such a one is refused by its own word of
    /// how large it is, and one that says less than it holds by the reader's own limit.
    #[test]
    fn a_picture_with_too_many_pixels_is_not_read() {
        use super::{decode_pixels, decode_screenshot, read_picture};
        let dir = std::env::temp_dir().join(format!("crumpet-pixels-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let vast = dir.join("vast.png");
        image::GrayImage::new(7000, 7000).save(&vast).unwrap();
        assert!(std::fs::metadata(&vast).unwrap().len() < 6 * 1024 * 1024, "small enough to be fetched");
        assert!(decode_screenshot(&vast).is_none());
        assert!(read_picture(&vast).is_none());
        // A 4K screenshot is read, in 16-bit colour too; so is a long one of a page.
        for (name, wide, high) in [("4k.png", 3840, 2160), ("long.png", 1280, 7900)] {
            let path = dir.join(name);
            image::ImageBuffer::<image::Rgba<u16>, Vec<u16>>::new(wide, high).save(&path).unwrap();
            assert!(decode_screenshot(&path).is_some(), "{name}");
        }
        let logo = dir.join("logo.png");
        image::GrayImage::new(4000, 4000).save(&logo).unwrap();
        assert!(decode_pixels(&logo, 64).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn an_svg_icon_is_drawn_from_itself_alone() {
        let svg = |inside: &str| {
            let head = r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink""#;
            format!(r#"{head} width="40" height="20">{inside}</svg>"#)
        };
        let png = svg_as_png(svg(r##"<rect width="40" height="20" fill="#ff0000"/>"##).as_bytes()).unwrap();
        let drawn = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!(drawn.dimensions(), (256, 256));
        assert_eq!((drawn.get_pixel(128, 128).0, drawn.get_pixel(128, 10).0[3]), ([255, 0, 0, 255], 0));
        // A picture of the device's own, named in it, is not read.
        let there = std::env::temp_dir().join(format!("crumpet-svg-{}.png", std::process::id()));
        std::fs::write(&there, &png).unwrap();
        for file in [there.display().to_string(), format!("file://{}", there.display())] {
            let asks = svg(&format!(r#"<image width="40" height="20" xlink:href="{file}"/>"#));
            assert_eq!(svg_as_png(asks.as_bytes()), None, "{file}");
        }
        let _ = std::fs::remove_file(&there);
        assert_eq!(svg_as_png(b"<svg"), None);
    }

    #[test]
    fn a_black_and_white_icon_has_no_colour_of_its_own() {
        assert_eq!(icon_colour(&icon(&[((0, 0, 0, 255), 500), ((255, 255, 255, 255), 500)])), None);
        assert_eq!(icon_colour(&icon(&[((128, 128, 130, 255), 1000)])), None);
        assert_eq!(icon_colour(&[]), None);
    }

    #[test]
    fn a_banner_colour_is_never_too_bright_or_too_dark() {
        for pixel in [(255, 255, 0, 255), (10, 20, 90, 255), (255, 0, 200, 255), (30, 230, 130, 255)] {
            let found = icon_colour(&icon(&[(pixel, 100)])).unwrap();
            let high = found.red().max(found.green()).max(found.blue());
            assert!((100..=218).contains(&high), "{pixel:?} became {found:?}");
            // White words over it, darkened as a banner is, can be read.
            let shade = |c: u8| c as f32 / 255.0 / super::BANNER_SHADE;
            assert!(
                super::white_reads_on((shade(found.red()), shade(found.green()), shade(found.blue()))),
                "{found:?}"
            );
        }
    }
}
