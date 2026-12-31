//! The overlays' look: the price panel under each reward card, the riven grades, the farming board
//! and the relics to take.
//! Sizes are multiples of `u`, the pixels per unit of the reward screen, so they grow with it.

use tiny_skia::Pixmap;

use super::canvas::{self, Canvas, Colour, Face, Style};
use crate::pinned::PinnedList;
use crate::recommend::{RelicAdvice, RelicChoice};
use crate::rivens::Graded;
use crate::services::scans::{RewardItem, RewardResult, RivenBefore, RivenResult};

const NOTHING_READ: &str = "No reward names recognized.";
// The window's palette (web/src/app.css): panels like its cards, a dark blue that is softer than
// black and leaves the colours that mean something their contrast, and the best pick in gold, the
// one colour that means "this one". Panels have no outline: the best one's gold edge is the only one.
const PANEL: Colour = Colour(19, 26, 45, 0.95);
/// The riven panel is read closely, over a bright and moving scene: darker, and hardly see-through.
const PANEL_RIVEN: Colour = Colour(11, 15, 28, 0.98);
const PANEL_BEST: Colour = Colour(42, 38, 40, 0.97);
const RULE: Colour = Colour(169, 179, 204, 0.16);
const CHIP: Colour = Colour::hex(0x303d60);
const NOW: Colour = Colour::hex(0xf1c365);
const NAME: Colour = Colour::hex(0xe6eaf4);
const INK: Colour = Colour::hex(0x2a1d05);
const PLAT: Colour = Colour::hex(0xfffdf7);
const NONE: Colour = Colour::hex(0xb1bbd4);
const DUCATS: Colour = Colour::hex(0xe6eaf4);
const MUTED: Colour = Colour::hex(0xc3cce0);
const NEEDED: Colour = Colour::hex(0x8cc9ff);
const NEEDED_BG: Colour = Colour(140, 201, 255, 0.18);
const DONE: Colour = Colour::hex(0x8fddb0);
const ERROR: Colour = Colour::hex(0xff9d8d);
const RIVEN: Colour = Colour::hex(0xc5b0ff);
const WEAPON: Colour = Colour::hex(0xfffdf7);
const STAT: Colour = Colour::hex(0xfffdf7);
const DARK: Colour = Colour::hex(0x0c1120);
/// The corner of a panel and of the tags in it, in units: small and tight, like the window's boxes.
const CORNER: f32 = 6.0;
const TAG_CORNER: f32 = 4.0;

fn grade_colour(grade: &str) -> Colour {
    match grade.chars().next() {
        Some('A') => DONE,
        Some('B') => NOW,
        _ => ERROR,
    }
}

/// Text placed in a row `h` high from `top`, centred in it as GTK centres a label.
fn baseline(style: Style, top: f32, h: f32) -> f32 {
    top + (h - style.line()) / 2.0 + style.ascent()
}

/// A panel's box: the background, its outline if it has one, and the inside left for content.
fn frame(c: &mut Canvas, b: [f32; 4], u: f32, fill: Colour, edge: Option<Colour>) -> [f32; 4] {
    let [x, y, w, h] = b;
    c.fill(x, y, w, h, CORNER * u, fill);
    if let Some(edge) = edge {
        c.outline(x, y, w, h, CORNER * u, edge);
    }
    [x + 1.0 + 10.0 * u, y + 1.0 + 7.0 * u, w - 2.0 - 20.0 * u, h - 2.0 - 14.0 * u]
}

// ---------------------------------------------------------------- the price panels

/// The price panels in a window `size` pixels big, one in each of `boxes` (x, y, width, height).
pub fn rewards(r: &RewardResult, size: (u32, u32), boxes: &[[f32; 4]], u: f32) -> Pixmap {
    let mut c = Canvas::new(size.0, size.1);
    if r.items.is_empty() {
        if let Some(&b) = boxes.first() {
            message(&mut c, b, u, r.error.as_deref().unwrap_or(NOTHING_READ));
        }
    } else {
        for (k, &b) in boxes.iter().enumerate() {
            // Items read without cards are in order; a card read without a name stays empty.
            let item = r.items.iter().enumerate().find(|(i, it)| it.slot.unwrap_or(*i) == k).map(|(_, it)| it);
            if let Some(it) = item {
                item_panel(&mut c, b, u, it, r.best.as_deref() == Some(it.name.as_str()));
            }
        }
    }
    c.pixmap
}

