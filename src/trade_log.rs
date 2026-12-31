//! Trades with other players, as the game's log tells of them.
//!
//! The game asks both sides to confirm a trade in a dialog, and logs the dialog's whole text over
//! several lines: what is offered, "and will receive from <player> the following:", and what
//! comes back. A second dialog says whether it went through. Only then is it a trade.
//!
//! The wording is the English game's; in another language no trade is found.
//! Seen in a real log on 2026-12-31 for a sale of an arcane, a mod and veiled rivens. Relics,
//! purchases and swaps follow what other trade trackers look for, so the text is read as a whole
//! and does not count on where its lines break.

use std::sync::LazyLock;

use regex::Regex;

use crate::eelog::{line_seconds, log_start, strip_glyphs};
use crate::timeline::{Trade, TradeKind, Traded};

const ASKED: &str = "Are you sure you want to accept this trade?";
const OFFERING: &str = "You are offering";
const RECEIVING: &str = "and will receive from";
const FOLLOWING: &str = "the following";
const DONE: &str = "description=The trade was successful";
const NOT_DONE: [&str; 2] = ["description=The trade failed", "description=The trade was cancelled"];
/// What follows the text in the dialog's line.
const AFTER_TEXT: [&str; 3] = [", title=", ", leftItem=", ", rightItem="];
/// A dialog that never ends is given up after this many lines. A side holds five or six items.
const MAX_LINES: usize = 60;

/// An arcane's rank is drawn, one glyph for each rank it can have: gained ones first, then those
/// still to come.
const RANK_GAINED: char = '\u{e0a6}';
const RANK_LEFT: char = '\u{e0f4}';

/// The start of a new entry: "42.908 Script [Info]: ".
static ENTRY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\d+\.\d+ \w+ \[\w+\]: ").unwrap());
static COUNT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?) x ([\d,.]+)$").unwrap());
/// "Serration (RANK 10)", "Lith A1 Relic [RADIANT]".
static NOTE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?)\s*[(\[]([^()\[\]]+)[)\]]$").unwrap());

/// Follows the trade dialogs, line by line.
#[derive(Default)]
pub struct TradeLog {
    /// When the log's session began.
    started: Option<f64>,
    /// The dialog's text so far.
    text: Option<Vec<String>>,
    /// The trade last asked about.
    asked: Option<Trade>,
}

impl TradeLog {
    /// Takes one line; gives a trade back once the game says it went through. It is timed by the
    /// log's own clock, so reading the log again gives the same time. Without that clock it
    /// happened at `otherwise`; when that is unknown too, it is left out.
    pub fn feed(&mut self, line: &str, otherwise: Option<f64>) -> Option<Trade> {
        if self.text.is_some() && ENTRY.is_match(line) {
            self.close();
        }
        if let Some(text) = &mut self.text {
            text.push(line.to_string());
            if line.contains("leftItem=") || text.len() > MAX_LINES {
                self.close();
            }
            return None;
        }
        if let Some((_, rest)) = line.split_once(ASKED) {
            self.asked = None;
            self.text = Some(vec![rest.to_string()]);
            if rest.contains("leftItem=") {
                self.close();
            }
        } else if line.contains(DONE) {
            let clock = self.started.zip(line_seconds(line)).map(|(start, secs)| start + secs);
            let trade = self.asked.take()?;
            return Some(Trade { t: clock.or(otherwise)?, ..trade });
        } else if NOT_DONE.iter().any(|l| line.contains(l)) {
            self.asked = None;
        } else if let Some(t) = log_start(line) {
            self.started = Some(t);
        }
        None
    }

    /// Part of the log was skipped: a dialog under way is lost, the session's start is not.
    pub fn skip(&mut self) {
        self.text = None;
        self.asked = None;
    }

    fn close(&mut self) {
        self.asked = self.text.take().and_then(|lines| read_dialog(&lines.join("\n")));
    }
}

fn read_dialog(text: &str) -> Option<Trade> {
    let end = AFTER_TEXT.iter().filter_map(|l| text.find(l)).min().unwrap_or(text.len());
    let (given, rest) = text[..end].split_once(OFFERING)?.1.split_once(RECEIVING)?;
    let (partner, received) = rest.split_once(FOLLOWING)?;
    let ((given, paid), (received, earned)) = (side(given), side(received));
    if given.is_empty() && received.is_empty() {
        return None;
    }
    let (kind, platinum) = TradeKind::of(earned, paid);
    Some(Trade { t: 0.0, kind, partner: strip_glyphs(partner), platinum, given, received })
}

/// One side of a trade: its items, and the platinum among them.
fn side(text: &str) -> (Vec<Traded>, i64) {
    let mut items: Vec<Traded> = Vec::new();
    let mut platinum = 0;
    // "You are offering:" and "the following:" both leave their colon.
    for line in text.trim_start_matches(':').lines() {
        let gained = line.matches(RANK_GAINED).count() as i64;
        let drawn = gained > 0 || line.contains(RANK_LEFT);
        let line = strip_glyphs(line);
        if line.is_empty() {
            continue;
        }
        let mut item = read_item(&line);
        item.rank = item.rank.or(drawn.then_some(gained));
        if item.name.eq_ignore_ascii_case("platinum") {
            platinum += item.count;
        } else if let Some(same) = items.iter_mut().find(|i| i.name == item.name && i.rank == item.rank) {
            // Two of a kind are two lines.
            same.count += item.count;
        } else {
            items.push(item);
        }
    }
    (items, platinum)
}

