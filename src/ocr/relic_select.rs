//! The relic selection screen's heading, at its top left: the tier the fissure takes ("AXI ERA")
//! and a counter ("COLLECTED 75/202"). Both as others who read this screen describe it (English
//! client, 2026-10); not yet checked against a capture of ours.

use std::sync::LazyLock;

use anyhow::{Result, bail};
use regex::Regex;

use super::image::{self, Rgb};
use super::tesseract;
use crate::compositor::which;
use crate::difflib::SequenceMatcher;

/// How much of the screen the heading is looked for in, from its top left corner. The relic panel
/// stays out of it (`overlay::relics`), so it can be read with the panel up.
pub const HEADING: (f64, f64) = (0.34, 0.25);

const ERAS: [&str; 6] = ["Lith", "Meso", "Neo", "Axi", "Requiem", "Omnia"];
static TIER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)([a-z0-9|!]{3,8})\s+[ef]ra\b").unwrap());
static COUNTER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\bcollected\s*:?\s*\d+\s*/\s*\d+").unwrap());

/// What the corner says.
#[derive(Clone, Debug, PartialEq)]
pub enum Heading {
    /// The screen is up, for relics of this tier.
    Era(&'static str),
    /// It is up, but the tier could not be read (or it lists them all).
    Unnamed,
    /// It is not up, or still fading in.
    Absent,
}

pub fn corner(frame: &Rgb) -> Rgb {
    frame.crop(0, 0, (frame.width as f64 * HEADING.0) as usize, (frame.height as f64 * HEADING.1) as usize)
}

/// The tier a word was meant to be: "AX1" and "LlTH" are misread ones.
fn era(word: &str) -> Option<&'static str> {
    let plain: String = word
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '1' | '|' | '!' | 'l' => 'i',
            '0' => 'o',
            c => c,
        })
        .collect();
    ERAS.into_iter()
        .map(|e| (SequenceMatcher::new(&plain, &e.to_lowercase().replace('l', "i")).ratio(), e))
        .filter(|(score, _)| *score >= 0.74)
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, e)| e)
}

pub fn parse(text: &str) -> Heading {
    if let Some(e) = TIER.captures_iter(text).find_map(|m| era(&m[1])) {
        return Heading::Era(e);
    }
    if COUNTER.is_match(text) { Heading::Unnamed } else { Heading::Absent }
}

pub fn read(corner: &Rgb) -> Result<Heading> {
    if which("tesseract").is_none() {
        bail!("tesseract is not installed, so the relic selection screen cannot be read.");
    }
    let mut best = Heading::Absent;
    for v in &image::riven_card_variants(corner) {
        match parse(&tesseract::text(v, 11)?) {
            Heading::Era(e) => return Ok(Heading::Era(e)),
            Heading::Unnamed => best = Heading::Unnamed,
            Heading::Absent => {}
        }
    }
    Ok(best)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_heading_names_the_tier() {
        for (text, e) in [
            ("VOID RELICS\n\nLITH ERA\nCOLLECTED 75/202", "Lith"),
            ("Meso Era", "Meso"),
            ("NE0 ERA", "Neo"),
            ("AX1 ERA", "Axi"),
            ("LlTH FRA", "Lith"),
            ("REQUIEM ERA", "Requiem"),
            ("OMNIA ERA", "Omnia"),
        ] {
            assert_eq!(parse(text), Heading::Era(e), "{text}");
        }
        assert_eq!(parse("COLLECTED 75/202"), Heading::Unnamed);
        for text in ["", "Lith A1 Relic", "New era", "The ERA", "Mission complete 3/4"] {
            assert_eq!(parse(text), Heading::Absent, "{text}");
        }
    }
}