/// One card's panel: the name it was read as (so a misread shows itself), the platinum it
/// fetches, its ducats, and how many are owned, needed and whether it is vaulted.
/// Where its content ends, so a dry run measures how tall it has to be.
fn item_panel(c: &mut Canvas, b: [f32; 4], u: f32, it: &RewardItem, best: bool) -> f32 {
    let (fill, edge) = if best { (PANEL_BEST, Some(NOW)) } else { (PANEL, None) };
    let [x, mut y, w, _] = frame(c, b, u, fill, edge);

    // The name, and "Best" at the right.
    let name = Style::new(Face::Label, 14.5 * u, NAME);
    let tag = Style::new(Face::Display, 12.0 * u, INK);
    let tag_w = if best { tag.width("Best") + 14.0 * u } else { 0.0 };
    let h = if best { name.line().max(tag.line()) } else { name.line() };
    let room = w - if best { tag_w + 6.0 * u } else { 0.0 };
    // The whole name matters (it shows a misread): a second line before an ellipsis.
    let lines = name.wrap(&it.name, room);
    let first = lines.first().cloned().unwrap_or_default();
    let mut rest = lines.get(1..).unwrap_or_default().join(" ");
    // A first word wider than the room beside "Best": the whole name goes below instead.
    let first = if name.fit(&first, room).is_empty() {
        rest = lines.join(" ");
        String::new()
    } else {
        first
    };
    c.text(name, x, baseline(name, y, h), &name.fit(&first, room));
    if best {
        let tx = x + w - tag_w;
        let ty = y + (h - tag.line()) / 2.0;
        c.fill(tx, ty, tag_w, tag.line(), TAG_CORNER * u, NOW);
        c.text(tag, tx + 7.0 * u, ty + tag.ascent(), "Best");
    }
    y += h;
    if !rest.is_empty() {
        c.text(name, x, y + name.ascent(), &name.fit(&rest, w));
        y += name.line();
    }

    // Platinum on the left, ducats on the right. In a narrow panel the price gets smaller
    // before the two can meet, and the ducats give way if even that is not enough.
    let price_text = it.price.map_or("–".to_string(), |p| p.to_string());
    let plat_px = (20.0 * u).round() as u32;
    let plat = canvas::icon("platinum", plat_px);
    let plat_w = plat.as_ref().map_or(0.0, |i| i.width() as f32 + 4.0 * u);
    let ducat_style = Style::new(Face::Label, 16.0 * u, DUCATS);
    let ducat_text = it.ducats.filter(|d| *d > 0).map(|d| d.to_string());
    let ducat_icon = ducat_text.as_ref().and_then(|_| canvas::icon("ducats", (16.0 * u).round() as u32));
    let ducats_w = ducat_text.as_ref().map_or(0.0, |t| {
        ducat_style.width(t) + ducat_icon.as_ref().map_or(0.0, |i| i.width() as f32 + 3.0 * u) + 6.0 * u
    });
    let colour = if it.price.is_some() { PLAT } else { NONE };
    let mut price = Style::new(Face::Display, 27.0 * u, colour);
    let room = w - plat_w - ducats_w;
    if price.width(&price_text) > room {
        let px = (price.px * room / price.width(&price_text).max(1.0)).max(16.0 * u);
        price = Style::new(Face::Display, px, colour);
    }
    let show_ducats = plat_w + price.width(&price_text) + ducats_w <= w;
    let h = Style::new(Face::Display, 27.0 * u, colour).line().max(plat_px as f32);
    let mut px = x;
    if let Some(icon) = &plat {
        c.picture(icon, px, y + (h - icon.height() as f32) / 2.0);
        px += plat_w;
    }
    c.text(price, px, baseline(price, y, h), &price.fit(&price_text, w - plat_w));
    if let (Some(text), true) = (&ducat_text, show_ducats) {
        let mut dx = x + w - ducat_style.width(text);
        c.text(ducat_style, dx, baseline(ducat_style, y, h), text);
        if let Some(icon) = &ducat_icon {
            dx -= icon.width() as f32 + 3.0 * u;
            c.picture(icon, dx, y + (h - icon.height() as f32) / 2.0);
        }
    }
    y += h;

    // "2 owned", then a tag each for "needed" and "vaulted"; in a narrow panel shorter words, and
    // the count alone if even those do not fit.
    let plain = Style::new(Face::Text, 13.0 * u, MUTED);
    let owned = format!("{} owned", it.have);
    let tag = |colour| Style::new(Face::Label, 12.0 * u, colour);
    let (pad, gap) = (6.0 * u, 4.0 * u);
    let tags = |short: bool| {
        let mut out: Vec<(Style, Colour, &str)> = vec![];
        if it.needed > it.have {
            out.push((tag(NEEDED), NEEDED_BG, if short { "need" } else { "needed" }));
        }
        if it.vaulted == Some(true) {
            out.push((tag(NAME), CHIP, if short { "vault" } else { "vaulted" }));
        }
        out
    };
    let width = |tags: &[(Style, Colour, &str)]| tags.iter().map(|(s, _, t)| s.width(t) + 2.0 * pad + gap).sum::<f32>();
    let line = plain.line() + 2.0 * u;
    let room = w - plain.width(&owned) - gap;
    let shown = [tags(false), tags(true)].into_iter().find(|t| width(t) <= room);
    c.text(plain, x, baseline(plain, y, line), &plain.fit(&owned, w));
    let mut px = x + w;
    for (style, fill, text) in shown.unwrap_or_default().iter().rev() {
        let tag_w = style.width(text) + 2.0 * pad;
        px -= tag_w;
        c.fill(px, y, tag_w, line, TAG_CORNER * u, *fill);
        c.text(*style, px + pad, baseline(*style, y, line), text);
        px -= gap;
    }
    y + line
}

