//! The in-game overlays, drawn once for both platforms: where the panels go over the game, and
//! the panels themselves as pixels. Each platform only puts the pixels on screen in a window of
//! its own (`desktop::overlay` on Linux, `windows/desktop.rs` on Windows).
//!
//! Sizes are in units of the reward screen (`reward::unit`), so the panels match the cards the
//! game draws at any resolution and interface scale.

mod canvas;
mod panels;

use tiny_skia::Pixmap;

use std::cell::{Cell, RefCell};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::app::App;
use crate::compositor::Rect;
use crate::config::{PanelPosition, PinnedSide};
use crate::ocr::{relic_select, reward, riven};
use crate::pinned::PinnedList;
use crate::recommend::RelicAdvice;
use crate::services::scans::{RewardResult, RivenResult};

/// Text drawn at less than this many pixels per unit is unreadable: the panels then grow away
/// from the cards instead (in pixels of a display at 100%).
const MIN_TEXT_UNIT: f64 = 0.75;

/// The farming board's width, and its distance from the edge of the game.
const PINNED_W: f64 = 250.0;
const PINNED_MARGIN: f64 = 14.0;
/// The width of the list of relics to take.
const RELICS_W: f64 = 300.0;
/// The board has no time of its own: it stays until it is taken down.
const STAY: u32 = 30 * 24 * 3600;
/// A screenshot is taken well within this after the overlays were hidden for it.
const AFTER_CAPTURE: Duration = Duration::from_secs(3);
/// How often to look whether the game is still in front while the board is up.
const LOOK: Duration = Duration::from_secs(1);

/// Keeps a `width` x `height` box at (`x`, `y`) inside the game.
fn fit(game: Rect, width: i32, height: i32, x: i32, y: i32) -> Rect {
    let width = width.clamp(1, game.width.max(1));
    let height = height.clamp(1, game.height.max(1));
    Rect {
        x: x.clamp(game.x, game.x + game.width.max(1) - width),
        y: y.clamp(game.y, game.y + game.height.max(1) - height),
        width,
        height,
    }
}

/// Where the game is and how it is drawn.
#[derive(Clone, Copy, Debug)]
pub struct Screen {
    /// The game's window, in the window system's coordinates.
    pub game: Rect,
    /// Pixels per unit of those coordinates: 2 on a doubled Wayland desktop (logical
    /// coordinates), 1 on Windows (physical ones).
    pub display: f64,
    /// The desktop's scale (1.5 = 150%): text is never drawn smaller than readable at it.
    pub dpi: f64,
    /// The game's interface scale (EE.cfg).
    pub ui_scale: f64,
}

impl Screen {
    /// Pixels of `game` per unit of the reward screen, and the same for text, which never goes
    /// below what is readable on the display.
    fn units(&self) -> (f64, f64) {
        let u = reward::unit(self.game.width as f64, self.game.height as f64, self.ui_scale);
        (u, u.max(MIN_TEXT_UNIT * self.dpi / self.display.max(0.1)))
    }
}

/// An overlay ready to show: where its window goes and what it shows. `rect` is in the
/// coordinates the game's rect was given in; `pixels` may be larger by the display scale.
pub struct Drawn {
    pub rect: Rect,
    pub pixels: Pixmap,
    /// Pixels per unit of `rect` (`Screen::display`); always 1 on Windows.
    #[cfg_attr(windows, allow(dead_code))]
    pub scale: f64,
}

/// One overlay window on a platform: it shows drawn pixels where they belong, and hides.
pub trait Presenter {
    fn visible(&self) -> bool;
    /// Shows `drawn`, taken down after `secs` seconds.
    fn show(&self, drawn: &Drawn, secs: u32);
    /// New pixels for a panel that is up (a price arrived); it keeps its time.
    fn update(&self, drawn: &Drawn);
    fn hide(&self);
}

/// The overlays and when they show, the same on every platform. `screen` says where the
/// game is, for an interface scale.
pub struct Overlays<P: Presenter> {
    pub state: Arc<App>,
    pub strip: P,
    pub riven: P,
    /// The relics to take, over the relic selection screen.
    pub relics: P,
    pub screen: Box<dyn Fn(f64) -> Screen>,
    pub pinned: P,
    /// The game runs, but another window is in front of it.
    pub away: fn() -> bool,
    pub board: Board,
}

