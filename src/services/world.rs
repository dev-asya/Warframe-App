//! The live world: the community worldstate API (api.warframestat.us), fetched at most once a
//! minute and shared by every page, the notifications and the reward overlays.
//!
//! A copy that is out of date is still answered at once while a fresh one is fetched; only a
//! cold cache (first start, another platform) makes the caller wait. The last copy is kept on disk
//! too, so an app started again soon after has something to show. Each fresh copy is announced on
//! the bus, so the pages showing it redraw without asking.
//!
//! A download never belongs to the page that asked for it: a page that goes away, or asks again
//! because something changed, drops its request, and the download must go on for the next one.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio_util::sync::CancellationToken;

use super::lock;
use super::settings::SettingsStore;
use crate::bus::{Bus, Topic};
use crate::config::Platform;
use crate::{config, net, now, world};

/// A copy this young is used as it is.
const MAX_AGE: f64 = 60.0;
/// After a failed fetch the source is asked again this much sooner than after a good one.
const ERROR_RETRY_AFTER: f64 = 15.0;
const FETCH_TIMEOUT: Duration = Duration::from_secs(20);
/// A copy on disk older than this is not shown: most fissures and cycles in it are over.
const SAVED_MAX_AGE: f64 = 3600.0;
/// The copy on disk is written at most this often, not with every fetch.
const SAVE_EVERY: f64 = 600.0;

/// The copy on disk: the document and when it was fetched.
#[derive(Serialize, Deserialize)]
struct Saved<W> {
    t: f64,
    world: W,
}

struct Cache {
    platform: Option<Platform>,
    raw: Option<Arc<Value>>,
    error: Option<String>,
    /// When it was last fetched (or last failed, moved back so a retry comes sooner).
    t: f64,
    /// When this platform's copy was last written to disk.
    saved: f64,
}

impl Cache {
    /// Nothing known yet about `platform` (None: about any).
    fn cold(platform: Option<Platform>) -> Cache {
        Cache { platform, raw: None, error: None, t: f64::NEG_INFINITY, saved: f64::NEG_INFINITY }
    }

    fn fresh_for(&self, platform: Platform, t: f64) -> bool {
        self.platform == Some(platform) && t - self.t < MAX_AGE
    }
}

/// Fetches the worldstate of a platform: the API, or a test's stand-in.
type Fetch = Box<dyn Fn(Platform) -> BoxFuture<'static, anyhow::Result<Value>> + Send + Sync>;

pub struct WorldService {
    cache: Mutex<Cache>,
    /// One fetch at a time; callers that find the cache cold wait for it.
    fetching: tokio::sync::Mutex<()>,
    fetch: Fetch,
    /// The folder the last copy is kept in; None keeps none.
    dir: Option<PathBuf>,
    settings: Arc<SettingsStore>,
    bus: Bus,
}

/// The worldstate as some caller got it: the document, and what went wrong if it is missing or
/// old.
pub type Snapshot = (Option<Arc<Value>>, Option<String>);

impl WorldService {
    pub fn new(settings: Arc<SettingsStore>, bus: &Bus) -> WorldService {
        let fetch: Fetch = Box::new(|platform| {
            Box::pin(async move {
                let url = world::API.replace("{platform}", platform.as_str());
                net::get_json(&url, &[], FETCH_TIMEOUT).await
            })
        });
        WorldService::with_fetch(settings, bus, fetch, Some(config::dirs().cache.clone()))
    }

    fn with_fetch(settings: Arc<SettingsStore>, bus: &Bus, fetch: Fetch, dir: Option<PathBuf>) -> WorldService {
        WorldService {
            cache: Mutex::new(Cache::cold(None)),
            fetching: tokio::sync::Mutex::new(()),
            fetch,
            dir,
            settings,
            bus: bus.clone(),
        }
    }

    /// The worldstate of the platform in the settings: fresh, or the last copy while a new one is
    /// fetched in the background.
    pub async fn get(self: &Arc<Self>) -> Snapshot {
        let platform = self.settings.get().platform;
        if let Some(held) = self.held(platform) {
            return held;
        }
        self.restore(platform).await;
        if let Some(held) = self.held(platform) {
            return held;
        }
        // In a task of its own: dropping this call (the page went away) must not stop the download.
        let me = Arc::clone(self);
        match tokio::spawn(async move { me.refresh(platform).await }).await {
            Ok(snapshot) => snapshot,
            Err(e) => (None, Some(format!("World state unavailable: {e}"))),
        }
    }

    /// What can be answered without waiting, if anything; an old copy is refreshed behind it.
    fn held(self: &Arc<Self>, platform: Platform) -> Option<Snapshot> {
        let c = lock(&self.cache);
        let fresh = c.fresh_for(platform, now());
        if !fresh {
            if c.platform != Some(platform) || c.raw.is_none() {
                return None;
            }
            let me = Arc::clone(self);
            tokio::spawn(async move { me.refresh(platform).await });
        }
        Some((c.raw.clone(), c.error.clone()))
    }