/// How tall the price panels have to be, `widths` wide (pixels), so every one shows all it has:
/// the tallest one's height, for all of them alike.
pub fn rewards_height(r: &RewardResult, widths: &[f32], u: f32) -> f32 {
    if r.items.is_empty() {
        let text = r.error.as_deref().unwrap_or(NOTHING_READ);
        return widths
            .first()
            .map_or(0.0, |&w| message(&mut Canvas::measure(), [0.0, 0.0, w, 0.0], u, text) + 7.0 * u + 1.0);
    }
    let mut tallest: f32 = 0.0;
    for (k, &w) in widths.iter().enumerate() {
        let item = r.items.iter().enumerate().find(|(i, it)| it.slot.unwrap_or(*i) == k).map(|(_, it)| it);
        if let Some(it) = item {
            let end = item_panel(
                &mut Canvas::measure(),
                [0.0, 0.0, w, 0.0],
                u,
                it,
                r.best.as_deref() == Some(it.name.as_str()),
            );
            tallest = tallest.max(end + 7.0 * u + 1.0);
        }
    }
    tallest
}

/// A message in place of the panels: why nothing was recognised.
/// Where its text ends.
fn message(c: &mut Canvas, b: [f32; 4], u: f32, text: &str) -> f32 {
    let [x, mut y, w, _] = frame(c, b, u, PANEL, None);
    let title = Style::new(Face::Label, 14.5 * u, NAME);
    c.text(title, x, y + title.ascent(), "Reward scan");
    y += title.line() + 2.0;
    let body = Style::new(Face::Text, 13.0 * u, ERROR);
    for line in body.wrap(text, w) {
        c.text(body, x, y + body.ascent(), &line);
        y += body.line();
    }
    y
}

// ---------------------------------------------------------------- the riven panel

/// The riven panel, `width` pixels wide and as tall as what it shows.
/// Taller than `max_height` it is cut off (a very small game window).
pub fn riven(r: &RivenResult, width: u32, max_height: u32, u: f32) -> Pixmap {
    // Laid out once without drawing to learn its height, then drawn.
    let pic = r.image.as_deref().and_then(|url| canvas::art(url, (40.0 * u).round() as u32));
    let height = riven_into(&mut Canvas::measure(), r, pic.as_ref(), width as f32, None, u);
    let height = height.min(max_height as f32);
    let mut c = Canvas::new(width, height.ceil() as u32);
    riven_into(&mut c, r, pic.as_ref(), width as f32, Some(height), u);
    c.pixmap
}