/// The farming board while it is up, seen or not.
#[derive(Default)]
pub struct Board {
    list: RefCell<Option<Arc<PinnedList>>>,
    /// Hidden for a screenshot until then.
    back_at: Cell<Option<Instant>>,
    /// When to look next.
    look_at: Cell<Option<Instant>>,
}

impl<P: Presenter> Overlays<P> {
    fn ui_scale(&self) -> f64 {
        self.state.ui_scales().first().copied().unwrap_or(1.0)
    }

    /// The price panels for a reward screen. `fresh` is false for a later reading of the same
    /// screen (more names, prices): it updates panels that are up and never brings back ones
    /// taken down with their screen.
    pub fn show_rewards(&self, r: &RewardResult, fresh: bool) {
        if !self.state.settings().overlay_enabled || (r.items.is_empty() && r.error.is_none()) {
            return;
        }
        self.put_rewards(r, fresh);
    }

    /// The sample panels, shown even with the reward overlay switched off.
    pub fn show_test(&self) {
        self.put_rewards(&RewardResult::sample(self.ui_scale()), true);
    }

    fn put_rewards(&self, r: &RewardResult, fresh: bool) {
        if !fresh && !self.strip.visible() {
            return;
        }
        let s = self.state.settings();
        let screen = (self.screen)(r.scale.unwrap_or_else(|| self.ui_scale()));
        let drawn = rewards(r, screen, s.overlay_position == PanelPosition::Above);
        if fresh {
            self.strip.show(&drawn, s.overlay_seconds.max(4));
        } else {
            self.strip.update(&drawn);
        }
    }

    /// The grades beside the riven card. `fresh` is false when only the market listings
    /// arrived, which must not bring back a panel that has timed out. With `stay` the panel has no
    /// time of its own: it goes with its card (`hide_riven`).
    pub fn show_riven(&self, r: &RivenResult, fresh: bool, stay: bool) {
        if !fresh && !self.riven.visible() {
            return;
        }
        let drawn = riven(r, (self.screen)(self.ui_scale()));
        if fresh {
            let secs = if stay { STAY } else { self.state.settings().riven_overlay_seconds.max(5) };
            self.riven.show(&drawn, secs);
        } else {
            self.riven.update(&drawn);
        }
    }

    /// The riven card has left the screen.
    pub fn hide_riven(&self) {
        self.riven.hide();
    }

    /// The relics to take, at the side of the relic selection screen, or none any more. The
    /// farming board gives way when it is at the same side.
    pub fn show_relics(&self, advice: Option<&RelicAdvice>) {
        match advice {
            Some(a) => {
                let drawn = relics(a, (self.screen)(self.ui_scale()), self.state.settings().relic_side);
                if self.relics.visible() {
                    self.relics.update(&drawn);
                } else {
                    self.relics.show(&drawn, STAY);
                }
            }
            None => self.relics.hide(),
        }
        if self.board.list.borrow().is_some() && self.board.back_at.get().is_none() {
            self.look(Instant::now());
        }
    }

    /// The reward screen has closed: its prices are of no use any more.
    pub fn hide_rewards(&self) {
        self.strip.hide();
    }

    /// Takes everything down for a screenshot. The farming board comes back by itself (`tick`).
    pub fn hide_all(&self) {
        self.strip.hide();
        self.riven.hide();
        self.relics.hide();
        self.pinned.hide();
        if self.board.list.borrow().is_some() {
            let back = Instant::now() + AFTER_CAPTURE;
            self.board.back_at.set(Some(back));
            self.board.look_at.set(Some(back));
        }
    }

    /// The farming board: up and brought up to date, or taken down.
    pub fn show_pinned(&self, list: Option<Arc<PinnedList>>) {
        let gone = list.is_none();
        *self.board.list.borrow_mut() = list;
        if gone {
            self.board.back_at.set(None);
            self.board.look_at.set(None);
            self.pinned.hide();
            return;
        }
        // Hidden for a screenshot, it comes back with the new list.
        if self.board.back_at.get().is_none() {
            if self.pinned.visible() {
                self.draw_pinned(|p, drawn| p.update(drawn));
            }
            self.look(Instant::now());
        }
    }

    /// When `tick` wants to be called next; `None` while the board is not up.
    #[cfg_attr(unix, allow(dead_code))]
    pub fn next_tick(&self) -> Option<Instant> {
        self.board.look_at.get()
    }

    /// Hides the board while another window is in front of the game, and brings it back.
    pub fn tick(&self, now: Instant) {
        if self.board.look_at.get().is_some_and(|t| now >= t) {
            self.board.back_at.set(None);
            self.look(now);
        }
    }