    /// Takes the copy on disk into an empty cache, if it is recent enough to be worth showing.
    async fn restore(&self, platform: Platform) {
        if lock(&self.cache).platform == Some(platform) {
            return;
        }
        let Some(path) = self.dir.as_deref().map(|d| saved_file(d, platform)) else { return };
        let read = tokio::task::spawn_blocking(move || config::read_json::<Saved<Value>>(&path)).await;
        let Ok(Some(saved)) = read else { return };
        // Also not one from the future: the clock was changed.
        if !(0.0..SAVED_MAX_AGE).contains(&(now() - saved.t)) {
            return;
        }
        let mut c = lock(&self.cache);
        // A fetch may have been quicker, or the platform changed meanwhile.
        if c.platform != Some(platform) && self.settings.get().platform == platform {
            *c = Cache { raw: Some(Arc::new(saved.world)), t: saved.t, saved: saved.t, ..Cache::cold(Some(platform)) };
        }
    }

    /// Fetches the worldstate unless another caller has just done so, and keeps it when the
    /// platform is still the one asked for.
    async fn refresh(&self, platform: Platform) -> Snapshot {
        let _one_fetch = self.fetching.lock().await;
        {
            let c = lock(&self.cache);
            if c.fresh_for(platform, now()) {
                return (c.raw.clone(), c.error.clone());
            }
        }
        let fetched = (self.fetch)(platform).await;
        let mut c = lock(&self.cache);
        if self.settings.get().platform != platform {
            // The platform changed while this was in flight: hand the caller what it asked for,
            // but keep it out of the cache of the platform shown now.
            return match fetched {
                Ok(raw) => (Some(Arc::new(raw)), None),
                Err(e) => (None, Some(format!("World state unavailable: {e}"))),
            };
        }
        if c.platform != Some(platform) {
            // Another platform's world is no stand-in.
            *c = Cache::cold(Some(platform));
        }
        match fetched {
            Ok(raw) => {
                let raw = Arc::new(raw);
                c.raw = Some(Arc::clone(&raw));
                c.error = None;
                c.t = now();
                if c.t - c.saved >= SAVE_EVERY {
                    c.saved = c.t;
                    self.save(platform, c.t, raw);
                }
                self.bus.signal(Topic::World);
            }
            Err(e) => {
                c.error = Some(format!("World state unavailable: {e}"));
                // A transient outage recovers soon without asking every second.
                c.t = now() - (MAX_AGE - ERROR_RETRY_AFTER).max(0.0);
            }
        }
        (c.raw.clone(), c.error.clone())
    }

    /// Writes the copy kept on disk, off the async threads and with nobody waiting for it.
    fn save(&self, platform: Platform, t: f64, world: Arc<Value>) {
        let Some(path) = self.dir.as_deref().map(|d| saved_file(d, platform)) else { return };
        tokio::task::spawn_blocking(move || {
            if let Err(e) = config::write_json(&path, &Saved { t, world: &*world }) {
                eprintln!("could not keep the world state: {e:#}");
            }
        });
    }

    /// Fetches the worldstate at the start, before any page asks, then keeps it current while a
    /// page listens, so fissures and timers redraw on their own. After the start nothing is
    /// fetched for nobody.
    pub async fn run(self: Arc<Self>, stop: CancellationToken) {
        tokio::select! {
            _ = stop.cancelled() => return,
            _ = self.get() => {}
        }
        loop {
            // Until the copy held is due: a minute after it was fetched (sooner after an error).
            let due = (lock(&self.cache).t + MAX_AGE - now()).clamp(1.0, MAX_AGE);
            tokio::select! {
                _ = stop.cancelled() => return,
                _ = tokio::time::sleep(Duration::from_secs_f64(due)) => {}
            }
            if self.bus.has_listeners() {
                let platform = self.settings.get().platform;
                tokio::select! {
                    _ = stop.cancelled() => return,
                    _ = self.refresh(platform) => {}
                }
            }
        }
    }

    /// The tiers of the fissures open right now: relic eras, and "Omnia" for the fissures that
    /// take any era but Requiem (`world::fissure_takes`). Storms are Railjack's.
    pub async fn open_eras(self: &Arc<Self>) -> std::collections::HashSet<String> {
        let (raw, _) = self.get().await;
        world::fissures(raw.as_deref()).iter().filter(|f| !f.storm).filter_map(|f| f.tier.clone()).collect()
    }
}