/// Draws the panel `w` wide (the background only when its `height` is known); its height.
fn riven_into(c: &mut Canvas, r: &RivenResult, pic: Option<&Pixmap>, w: f32, height: Option<f32>, u: f32) -> f32 {
    if let Some(h) = height {
        c.fill(0.0, 0.0, w, h, CORNER * u, PANEL_RIVEN);
    }
    let pad = 14.0 * u;
    let x = 1.0 + pad;
    let iw = w - 2.0 - 2.0 * pad;
    let gap = 7.0 * u;
    let mut y = 1.0 + pad;

    // The weapon's picture and name, what was read, and the overall grade.
    let weapon = Style::new(Face::Display, 25.0 * u, WEAPON);
    let sub = Style::new(Face::Label, 15.5 * u, RIVEN);
    let badge = Style::new(Face::Display, 25.0 * u, DARK);
    let pic_w = pic.map_or(0.0, |p| p.width() as f32 + 8.0 * u);
    // The last roll's grade would pass for the one being read.
    let overall = r.overall.filter(|_| !r.loading);
    let badge_w = overall.map_or(0.0, |g| badge.width(g) + 14.0 * u);
    let h = (weapon.line() + sub.line()).max(pic.map_or(0.0, |p| p.height() as f32)).max(badge.line());
    if let Some(p) = pic {
        c.picture(p, x, y + (h - p.height() as f32) / 2.0);
    }
    let names = iw - pic_w - if badge_w > 0.0 { badge_w + 8.0 * u } else { 0.0 };
    c.text(weapon, x + pic_w, y + weapon.ascent(), &weapon.fit(r.weapon.as_deref().unwrap_or("Riven"), names));
    c.text(sub, x + pic_w, y + weapon.line() + sub.ascent(), &sub.fit(&summary(r), names));
    if let Some(grade) = overall {
        let bx = x + iw - badge_w;
        let by = y + (h - badge.line()) / 2.0;
        c.fill(bx, by, badge_w, badge.line(), TAG_CORNER * u, grade_colour(grade));
        c.text(badge, bx + 7.0 * u, by + badge.ascent(), grade);
    }
    y += h;

    let warn = Style::new(Face::Label, 15.5 * u, ERROR);
    let wrapped = |c: &mut Canvas, y: &mut f32, text: &str| {
        *y += gap;
        for line in warn.wrap(text, iw) {
            c.text(warn, x, *y + warn.ascent(), &line);
            *y += warn.line();
        }
    };
    if let Some(err) = &r.error {
        wrapped(c, &mut y, err);
        return y + pad + 1.0;
    }
    if r.loading && r.stats.is_empty() {
        return placeholders(c, x, y, iw, gap, u) + pad + 1.0;
    }
    for g in &r.stats {
        y += gap;
        y = stat_row(c, g, x, y, iw, u);
    }
    if r.stats.iter().any(|g| g.out_of_range) {
        wrapped(
            c,
            &mut y,
            "Some values are outside the ±10% a roll can land in: a stat was misread, or the riven is not at full rank.",
        );
    }
    if r.stats.iter().any(|g| g.sign_conflict) {
        wrapped(c, &mut y, "A stat shows a sign it cannot roll with: the sign was misread.");
    }
    y += gap;
    y = prices(c, r, x, y, iw, u);
    if let Some(b) = &r.before {
        y = before(c, b, x, y + gap, iw, u);
    }
    y = cycling(c, r, x, y, iw, u);
    y + pad + 1.0
}

/// "3 positives and 1 negative, 1 not readable"
fn summary(r: &RivenResult) -> String {
    if r.loading {
        return if r.stats.is_empty() { "Reading the card…" } else { "Reading the new roll…" }.into();
    }
    match (&r.error, r.positives, r.negatives) {
        (Some(_), _, _) => "Riven".to_string(),
        (None, Some(p), Some(n)) => {
            let mut t = format!("{p} positives{}", if n > 0 { " and 1 negative" } else { "" });
            match r.unread {
                0 => {}
                k => t.push_str(&format!(", {k} not readable")),
            }
            t
        }
        _ => String::new(),
    }
}

/// Empty bars where the stats and the prices will be, while the card is read. Where they end.
fn placeholders(c: &mut Canvas, x: f32, mut y: f32, w: f32, gap: f32, u: f32) -> f32 {
    let line = Style::new(Face::Display, 21.0 * u, STAT).line();
    let bar = (6.0 * u).max(3.0);
    let text = 13.0 * u;
    for name in [0.62, 0.5, 0.7, 0.44] {
        y = rule(c, x, y + gap, w, u);
        let at = y + (line - text) / 2.0;
        c.fill(x, at, 24.0 * u, text, bar / 2.0, CHIP);
        c.fill(x + 36.0 * u, at, w * name, text, bar / 2.0, CHIP);
        y += line + 3.0 * u;
        c.fill(x, y, w, bar, bar / 2.0, CHIP);
        y += bar;
    }
    y = rule(c, x, y + gap, w, u);
    for k in 0..3 {
        c.fill(x + k as f32 * w / 3.0, y + 4.0 * u, w * 0.24, 22.0 * u, bar / 2.0, CHIP);
    }
    y + 30.0 * u
}

/// A line above a block, and the space under it.
fn rule(c: &mut Canvas, x: f32, y: f32, w: f32, u: f32) -> f32 {
    c.fill(x, y, w, 1.0, 0.0, RULE);
    y + 1.0 + 5.0 * u
}