fn read_item(line: &str) -> Traded {
    let digits = |s: &str| s.chars().filter(char::is_ascii_digit).collect::<String>().parse::<i64>().ok();
    let (line, count) = match COUNT.captures(line) {
        Some(c) => (c.get(1).map_or(line, |m| m.as_str()), digits(&c[2]).unwrap_or(1)),
        None => (line, 1),
    };
    let item = |name: String, rank| Traded { uid: String::new(), name, count, rank };
    let Some(c) = NOTE.captures(line) else { return item(line.to_string(), None) };
    let (name, note) = (c[1].to_string(), c[2].to_lowercase());
    if note.contains("rank") {
        // "RANK 3", "RIVEN RANK 8", or "UNRANKED".
        return item(name, Some(digits(&note).unwrap_or(0)));
    }
    match note.as_str() {
        "intact" => item(name, None),
        "exceptional" | "flawless" | "radiant" => {
            item(format!("{name} ({}{})", note[..1].to_uppercase(), &note[1..]), None)
        }
        _ => item(line.to_string(), None),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::clock;

    /// Made up, laid out as in a real log: every item's line begins with a carriage return.
    pub(crate) const LOG: &str = "\
0.010 Sys [Diag]: Current time: Tue Nov 10 01:00:00 2026 [UTC: Tue Nov 10 00:00:00 2026]
5.000 Sys [Info]: Logged in Tenno
100.000 Script [Info]: Dialog.lua: Dialog::CreateOkCancel(description=Are you sure you want to accept this trade? You are offering:\r
\rExample Prime Blade\r
\rExample Prime Blade\r
\rExample Mod (RARE RANK 3)\r\r
\r\r
and will receive from Buyer\u{e000} the following:\r
\rPlatinum x 45, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)\r
100.900 Script [Info]: Dialog.lua: Dialog::SendResult(4)\r
101.500 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was successful!, title= leftItem=/Menu/Confirm_Item_Ok)\r
";

    fn trades(log: &str) -> Vec<Trade> {
        let mut follow = TradeLog::default();
        log.lines().filter_map(|l| follow.feed(l, None)).collect()
    }

    fn dialog(given: &str, received: &str) -> String {
        format!(
            "0.0 Sys [Diag]: Current time: x [UTC: Tue Nov 10 00:00:00 2026]\n\
             9.0 Script [Info]: Dialog.lua: Dialog::CreateOkCancel(description={ASKED} {OFFERING}\n{given}\n\
             {RECEIVING} Other the following:\n{received}, title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)\n"
        )
    }
    const OK: &str =
        "9.5 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was successful!, leftItem=x)\n";

    fn items(list: &[Traded]) -> Vec<(&str, i64, Option<i64>)> {
        list.iter().map(|i| (i.name.as_str(), i.count, i.rank)).collect()
    }

    #[test]
    fn a_sale_reads() {
        let got = trades(LOG);
        assert_eq!(got.len(), 1);
        let t = &got[0];
        assert_eq!((t.kind, t.platinum, t.partner.as_str()), (TradeKind::Sold, 45, "Buyer"));
        assert_eq!(items(&t.given), [("Example Prime Blade", 2, None), ("Example Mod", 1, Some(3))]);
        assert!(t.received.is_empty());
        assert!((t.t - (clock::parse_iso("2026-11-10T00:00:00Z").unwrap() + 101.5)).abs() < 0.001);
    }

    #[test]
    fn purchases_and_swaps_read() {
        let bought = "Weapon Visi-critacron (RIVEN RANK 8)\nLith A1 Relic [RADIANT]\nExample Arcane \u{e0a6}\u{e0f4}\u{e0f4}\nNew Arcane \u{e0f4}\u{e0f4}\u{e0f4}\nTropical Fish (L)\nOther Mod (UNRANKED)";
        let t = trades(&(dialog("Platinum x 1,200", bought) + OK)).remove(0);
        assert_eq!((t.kind, t.platinum), (TradeKind::Bought, 1200));
        assert_eq!(
            items(&t.received),
            [
                ("Weapon Visi-critacron", 1, Some(8)),
                ("Lith A1 Relic (Radiant)", 1, None),
                ("Example Arcane", 1, Some(1)),
                ("New Arcane", 1, Some(0)),
                ("Tropical Fish (L)", 1, None),
                ("Other Mod", 1, Some(0)),
            ]
        );
        let t = trades(&(dialog("This", "That") + OK)).remove(0);
        assert_eq!((t.kind, t.platinum), (TradeKind::Swapped, 0));
    }

    #[test]
    fn only_a_trade_that_went_through_counts() {
        let cancelled =
            "9.4 Script [Info]: Dialog.lua: Dialog::CreateOk(description=The trade was cancelled, leftItem=x)\n";
        assert!(trades(&dialog("This", "That")).is_empty());
        assert!(trades(&(dialog("This", "That") + cancelled + OK)).is_empty());
        assert!(trades(OK).is_empty());
        // The offer was changed: the last dialog counts. Another entry ends a dialog cut short.
        let got = trades(&(dialog("This", "Platinum x 5") + &dialog("This", "Platinum x 9") + OK + OK));
        assert_eq!(got.iter().map(|t| t.platinum).collect::<Vec<_>>(), [9]);
        let cut = dialog("This", "That")
            .replace(", title= leftItem=/Menu/Confirm_Item_Ok, rightItem=/Menu/Confirm_Item_Cancel)", "");
        assert_eq!(items(&trades(&(cut + OK))[0].received), [("That", 1, None)]);
    }

    #[test]
    fn a_trade_that_cannot_be_timed_is_left_out() {
        let log = LOG.split_once('\n').unwrap().1;
        assert!(trades(log).is_empty());
        let mut follow = TradeLog::default();
        let live: Vec<_> = log.lines().filter_map(|l| follow.feed(l, Some(7.0))).collect();
        assert_eq!(live[0].t, 7.0);
    }
}