fn saved_file(dir: &Path, platform: Platform) -> PathBuf {
    dir.join(format!("worldstate-{}.json", platform.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Settings;
    use serde_json::json;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn service(calls: Arc<AtomicUsize>, delay_ms: u64) -> (Arc<WorldService>, Arc<SettingsStore>) {
        service_in(None, calls, delay_ms)
    }

    fn service_in(
        dir: Option<PathBuf>,
        calls: Arc<AtomicUsize>,
        delay_ms: u64,
    ) -> (Arc<WorldService>, Arc<SettingsStore>) {
        let bus = Bus::new();
        let settings = Arc::new(SettingsStore::new(Settings::default(), &bus));
        let fetch: Fetch = Box::new(move |platform| {
            let calls = Arc::clone(&calls);
            Box::pin(async move {
                calls.fetch_add(1, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(delay_ms)).await;
                Ok(json!({"platform": platform.as_str()}))
            })
        });
        (Arc::new(WorldService::with_fetch(Arc::clone(&settings), &bus, fetch, dir)), settings)
    }

    #[tokio::test]
    async fn cold_callers_share_one_fetch() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (world, _) = service(Arc::clone(&calls), 40);
        let answers = futures_util::future::join_all((0..4).map(|_| world.get())).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1, "one fetch for every cold caller");
        for (raw, err) in answers {
            assert!(err.is_none());
            assert_eq!(raw.unwrap()["platform"], "pc");
        }
        // Fresh: answered from the cache.
        let (raw, _) = world.get().await;
        assert_eq!(raw.unwrap()["platform"], "pc");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn a_stale_copy_is_answered_at_once_and_refreshed_behind_it() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (world, _) = service(Arc::clone(&calls), 0);
        world.get().await;
        lock(&world.cache).t -= MAX_AGE + 1.0;
        let (raw, _) = world.get().await;
        assert!(raw.is_some(), "the old copy is answered");
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 2, "and a new one fetched behind it");
        assert!(lock(&world.cache).fresh_for(Platform::Pc, now()));
    }

    #[tokio::test]
    async fn another_platforms_world_is_never_shown() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (world, settings) = service(Arc::clone(&calls), 0);
        world.get().await;
        settings.set_in_memory(Settings { platform: Platform::Ps4, ..Settings::default() });
        let (raw, _) = world.get().await;
        assert_eq!(raw.unwrap()["platform"], "ps4");
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn a_page_that_goes_away_does_not_stop_the_download() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (world, _) = service(Arc::clone(&calls), 150);
        // The page is left (or asks again) while its request waits: the request is dropped.
        let left = tokio::time::timeout(Duration::from_millis(50), world.get()).await;
        assert!(left.is_err());
        let (raw, _) = world.get().await;
        assert!(raw.is_some());
        assert_eq!(calls.load(Ordering::SeqCst), 1, "the next page gets the same download");
    }

    #[tokio::test]
    async fn the_world_is_fetched_at_the_start_with_no_page_open() {
        let calls = Arc::new(AtomicUsize::new(0));
        let (world, _) = service(Arc::clone(&calls), 0);
        let stop = CancellationToken::new();
        let task = tokio::spawn(Arc::clone(&world).run(stop.clone()));
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(lock(&world.cache).raw.is_some());
        stop.cancel();
        task.await.unwrap();
    }

    #[tokio::test]
    async fn the_copy_on_disk_is_shown_after_a_restart_unless_it_is_old() {
        let dir = std::env::temp_dir().join(format!("wfp-world-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = saved_file(&dir, Platform::Pc);
        let put = |age: f64| {
            let saved = Saved { t: now() - age, world: json!({"platform": "saved"}) };
            config::write_json(&path, &saved).unwrap();
        };

        // A few minutes old: answered at once, with a fetch behind it.
        put(300.0);
        let calls = Arc::new(AtomicUsize::new(0));
        let (world, _) = service_in(Some(dir.clone()), Arc::clone(&calls), 50);
        assert_eq!(world.get().await.0.unwrap()["platform"], "saved");
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(world.get().await.0.unwrap()["platform"], "pc");
        assert_eq!(calls.load(Ordering::SeqCst), 1);

        // Too old: the caller waits for the fetch, which replaces the file.
        put(SAVED_MAX_AGE + 1.0);
        let (world, _) = service_in(Some(dir.clone()), Arc::new(AtomicUsize::new(0)), 0);
        assert_eq!(world.get().await.0.unwrap()["platform"], "pc");
        let mut kept = None;
        for _ in 0..100 {
            tokio::time::sleep(Duration::from_millis(20)).await;
            kept = config::read_json::<Saved<Value>>(&path).filter(|s| s.world["platform"] == "pc");
            if kept.is_some() {
                break;
            }
        }
        assert!(kept.is_some(), "the fetched copy is kept for the next start");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