/// One stat: its grade, the value as the card shows it, how far it is from an average roll, and
/// a bar showing where in the roll window (90-110% of the average) it landed. Where it ends.
fn stat_row(c: &mut Canvas, g: &Graded, x: f32, y: f32, w: f32, u: f32) -> f32 {
    let mut y = rule(c, x, y, w, u);
    let grade = Style::new(Face::Display, 21.0 * u, grade_colour(g.grade));
    let value = Style::new(Face::TextBold, 17.5 * u, STAT);
    let name = Style::new(Face::Label, 17.5 * u, STAT);
    let dev = Style::new(Face::Label, 15.5 * u, NAME);
    let h = grade.line().max(value.line()).max(dev.line());
    c.text(grade, x, baseline(grade, y, h), g.grade);
    let grade_w = grade.width("00") + 8.0 * u;
    let deviation = format!("{}{:.1}%", if g.deviation > 0.0 { "+" } else { "" }, g.deviation);
    let dev_w = dev.width(&deviation);
    c.text(dev, x + w - dev_w, baseline(dev, y, h), &deviation);
    // The value in bold, then the stat, cut to the room between grade and deviation.
    let room = w - grade_w - dev_w - 8.0 * u;
    let printed = format!("{} ", g.printed);
    let sx = x + grade_w;
    if value.width(&printed) >= room {
        c.text(value, sx, baseline(value, y, h), &value.fit(&g.printed, room));
    } else {
        let after = c.text(value, sx, baseline(value, y, h), &printed);
        c.text(name, after, baseline(value, y, h), &name.fit(g.stat, room - (after - sx)));
    }
    y += h + 3.0 * u;

    // The roll window as a track; better rolls sit right. deviation runs from -10 to +10.
    let bar = (6.0 * u).max(3.0);
    let at = ((g.deviation + 10.0) / 20.0).clamp(0.0, 1.0) as f32;
    c.fill(x, y, w, bar, bar / 2.0, CHIP);
    c.fill(x, y, w * at, bar, bar / 2.0, grade_colour(g.grade));
    // The average roll.
    c.fill(x + w / 2.0 - 0.5, y, 1.0, bar, 0.0, Colour(255, 255, 255, 0.35));
    y + bar
}

/// What such rivens fetch: listings with the same positives on warframe.market (looked up after
/// the grades are shown), each price over its name, and the weapon's recent trades. Where it ends.
fn prices(c: &mut Canvas, r: &RivenResult, x: f32, y: f32, w: f32, u: f32) -> f32 {
    let mut y = rule(c, x, y, w, u);
    let sub = Style::new(Face::Label, 15.5 * u, NAME);
    let line = |c: &mut Canvas, y: &mut f32, text: &str| {
        for l in sub.wrap(text, w) {
            c.text(sub, x, *y + sub.ascent(), &l);
            *y += sub.line();
        }
        *y += 3.0 * u;
    };
    match (&r.market, &r.market_error) {
        (Some(m), _) if m.count > 0 => {
            let figures: Vec<(&str, i64)> =
                [("lowest", m.lowest), ("in game now", m.lowest_online), ("median", m.median)]
                    .into_iter()
                    .filter_map(|(name, price)| Some((name, price?)))
                    .collect();
            let price = Style::new(Face::Display, 25.0 * u, PLAT);
            let icon = canvas::icon("platinum", (19.0 * u).round() as u32);
            let icon_w = icon.as_ref().map_or(0.0, |i| i.width() as f32 + 5.0 * u);
            let column = w / figures.len().max(1) as f32;
            for (k, (name, n)) in figures.iter().enumerate() {
                let cx = x + k as f32 * column;
                if let Some(icon) = &icon {
                    c.picture(icon, cx, y + (price.line() - icon.height() as f32) / 2.0);
                }
                let text = price.fit(&crate::tasks::grouped(*n), column - icon_w);
                c.text(price, cx + icon_w, y + price.ascent(), &text);
                c.text(sub, cx, y + price.line() + sub.ascent(), &sub.fit(name, column));
            }
            y += price.line() + sub.line() + 5.0 * u;
            line(c, &mut y, &format!("{} listed with these positives", crate::tasks::grouped(m.count as i64)));
        }
        (Some(_), _) => line(c, &mut y, "No listings with these positives"),
        (None, Some(_)) => line(c, &mut y, "warframe.market did not answer"),
        // Listings are looked up by the weapon and its positive stats (ScanService::
        // find_riven_listings); without them nothing is asked.
        (None, None)
            if r.weapon.is_none()
                || !r.stats.iter().any(|g| !g.negative && crate::rivens::market_slug(g.stat).is_some()) =>
        {
            line(c, &mut y, "No positive stats to look listings up by");
        }
        (None, None) => line(c, &mut y, "Looking up listings…"),
    }
    let median = |p: Option<&crate::rivens::RivenPrices>| p.and_then(|p| p.median.as_ref()?.as_f64());
    let traded = r.traded.as_ref();
    let sold =
        match (median(traded.and_then(|t| t.unrolled.as_ref())), median(traded.and_then(|t| t.rerolled.as_ref()))) {
            (Some(a), Some(b)) => Some(format!("Sold lately: {a:.0} unrolled, {b:.0} rerolled")),
            (Some(a), None) => Some(format!("Sold lately: {a:.0} unrolled")),
            (None, Some(b)) => Some(format!("Sold lately: {b:.0} rerolled")),
            (None, None) => None,
        };
    if let Some(sold) = sold {
        line(c, &mut y, &sold);
    }
    y - 3.0 * u
}