    fn look(&self, now: Instant) {
        self.board.look_at.set(Some(now + LOOK));
        let s = self.state.settings();
        let covered = self.relics.visible() && s.relic_side == s.pinned_side;
        if covered || (self.away)() {
            self.pinned.hide();
        } else if !self.pinned.visible() {
            self.draw_pinned(|p, drawn| p.show(drawn, STAY));
        }
    }

    fn draw_pinned(&self, put: impl Fn(&P, &Drawn)) {
        if let Some(list) = self.board.list.borrow().as_ref() {
            put(&self.pinned, &pinned(list, (self.screen)(self.ui_scale()), self.state.settings().pinned_side));
        }
    }
}

/// The price panels: one under (or above) each card, as the game draws the cards at the scale
/// they were found at; names found without cards get as many panels where that many cards would
/// be, and a message one wide panel in the middle.
///
pub fn rewards(r: &RewardResult, screen: Screen, above: bool) -> Drawn {
    let Screen { game, display, .. } = screen;
    let cards = if r.items.is_empty() { 0 } else { r.cards.unwrap_or(r.items.len()).max(1) };
    let (u, text_u) = screen.units();
    let g = (game.x as f64, game.y as f64, game.width as f64, game.height as f64);
    let places = reward::panel_places(cards, above);
    // As tall as the tallest panel's content (a name on two lines), never less than usual.
    // Measured at one pixel per unit, so a doubled display gets the same window with more pixels
    // in it: the one-pixel edges would otherwise count half as much there, and round differently.
    // Drawn larger, the content never needs more: text scales with the display, the edges do not.
    let widths: Vec<f32> = places.iter().map(|p| (p.width * u) as f32).collect();
    let needed = panels::rewards_height(r, &widths, text_u as f32) as f64;
    let h = (reward::PANEL_H * text_u).max(needed);
    let rects: Vec<[f64; 4]> = places.iter().map(|p| reward::panel_rect(p, g, u, h)).collect();
    let x0 = rects.iter().map(|r| r[0]).fold(f64::INFINITY, f64::min);
    let y0 = rects.iter().map(|r| r[1]).fold(f64::INFINITY, f64::min);
    let x1 = rects.iter().map(|r| r[0] + r[2]).fold(f64::NEG_INFINITY, f64::max);
    let y1 = rects.iter().map(|r| r[1] + r[3]).fold(f64::NEG_INFINITY, f64::max);
    let rect = fit(game, (x1 - x0).ceil() as i32, (y1 - y0).ceil() as i32, x0.round() as i32, y0.round() as i32);
    // Kept inside the game, the window may have moved; the panels move with it. In pixels.
    let boxes: Vec<[f32; 4]> = rects
        .iter()
        .map(|b| {
            let px = |v: f64| (v * display) as f32;
            [px(b[0] - x0), px(b[1] - y0), px(b[2]), px(b[3])]
        })
        .collect();
    let size = ((rect.width as f64 * display).round() as u32, (rect.height as f64 * display).round() as u32);
    let pixels = panels::rewards(r, size, &boxes, (text_u * display) as f32);
    Drawn { rect, pixels, scale: display }
}

/// The grades beside the riven card, which the game draws in the middle of the screen, sized with
/// the card like the price panels.
pub fn riven(r: &RivenResult, screen: Screen) -> Drawn {
    let Screen { game, display, .. } = screen;
    let (u, text_u) = screen.units();
    // Never wider or taller than the game, so the pixels and the window keep the same size.
    let width = (riven::PANEL_W * text_u).min(game.width.max(1) as f64);
    let max_height = (game.height.max(1) as f64 * display).round() as u32;
    let pixels = panels::riven(r, (width * display).round() as u32, max_height, (text_u * display) as f32);
    let height = (pixels.height() as f64 / display).round() as i32;
    // Beside the card, clear of the "fits in" box further right.
    let x = (game.x as f64 + game.width as f64 / 2.0 + (riven::CARD_HALF_W + riven::PANEL_GAP) * u).round() as i32;
    let y = (game.y as f64 + game.height as f64 / 2.0 - riven::PANEL_TOP * u).round() as i32;
    Drawn { rect: fit(game, width.round() as i32, height, x, y), pixels, scale: display }
}

