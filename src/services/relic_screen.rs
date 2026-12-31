//! The relic selection screen before a fissure, and between the rounds of an endless one: from the
//! log's line (or the hotkey) the held relics worth most are listed at the side of the game until
//! the screen is gone.
//!
//! The log names the fissure only after the pick, so the tier is read off the screen's heading.
//! That heading also tells when the screen has gone; the log's own word on it is not certain.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::Result;

use super::accounts::AccountService;
use super::lock;
use super::scans::{ScanService, blocking};
use super::settings::SettingsStore;
use super::shell::{Shell, UiEvent};
use crate::ocr::image::Rgb;
use crate::ocr::relic_select::{self, Heading};
use crate::ocr::screenshot;
use crate::recommend;

/// Between two looks at the heading.
const POLL: Duration = Duration::from_millis(750);
/// The list is worked out again this often while it is up: prices come in.
const REFRESH: Duration = Duration::from_secs(3);
/// Looks without the heading that take a panel down.
const GONE: u32 = 2;
/// So many looks without a tier, and relics of every tier are listed.
const NO_TIER: u32 = 5;
/// How long the panel stays when the heading was never read, unless the log ends it.
const UNSEEN: Duration = Duration::from_secs(45);
/// How long the heading may be away (another window in front) before the watch ends.
const GIVE_UP: Duration = Duration::from_secs(60);

/// What the watch has made out so far.
#[derive(Default)]
struct Sight {
    /// The heading was read at least once: from then on it decides.
    seen: bool,
    misses: u32,
    /// Looks without a tier.
    blank: u32,
    era: Option<&'static str>,
    up: bool,
}

#[derive(Debug, PartialEq)]
enum Next {
    /// List the relics of this tier (None: of every tier).
    Show(Option<&'static str>),
    Hide,
    Wait,
    End,
}

impl Sight {
    /// Takes a look in. `leaving`: the log says the screen was left. `away`: how long since the
    /// heading was last there, or since the watch began.
    fn look(&mut self, heading: Heading, leaving: bool, away: Duration) -> Next {
        match heading {
            Heading::Era(e) => {
                (self.seen, self.misses, self.blank, self.era) = (true, 0, 0, Some(e));
            }
            Heading::Unnamed => {
                (self.seen, self.misses) = (true, 0);
                self.blank += 1;
            }
            Heading::Absent => {
                self.misses += 1;
                self.blank += 1;
                if leaving || away > if self.seen { GIVE_UP } else { UNSEEN } {
                    return Next::End;
                }
                if self.seen && self.misses >= GONE {
                    self.up = false;
                    return Next::Hide;
                }
            }
        }
        if self.up || self.era.is_some() && self.misses == 0 || self.blank >= NO_TIER {
            self.up = true;
            return Next::Show(self.era);
        }
        Next::Wait
    }
}

#[derive(Default)]
struct Watch {
    running: bool,
    leaving: bool,
    /// The hotkey, pressed with the panel up.
    dismissed: bool,
}

pub struct RelicScreenService {
    settings: Arc<SettingsStore>,
    accounts: Arc<AccountService>,
    shell: Arc<Shell>,
    scans: Arc<ScanService>,
    watch: Mutex<Watch>,
}

impl RelicScreenService {
    pub fn new(
        settings: Arc<SettingsStore>,
        accounts: Arc<AccountService>,
        shell: Arc<Shell>,
        scans: Arc<ScanService>,
    ) -> RelicScreenService {
        RelicScreenService { settings, accounts, shell, scans, watch: Mutex::default() }
    }

    /// The log says the game asks for a relic.
    pub fn on_opened(self: &Arc<Self>) {
        if self.settings.get().relic_overlay_enabled {
            self.start();
        }
    }

    pub fn on_left(&self) {
        lock(&self.watch).leaving = true;
    }

    /// The hotkey: takes the panel down, or starts it without waiting for the log.
    pub fn toggle(self: &Arc<Self>) {
        {
            let mut w = lock(&self.watch);
            if w.running {
                w.dismissed = true;
                self.shell.send(UiEvent::Relics(None));
                return;
            }
        }
        self.start();
    }

    fn start(self: &Arc<Self>) {
        {
            let mut w = lock(&self.watch);
            w.leaving = false;
            if w.running || self.scans.stopping() {
                return;
            }
            (w.running, w.dismissed) = (true, false);
        }
        /// However the watch ends, its panel goes and the next screen starts a new one.
        struct Ended(Arc<RelicScreenService>);
        impl Drop for Ended {
            fn drop(&mut self) {
                let mut w = lock(&self.0.watch);
                w.running = false;
                self.0.shell.send(UiEvent::Relics(None));
            }
        }
        let ended = Ended(Arc::clone(self));
        self.scans.spawn(async move { ended.0.run().await });
    }