/// The roll this one replaces: its grade, its stats on a line each, and what such rivens are
/// listed for. Where it ends.
fn before(c: &mut Canvas, b: &RivenBefore, x: f32, y: f32, w: f32, u: f32) -> f32 {
    let mut y = rule(c, x, y, w, u);
    let title = Style::new(Face::Label, 17.0 * u, STAT);
    let text = Style::new(Face::Label, 15.5 * u, NAME);
    let bold = Style::new(Face::TextBold, 15.5 * u, NAME);
    let mut room = w;
    if let Some(grade) = b.overall {
        let badge = Style::new(Face::Display, 17.0 * u, DARK);
        let badge_w = badge.width(grade) + 10.0 * u;
        c.fill(x + w - badge_w, y, badge_w, badge.line(), TAG_CORNER * u, grade_colour(grade));
        c.text(badge, x + w - badge_w + 5.0 * u, y + badge.ascent(), grade);
        room -= badge_w + 8.0 * u;
    }
    c.text(title, x, y + title.ascent(), &title.fit("The roll before", room));
    y += title.line() + 2.0 * u;
    for g in &b.stats {
        let grade = Style::new(Face::Display, 15.5 * u, grade_colour(g.grade));
        let at = y + text.ascent();
        c.text(grade, x, at, g.grade);
        let sx = x + grade.width("00") + 8.0 * u;
        let after = c.text(bold, sx, at, &format!("{} ", g.printed));
        c.text(text, after, at, &text.fit(g.stat, x + w - after));
        y += text.line() + 1.0 * u;
    }
    let listed = match &b.market {
        Some(m) if m.count > 0 => match m.median {
            Some(med) => format!("Listed from {} platinum, {med} median, {} listed", m.lowest.unwrap_or(0), m.count),
            None => format!("Listed from {} platinum, {} listed", m.lowest.unwrap_or(0), m.count),
        },
        Some(_) => "No listings with its positives".into(),
        None => return y,
    };
    c.text(text, x, y + text.ascent(), &text.fit(&listed, w));
    y + text.line()
}

/// What another cycle costs, as far as the inventory tells. Where it ends.
fn cycling(c: &mut Canvas, r: &RivenResult, x: f32, y: f32, w: f32, u: f32) -> f32 {
    let Some(cycles) = r.cycles else { return y };
    let mut y = rule(c, x, y + 6.0 * u, w, u);
    let text = Style::new(Face::Label, 15.5 * u, NAME);
    let n = crate::tasks::grouped;
    let cost = crate::rivens::cycle_cost(cycles);
    let mut lines = vec![format!("Next cycle: {} Kuva, or {} with a lock", n(cost), n(2 * cost))];
    let times = match cycles {
        0 => "Not cycled yet".into(),
        1 => "Cycled once".into(),
        k => format!("Cycled {} times", n(k)),
    };
    lines.push(match r.kuva {
        Some(k) => format!("{times}. {} Kuva at last scan", n(k)),
        None => times,
    });
    for l in lines {
        for l in text.wrap(&l, w) {
            c.text(text, x, y + text.ascent(), &l);
            y += text.line();
        }
        y += 2.0 * u;
    }
    y - 2.0 * u
}

// ---------------------------------------------------------------- the farming board

/// The farming board, `width` pixels wide and as tall as what it shows, cut at `max_height`.
pub fn pinned(l: &PinnedList, width: u32, max_height: u32, u: f32) -> Pixmap {
    let height = pinned_into(&mut Canvas::measure(), l, width as f32, None, u).min(max_height as f32);
    let mut c = Canvas::new(width, height.ceil() as u32);
    pinned_into(&mut c, l, width as f32, Some(height), u);
    c.pixmap
}