/// The farming board at an edge of the game, halfway up: clear of the minimap, the health and the
/// abilities in the corners, and of the reward and riven cards in the middle.
pub fn pinned(list: &PinnedList, screen: Screen, side: PinnedSide) -> Drawn {
    let Screen { game, display, .. } = screen;
    let (_, text_u) = screen.units();
    let width = (PINNED_W * text_u).min(game.width.max(1) as f64);
    let max_height = (game.height.max(1) as f64 * display).round() as u32;
    let pixels = panels::pinned(list, (width * display).round() as u32, max_height, (text_u * display) as f32);
    let height = (pixels.height() as f64 / display).round() as i32;
    let margin = PINNED_MARGIN * text_u;
    let x = match side {
        PinnedSide::Left => game.x as f64 + margin,
        PinnedSide::Right => (game.x + game.width) as f64 - margin - width,
    };
    let y = game.y + (game.height - height) / 2;
    Drawn { rect: fit(game, width.round() as i32, height, x.round() as i32, y), pixels, scale: display }
}

/// The relics to take, at an edge of the game: halfway up on the right; on the left under the
/// screen's heading, which is read again and again while the list is up.
pub fn relics(advice: &RelicAdvice, screen: Screen, side: PinnedSide) -> Drawn {
    let Screen { game, display, .. } = screen;
    let (_, text_u) = screen.units();
    let width = (RELICS_W * text_u).min(game.width.max(1) as f64 / 2.0);
    let margin = PINNED_MARGIN * text_u;
    let top = match side {
        PinnedSide::Left => (game.height as f64 * relic_select::HEADING.1).ceil(),
        PinnedSide::Right => 0.0,
    };
    let room = (game.height as f64 - top).max(1.0);
    let pixels = panels::relics(
        advice,
        (width * display).round() as u32,
        (room * display).floor() as u32,
        (text_u * display) as f32,
    );
    let height = (pixels.height() as f64 / display).floor() as i32;
    let x = match side {
        PinnedSide::Left => game.x as f64 + margin,
        PinnedSide::Right => (game.x + game.width) as f64 - margin - width,
    };
    let y = game.y + ((game.height - height) / 2).max(top as i32);
    Drawn { rect: fit(game, width.round() as i32, height, x.round() as i32, y), pixels, scale: display }
}