    async fn run(self: &Arc<Self>) {
        let mut sight = Sight::default();
        let mut last_there = Instant::now();
        let mut listed: Option<(Option<&'static str>, Instant)> = None;
        // The corner as last read, and what it said: read again only when it has changed.
        let mut last: Option<(Rgb, Heading)> = None;
        loop {
            if self.scans.pause(POLL).await {
                return;
            }
            if lock(&self.watch).dismissed {
                return;
            }
            let s = self.settings.get();
            // Taking pictures must be quick and silent to be done over and over; and the reading
            // of the screen can be switched off. The log alone decides then.
            let heading = if s.ocr_enabled && screenshot::cheap(s.screenshot_tool) {
                match self.look(s.screenshot_tool, last.take()).await {
                    Ok(seen) => {
                        let heading = seen.1.clone();
                        last = Some(seen);
                        heading
                    }
                    Err(e) => {
                        eprintln!("the relic selection screen could not be read: {e:#}");
                        Heading::Absent
                    }
                }
            } else {
                Heading::Absent
            };
            if heading != Heading::Absent {
                last_there = Instant::now();
                lock(&self.watch).leaving = false;
            }
            let leaving = lock(&self.watch).leaving;
            match sight.look(heading, leaving, last_there.elapsed()) {
                Next::End => return,
                Next::Wait => {}
                Next::Hide => {
                    self.shell.send(UiEvent::Relics(None));
                    listed = None;
                }
                Next::Show(era) => {
                    if listed.is_some_and(|(e, at)| e == era && at.elapsed() < REFRESH) {
                        continue;
                    }
                    let me = Arc::clone(self);
                    let Ok(advice) = blocking(move || recommend::advise(&me.accounts.game_view().1, era)).await else {
                        return;
                    };
                    let w = lock(&self.watch);
                    if w.dismissed {
                        return;
                    }
                    self.shell.send(UiEvent::Relics(Some(Arc::new(advice))));
                    listed = Some((era, Instant::now()));
                }
            }
        }
    }

    async fn look(&self, tool: crate::config::ScreenshotTool, last: Option<(Rgb, Heading)>) -> Result<(Rgb, Heading)> {
        // The panel stands clear of the heading, so it stays up.
        let _one_scan_at_a_time = self.scans.exclusive().await;
        blocking(move || {
            let corner = relic_select::corner(&screenshot::capture(tool)?);
            if let Some((_, heading)) = last.filter(|(old, _)| old.data == corner.data) {
                return Ok((corner, heading));
            }
            let heading = relic_select::read(&corner)?;
            Ok((corner, heading))
        })
        .await?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Duration = Duration::ZERO;

    #[test]
    fn the_panel_comes_with_the_heading_and_goes_with_it() {
        let mut s = Sight::default();
        assert_eq!(s.look(Heading::Absent, false, NOW), Next::Wait, "still fading in");
        assert_eq!(s.look(Heading::Era("Axi"), false, NOW), Next::Show(Some("Axi")));
        // One bad look is no reason to flicker, nor to forget the tier.
        assert_eq!(s.look(Heading::Absent, false, NOW), Next::Show(Some("Axi")));
        assert_eq!(s.look(Heading::Unnamed, false, NOW), Next::Show(Some("Axi")));
        assert_eq!(s.look(Heading::Absent, false, NOW), Next::Show(Some("Axi")));
        assert_eq!(s.look(Heading::Absent, false, NOW), Next::Hide);
        // Back from another window.
        assert_eq!(s.look(Heading::Era("Axi"), false, NOW), Next::Show(Some("Axi")));
        assert_eq!(s.look(Heading::Absent, true, NOW), Next::End, "the log says it was left");
        assert_eq!(s.look(Heading::Absent, false, GIVE_UP * 2), Next::End);
    }

    #[test]
    fn relics_of_every_tier_when_the_tier_cannot_be_read() {
        let mut s = Sight::default();
        for _ in 1..NO_TIER {
            assert_eq!(s.look(Heading::Unnamed, false, NOW), Next::Wait);
        }
        assert_eq!(s.look(Heading::Unnamed, false, NOW), Next::Show(None));
        assert_eq!(s.look(Heading::Era("Neo"), false, NOW), Next::Show(Some("Neo")), "read after all");
        // No heading at all: listed on the log's word, for a while.
        let mut s = Sight::default();
        for _ in 1..NO_TIER {
            assert_eq!(s.look(Heading::Absent, false, NOW), Next::Wait);
        }
        assert_eq!(s.look(Heading::Absent, false, NOW), Next::Show(None));
        assert_eq!(s.look(Heading::Absent, false, UNSEEN * 2), Next::End);
    }
}