/// Draws the board `w` wide (the background only when its `height` is known); its height.
fn pinned_into(c: &mut Canvas, l: &PinnedList, w: f32, height: Option<f32>, u: f32) -> f32 {
    if let Some(h) = height {
        c.fill(0.0, 0.0, w, h, CORNER * u, PANEL);
    }
    let pad = 13.0 * u;
    let x = 1.0 + pad;
    let iw = w - 2.0 - 2.0 * pad;
    let gap = 6.0 * u;
    let mut y = 1.0 + pad;

    let title = Style::new(Face::Display, 16.0 * u, WEAPON);
    let name = Style::new(Face::Label, 14.5 * u, NAME);
    let text = Style::new(Face::Text, 13.0 * u, MUTED);
    let count = Style::new(Face::TextBold, 13.0 * u, STAT);
    let line = |c: &mut Canvas, y: &mut f32, style: Style, t: &str| {
        c.text(style, x, *y + style.ascent(), &style.fit(t, iw));
        *y += style.line();
    };
    line(c, &mut y, title, "Farming board");
    if let Some(message) = l.message {
        for t in text.wrap(message, iw) {
            line(c, &mut y, text, &t);
        }
        return y + pad + 1.0;
    }
    for g in &l.goals {
        y = rule(c, x, y + gap, iw, u);
        line(c, &mut y, name, &g.name);
        for m in &g.missing {
            let n = crate::tasks::grouped(m.count);
            let n_w = count.width(&n);
            c.text(text, x, y + text.ascent(), &text.fit(&m.name, iw - n_w - 8.0 * u));
            c.text(count, x + iw - n_w, y + text.ascent(), &n);
            y += text.line();
        }
        if g.more > 0 {
            line(c, &mut y, text, &format!("and {} more", g.more));
        }
    }
    if l.more > 0 {
        y += gap;
        line(c, &mut y, text, &format!("{} more on the board", l.more));
    }
    if !l.ready.is_empty() {
        y = rule(c, x, y + gap, iw, u);
        line(c, &mut y, Style::new(Face::TextBold, 13.0 * u, DONE), &format!("Done: {}", l.ready.join(", ")));
    }
    if let Some(n) = &l.next {
        y = rule(c, x, y + gap, iw, u);
        line(c, &mut y, Style::new(Face::Label, 14.5 * u, NOW), &format!("Farm next: {}", n.place));
        for t in text.wrap(&n.items.join(", "), iw) {
            line(c, &mut y, text, &t);
        }
    }
    y + pad + 1.0
}

// ---------------------------------------------------------------- the relics to take

/// The held relics worth most, `width` pixels wide and as tall as the list, cut at `max_height`.
pub fn relics(a: &RelicAdvice, width: u32, max_height: u32, u: f32) -> Pixmap {
    let height = relics_into(&mut Canvas::measure(), a, width as f32, None, u).min(max_height as f32);
    let mut c = Canvas::new(width, height.ceil() as u32);
    relics_into(&mut c, a, width as f32, Some(height), u);
    c.pixmap
}