/// How the panels look with made-up values, for the screenshots and the tests.
#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::scans::RewardResult;

    fn at(game: Rect, display: f64, ui_scale: f64) -> Screen {
        Screen { game, display, dpi: display, ui_scale }
    }

    fn ink(p: &Pixmap) -> usize {
        p.pixels().iter().filter(|c| c.alpha() > 0).count()
    }

    #[test]
    fn overlays_stay_inside_the_game_on_small_and_offset_screens() {
        let game = Rect { x: -1600, y: 200, width: 400, height: 300 };
        assert_eq!(fit(game, 1000, 168, -2000, 500), Rect { x: -1600, y: 332, width: 400, height: 168 });
        assert_eq!(fit(game, 470, 600, 0, -100), Rect { x: -1600, y: 200, width: 400, height: 300 });
    }

    #[test]
    fn panels_sit_under_the_cards_inside_the_game() {
        let game = Rect { x: 1920, y: 0, width: 2560, height: 1440 };
        let d = rewards(&RewardResult::sample(0.85), at(game, 1.0, 0.85), false);
        assert!(d.rect.x >= game.x && d.rect.x + d.rect.width <= game.x + game.width);
        assert!(d.rect.y >= game.y && d.rect.y + d.rect.height <= game.y + game.height);
        assert_eq!((d.pixels.width() as i32, d.pixels.height() as i32), (d.rect.width, d.rect.height));
        assert!(ink(&d.pixels) > d.pixels.width() as usize * d.pixels.height() as usize / 2, "four filled panels");
        // A doubled display draws twice the pixels for the same place.
        let hidpi = rewards(&RewardResult::sample(0.85), at(game, 2.0, 0.85), false);
        assert_eq!(hidpi.rect, d.rect);
        assert_eq!(hidpi.pixels.width(), 2 * d.pixels.width());
    }

    #[test]
    fn panels_pushed_into_the_game_move_with_their_window() {
        // Above the cards at 125%, the middle panel would start above the screen: the window is
        // moved down, and the panels must come along whole, not be cut at its top.
        let game = Rect { x: 0, y: 0, width: 1920, height: 1080 };
        let mut three = RewardResult::sample(1.25);
        three.items.truncate(3);
        three.cards = Some(3);
        let d = rewards(&three, at(game, 1.0, 1.25), true);
        assert_eq!(d.rect.y, 0);
        let row =
            |y: u32| (0..d.pixels.width()).filter(|&x| d.pixels.pixel(x, y).is_some_and(|p| p.alpha() > 0)).count();
        assert!(row(1) > 0, "the top of the highest panel is in the picture");
        assert!(row(d.pixels.height() - 2) > 0, "the bottom of the lowest one too");
    }

    #[test]
    fn odd_names_and_long_messages_draw_whole() {
        // Narrow panels (150% desktop, 70% interface, above the cards) and names with odd spacing,
        // other scripts, a first word wider than the room beside BEST, and none at all.
        let screen =
            Screen { game: Rect { x: 0, y: 0, width: 1920, height: 1080 }, display: 1.0, dpi: 1.5, ui_scale: 0.7 };
        for name in [
            "  Ash  Prime\u{a0}Systems ",
            "É É\u{a0}É",
            "Sevagoth Prime Systems Blueprint",
            "",
            "Supercalifragilisticexpialidocious",
        ] {
            let mut r = RewardResult::sample(0.7);
            r.items[1].name = name.into();
            r.best = Some(name.into());
            let d = rewards(&r, screen, true);
            assert!(ink(&d.pixels) > 0, "{name:?}");
        }
        let long = "No screenshot tool found. Install grim (Hyprland, Sway), spectacle (KDE), gnome-screenshot, maim or scrot.";
        let msg = RewardResult { error: Some(long.into()), ..Default::default() };
        let d = rewards(&msg, Screen { ui_scale: 0.5, ..screen }, false);
        let lowest = (0..d.pixels.height())
            .rev()
            .find(|&y| (0..d.pixels.width()).any(|x| d.pixels.pixel(x, y).is_some_and(|p| p.alpha() > 0)));
        assert_eq!(lowest, Some(d.pixels.height() - 1), "the message panel is as tall as its text");
    }

    #[test]
    fn a_message_gets_one_panel_and_a_riven_its_own_height() {
        let game = Rect { x: 0, y: 0, width: 1920, height: 1080 };
        let msg = RewardResult { error: Some("No reward names recognized.".into()), ..Default::default() };
        let d = rewards(&msg, at(game, 1.0, 1.0), false);
        assert!(ink(&d.pixels) > 0);
        let riv = RivenResult {
            weapon: Some("Sobek".into()),
            error: Some("Could not read the card.".into()),
            ..Default::default()
        };
        let d = riven(&riv, at(game, 1.0, 1.0));
        assert!(d.rect.x + d.rect.width <= 1920 && d.rect.height > 40, "{:?}", d.rect);
    }

    #[test]
    fn a_compared_riven_stays_beside_its_card_and_inside_the_game() {
        // The watch on the cycling screen reads the card with the panel up: it must never cover it.
        for (w, h, dpi) in [(1920, 1080, 1.0), (1920, 1080, 2.0), (2560, 1440, 1.0), (1280, 720, 1.0), (1024, 768, 1.0)]
        {
            for ui_scale in [0.5, 0.85, 1.0, 1.25] {
                let screen = Screen { game: Rect { x: 0, y: 0, width: w, height: h }, display: 1.0, dpi, ui_scale };
                let loading = RivenResult { loading: true, ..Default::default() };
                for r in [panels::sample_cycled(), loading] {
                    let d = riven(&r, screen);
                    let card = riven::card_box(w as usize, h as usize, ui_scale).unwrap();
                    assert!(d.rect.x as usize >= card.2, "{w}x{h} at {ui_scale}: {:?} over {card:?}", d.rect);
                    assert!(d.rect.y >= 0 && d.rect.y + d.rect.height <= h, "{w}x{h} at {ui_scale}: {:?}", d.rect);
                }
            }
        }
    }

    #[test]
    fn the_relic_list_stays_inside_the_game_and_off_the_heading() {
        for (w, h, dpi) in [(1920, 1080, 1.0), (2560, 1440, 1.0), (3440, 1440, 1.5), (1280, 720, 1.0), (1024, 768, 2.0)]
        {
            let game = Rect { x: 100, y: 50, width: w, height: h };
            let screen = Screen { game, display: 1.0, dpi, ui_scale: 1.0 };
            for side in [PinnedSide::Left, PinnedSide::Right] {
                let r = relics(&crate::recommend::sample(), screen, side).rect;
                assert!(r.x >= game.x && r.x + r.width <= game.x + w, "{w}x{h}: {r:?}");
                assert!(r.y >= game.y && r.y + r.height <= game.y + h, "{w}x{h}: {r:?}");
                let right_of = (r.x - game.x) as f64 >= w as f64 * relic_select::HEADING.0;
                let below = (r.y - game.y) as f64 >= (h as f64 * relic_select::HEADING.1).floor();
                assert!(right_of || below, "{w}x{h}: {r:?} covers the heading");
            }
        }
        let none = RelicAdvice { message: Some("You hold no Axi relics.".into()), ..Default::default() };
        assert!(
            ink(&relics(&none, at(Rect { x: 0, y: 0, width: 1920, height: 1080 }, 1.0, 1.0), PinnedSide::Right).pixels)
                > 0
        );
    }

    #[test]
    fn the_farming_board_sits_at_its_edge_clear_of_the_cards() {
        for (w, h) in [(1920, 1080), (2560, 1440), (3440, 1440)] {
            let game = Rect { x: 100, y: 50, width: w, height: h };
            let list = crate::pinned::sample();
            let right = pinned(&list, at(game, 1.0, 1.0), PinnedSide::Right);
            let left = pinned(&list, at(game, 1.0, 1.0), PinnedSide::Left);
            assert!(right.rect.x + right.rect.width < game.x + game.width && left.rect.x > game.x);
            assert_eq!(right.pixels.height() as i32, right.rect.height, "drawn whole");
            assert!(right.rect.height < h * 2 / 3, "{:?}", right.rect);
            let cards = rewards(&RewardResult::sample(1.0), at(game, 1.0, 1.0), false).rect;
            assert!(cards.x + cards.width < right.rect.x && left.rect.x + left.rect.width < cards.x);
        }
        let say = PinnedList { message: Some("Nothing is pinned yet."), ..Default::default() };
        let small = Rect { x: 0, y: 0, width: 200, height: 40 };
        assert!(ink(&pinned(&say, at(small, 1.0, 1.0), PinnedSide::Right).pixels) > 0);
    }

    /// `WFP_OVERLAY_SHOTS=dir cargo test overlay -- --ignored` writes the panels as PNGs to look at.
    #[test]
    #[ignore]
    fn write_shots() {
        let dir = std::path::PathBuf::from(std::env::var("WFP_OVERLAY_SHOTS").unwrap());
        let game = Rect { x: 0, y: 0, width: 2560, height: 1440 };
        let mut r = RewardResult::sample(0.85);
        r.items[1].name = "Braton Prime Barrel with a name long enough to be cut".into();
        rewards(&r, at(game, 1.0, 0.85), false).pixels.save_png(dir.join("rewards.png")).unwrap();
        rewards(&r, at(Rect { x: 0, y: 0, width: 1280, height: 720 }, 1.0, 1.0), false)
            .pixels
            .save_png(dir.join("rewards-small.png"))
            .unwrap();
        let msg = RewardResult {
            error: Some("No reward names recognized on this screen, try again".into()),
            ..Default::default()
        };
        rewards(&msg, at(game, 1.0, 0.85), false).pixels.save_png(dir.join("message.png")).unwrap();
        riven(&panels::sample_riven(), at(game, 1.0, 0.85)).pixels.save_png(dir.join("riven.png")).unwrap();
        riven(&panels::sample_cycled(), at(game, 1.0, 0.85)).pixels.save_png(dir.join("riven-cycled.png")).unwrap();
        let loading = RivenResult { loading: true, ..Default::default() };
        riven(&loading, at(game, 1.0, 0.85)).pixels.save_png(dir.join("riven-loading.png")).unwrap();
        let next = RivenResult { loading: true, ..panels::sample_cycled() };
        riven(&next, at(game, 1.0, 0.85)).pixels.save_png(dir.join("riven-next.png")).unwrap();
        relics(&crate::recommend::sample(), at(game, 1.0, 1.0), PinnedSide::Right)
            .pixels
            .save_png(dir.join("relics.png"))
            .unwrap();
        pinned(&crate::pinned::sample(), at(game, 1.0, 0.85), PinnedSide::Right)
            .pixels
            .save_png(dir.join("pinned.png"))
            .unwrap();
        // Narrow: a 150% desktop at a 70% interface, panels above the cards.
        let wide =
            Screen { game: Rect { x: 0, y: 0, width: 1920, height: 1080 }, display: 1.0, dpi: 1.5, ui_scale: 0.7 };
        rewards(&RewardResult::sample(0.7), wide, true).pixels.save_png(dir.join("narrow.png")).unwrap();
    }
}