/// Draws the list `w` wide (the background only when its `height` is known); its height.
fn relics_into(c: &mut Canvas, a: &RelicAdvice, w: f32, height: Option<f32>, u: f32) -> f32 {
    if let Some(h) = height {
        c.fill(0.0, 0.0, w, h, CORNER * u, PANEL);
    }
    let pad = 13.0 * u;
    let x = 1.0 + pad;
    let iw = w - 2.0 - 2.0 * pad;
    let gap = 6.0 * u;
    let mut y = 1.0 + pad;
    let title = Style::new(Face::Display, 16.0 * u, WEAPON);
    let text = Style::new(Face::Text, 13.0 * u, MUTED);
    let heading = match a.era.as_deref() {
        Some(era) => format!("Best {era} relics"),
        None => "Best relics".into(),
    };
    c.text(title, x, y + title.ascent(), &title.fit(&heading, iw));
    y += title.line();
    if let Some(message) = &a.message {
        for t in text.wrap(message, iw) {
            c.text(text, x, y + text.ascent(), &t);
            y += text.line();
        }
        return y + pad + 1.0;
    }

    // Two columns of numbers at the right, each as wide as its heading.
    let column = Style::new(Face::TextBold, 12.0 * u, MUTED);
    let col_w = column.width("Platinum").max(column.width("Ducats")) + 8.0 * u;
    let ends = [x + iw - col_w, x + iw];
    c.text(text, x, y + text.ascent(), &text.fit("Average per opening", iw - 2.0 * col_w));
    for (label, end) in ["Platinum", "Ducats"].into_iter().zip(ends) {
        c.text(column, end - column.width(label), y + text.ascent(), label);
    }
    y += text.line();

    let all = || a.best.iter().chain(&a.ducats);
    let top = |of: fn(&RelicChoice) -> Option<f64>| all().filter_map(of).fold(0.0, f64::max);
    let (most_plat, most_ducats) = (top(|r| r.platinum), top(|r| r.ducats));
    for (k, r) in all().enumerate() {
        if k == a.best.len() {
            y += gap;
            c.text(column, x, y + column.ascent(), &column.fit("For ducats", iw));
            y += column.line();
        }
        y = rule(c, x, y + gap, iw, u);
        let row = y;
        let name = Style::new(Face::Label, 14.5 * u, NAME);
        let room = iw - 2.0 * col_w;
        let after = c.text(name, x, y + name.ascent(), &name.fit(&r.name, room));
        if r.refinement != "Intact" {
            let refined = Style::new(Face::Text, 13.0 * u, MUTED);
            let label = refined.fit(&format!("  {}", r.refinement), x + room - after);
            c.text(refined, after, y + name.ascent(), &label);
        }
        y += name.line();
        let after = c.text(text, x, y + text.ascent(), &text.fit(&format!("{} held", r.held), room));
        if r.needs > 0 {
            let needed = Style::new(Face::TextBold, 13.0 * u, NEEDED);
            let label = needed.fit(
                &format!("  {} {} needed", r.needs, if r.needs == 1 { "part" } else { "parts" }),
                x + room - after,
            );
            c.text(needed, after, y + text.ascent(), &label);
        }
        y += text.line();
        let values = [(r.platinum, most_plat, r.partial), (r.ducats, most_ducats, false)];
        for ((value, most, partial), end) in values.into_iter().zip(ends) {
            let colour = if value.is_some_and(|v| v > 0.0 && v >= most) { NOW } else { PLAT };
            let number = Style::new(Face::Display, 16.0 * u, if value.is_some() { colour } else { NONE });
            let shown = match value {
                Some(v) => format!("{v:.1}{}", if partial { "+" } else { "" }),
                None => "?".into(),
            };
            c.text(number, end - number.width(&shown), baseline(number, row, y - row), &shown);
        }
    }
    if all().any(|r| r.partial || r.platinum.is_none()) {
        y = rule(c, x, y + gap, iw, u);
        for t in text.wrap("+ or ?: some prices are still loading.", iw) {
            c.text(text, x, y + text.ascent(), &t);
            y += text.line();
        }
    }
    y + pad + 1.0
}

/// A riven as a scan reads one, for the tests and the screenshots.
#[cfg(test)]
pub fn sample_riven() -> RivenResult {
    let stat = |stat, printed: &str, deviation, grade, out_of_range| Graded {
        stat,
        value: 0.0,
        centre: 0.0,
        deviation,
        grade,
        negative: false,
        inverted: false,
        printed: printed.into(),
        out_of_range,
        sign_conflict: false,
    };
    RivenResult {
        weapon: Some("Sobek".into()),
        positives: Some(3),
        negatives: Some(1),
        stats: vec![
            stat("Critical Chance", "+182.3%", 6.4, "A", false),
            stat("Multishot", "+101.6%", -2.1, "B-", false),
            stat("Damage to Corpus", "x1.45", 9.5, "A+", false),
            stat("Zoom", "-62.5%", -12.0, "C-", true),
        ],
        overall: Some("B+"),
        market: Some(crate::market::RivenListings {
            count: 12,
            lowest: Some(140),
            median: Some(260),
            lowest_online: Some(180),
            url: String::new(),
        }),
        ..Default::default()
    }
}

/// The same riven on the cycling screen, with the roll before it.
#[cfg(test)]
pub fn sample_cycled() -> RivenResult {
    let mut r = sample_riven();
    r.stats[3].out_of_range = false;
    let mut old = sample_riven();
    old.overall = Some("C");
    let mut stat = |i: usize, stat, printed: &str, deviation, grade| {
        let g = &mut old.stats[i];
        (g.stat, g.printed, g.deviation, g.grade) = (stat, printed.into(), deviation, grade);
    };
    stat(0, "Impact Damage", "+128.4%", -4.6, "B-");
    stat(1, "Ammo Maximum", "+93.7%", -7.4, "C");
    stat(2, "Punch Through", "+2.9m", -4.4, "B-");
    stat(3, "Fire Rate / Attack Speed", "\u{2212}78.1%", 3.6, "A-");
    old.market = Some(crate::market::RivenListings {
        count: 31,
        lowest: Some(25),
        median: Some(60),
        lowest_online: None,
        url: String::new(),
    });
    r.before = Some(RivenBefore::of(&old));
    r.cycles = Some(12);
    r.kuva = Some(45_200);
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_listings_line_wraps_instead_of_being_cut_off() {
        let end = |w: f32| prices(&mut Canvas::measure(), &sample_riven(), 0.0, 0.0, w, 1.0);
        assert!(end(150.0) > end(2000.0), "a narrow panel needs more lines for the same text");
    }
}
