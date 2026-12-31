//! Windows: the game's log lines as it writes them.
//!
//! EE.log reaches the disk in batches, seconds late (see `eelog`). The game also hands every line
//! to `OutputDebugString`, and Windows passes that text to one listener at once: a 4 KB block of
//! shared memory (`DBWIN_BUFFER`: the writer's process id, then the text) and two events, "you may
//! write" and "there is text". DebugView, WFInfo and AlecaFrame read the game this way. Nothing
//! here opens or touches the game's process.
//!
//! Off unless switched on in Settings (`live_log_lines`): until then nothing here is opened.
//!
//! Only one listener can work at a time, so another tool goes first: while one listens, its block
//! is only looked at, often, without its events. That misses lines written in quick succession,
//! and EE.log still brings those. Without another tool this one listens.
//!
//! A writer that finds the block and the "you may write" event waits for that event, up to 10 s.
//! So the events are held only while this thread answers them, and it answers before it looks at
//! the text.

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;
use windows_sys::Wdk::Foundation::{NtQueryObject, ObjectBasicInformation};
use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, INVALID_HANDLE_VALUE, WAIT_OBJECT_0,
};
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, OpenFileMappingW, PAGE_READWRITE,
    UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject,
};
use windows_sys::core::w;

const SIZE: usize = 4096;
/// Tools that start with the game get this long to become the listener.
const OTHERS_FIRST: Duration = Duration::from_secs(30);
/// How often the game, and other listeners, are looked for.
const CHECK: Duration = Duration::from_secs(1);
const LOOK_FOR_GAME: Duration = Duration::from_secs(5);
/// Between two looks at another listener's block.
const PEEK: Duration = Duration::from_millis(5);
/// So many checks in a row that find someone else holding the events: another tool joined in, and
/// the two would each get half the lines. A writer holds them only for a moment.
const JOINED: u32 = 3;

static LISTENING: AtomicBool = AtomicBool::new(false);

/// Whether every line of the game arrives here, so EE.log has nothing new to say.
pub fn listening() -> bool {
    LISTENING.load(Ordering::Relaxed)
}

/// A handle, closed when dropped.
struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle was opened here and is closed once.
        unsafe { CloseHandle(self.0) };
    }
}

fn handle(h: HANDLE) -> Option<Handle> {
    (!h.is_null()).then_some(Handle(h))
}

/// The shared block, mapped for reading.
struct Block {
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    _mapping: Handle,
}

impl Block {
    fn map(mapping: Handle) -> Option<Block> {
        // SAFETY: a mapping just opened with read access; a null view means it failed.
        let view = unsafe { MapViewOfFile(mapping.0, FILE_MAP_READ, 0, 0, SIZE) };
        (!view.Value.is_null()).then_some(Block { view, _mapping: mapping })
    }

    fn copy(&self, into: &mut [u8; SIZE]) {
        // SAFETY: the view is SIZE bytes long and stays mapped while `self` lives. Another process
        // may write meanwhile: the bytes are only ever text to search.
        unsafe { std::ptr::copy_nonoverlapping(self.view.Value as *const u8, into.as_mut_ptr(), SIZE) };
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        // SAFETY: the view came from MapViewOfFile and is unmapped once.
        unsafe { UnmapViewOfFile(self.view) };
    }
}

/// The writer's process id and its text.
fn message(block: &[u8; SIZE]) -> (u32, String) {
    let pid = u32::from_le_bytes([block[0], block[1], block[2], block[3]]);
    let text = &block[4..];
    let end = text.iter().position(|&b| b == 0).unwrap_or(text.len());
    (pid, String::from_utf8_lossy(&text[..end]).into_owned())
}

/// Whether a listener has its events up: a block alone may be what is left of one.
fn someone_listens() -> bool {
    // SAFETY: opens a named event for waiting only; closed by `Handle`.
    handle(unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, w!("DBWIN_BUFFER_READY")) }).is_some()
}

/// How many handles, in all processes, the object has.
fn holders(h: &Handle) -> u32 {
    #[repr(C)]
    #[derive(Default)]
    struct Basic {
        attributes: u32,
        access: u32,
        handles: u32,
        rest: [u32; 11],
    }
    let mut info = Basic::default();
    let size = size_of::<Basic>() as u32;
    // SAFETY: `info` has the layout and size (56 bytes) of PUBLIC_OBJECT_BASIC_INFORMATION.
    let status = unsafe {
        NtQueryObject(h.0, ObjectBasicInformation, (&raw mut info).cast::<c_void>(), size, std::ptr::null_mut())
    };
    if status == 0 { info.handles } else { 1 }
}

/// Hands every text the game writes to `line` while `on` says so, on a thread of its own until
/// `stop`. Switching takes effect within seconds.
pub fn start(on: impl Fn() -> bool + Send + 'static, line: impl Fn(&str) + Send + 'static, stop: CancellationToken) {
    let spawned = std::thread::Builder::new().name("debug-output".into()).spawn(move || {
        while !stop.is_cancelled() {
            if !on() {
                pause(CHECK, &stop);
                continue;
            }
            match crate::memscan::find_game_pid() {
                Some(pid) => follow(pid, OTHERS_FIRST, &on, &line, &stop),
                None => pause(LOOK_FOR_GAME, &stop),
            }
        }
    });
    if let Err(e) = spawned {
        eprintln!("the game's live log lines are not read: {e}");
    }
}

fn pause(time: Duration, stop: &CancellationToken) {
    let end = Instant::now() + time;
    while Instant::now() < end && !stop.is_cancelled() {
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// Reads what process `pid` writes until it is gone or `on` says no; other tools may listen first for `grace`.
fn follow(pid: u32, grace: Duration, on: &impl Fn() -> bool, line: &impl Fn(&str), stop: &CancellationToken) {
    let may_listen = Instant::now() + grace;
    let running = || on() && (crate::memscan::find_game_pid() == Some(pid) || pid == std::process::id());
    while !stop.is_cancelled() && running() {
        if someone_listens() {
            peek(pid, line, stop, &running);
        } else if Instant::now() >= may_listen {
            listen(pid, line, stop, &running);
        }
        pause(CHECK, stop);
    }
}

/// Looks at another listener's block until that listener, or the game, is gone.
fn peek(pid: u32, line: &impl Fn(&str), stop: &CancellationToken, running: &impl Fn() -> bool) {
    // SAFETY: opens a named mapping for reading.
    let mapping = handle(unsafe { OpenFileMappingW(FILE_MAP_READ, 0, w!("DBWIN_BUFFER")) });
    let Some(block) = mapping.and_then(Block::map) else { return };
    let (mut last, mut now) = ([0u8; SIZE], [0u8; SIZE]);
    // What stands there already is old.
    block.copy(&mut last);
    let mut check = Instant::now() + CHECK;
    while !stop.is_cancelled() {
        std::thread::sleep(PEEK);
        block.copy(&mut now);
        if now != last {
            std::mem::swap(&mut now, &mut last);
            let (from, text) = message(&last);
            if from == pid {
                line(&text);
            }
        }
        if Instant::now() >= check {
            if !someone_listens() || !running() {
                return;
            }
            check = Instant::now() + CHECK;
        }
    }
}

/// Is the listener until the game is gone or another tool joins in.
fn listen(pid: u32, line: &impl Fn(&str), stop: &CancellationToken, running: &impl Fn() -> bool) {
    // SAFETY: creates the two auto-reset events and the block by name; every handle is closed by
    // `Handle`. An object that exists already belongs to another listener: leave it alone.
    let created = |h: HANDLE| {
        let exists = unsafe { GetLastError() } == ERROR_ALREADY_EXISTS;
        handle(h).filter(|_| !exists)
    };
    let Some(ready) = created(unsafe { CreateEventW(std::ptr::null(), 0, 0, w!("DBWIN_BUFFER_READY")) }) else {
        return;
    };
    let Some(data) = created(unsafe { CreateEventW(std::ptr::null(), 0, 0, w!("DBWIN_DATA_READY")) }) else { return };
    // The block may be left over from a listener that is gone, held by a tool that only looks.
    let mapping = handle(unsafe {
        CreateFileMappingW(INVALID_HANDLE_VALUE, std::ptr::null(), PAGE_READWRITE, 0, SIZE as u32, w!("DBWIN_BUFFER"))
    });
    let Some(block) = mapping.and_then(Block::map) else { return };
    LISTENING.store(true, Ordering::Relaxed);
    let mut bytes = [0u8; SIZE];
    let mut check = Instant::now() + CHECK;
    let mut joined = 0;
    // SAFETY: both events are open until the end of this function.
    unsafe { SetEvent(ready.0) };
    while !stop.is_cancelled() {
        if unsafe { WaitForSingleObject(data.0, 250) } == WAIT_OBJECT_0 {
            block.copy(&mut bytes);
            // The game goes on at once.
            unsafe { SetEvent(ready.0) };
            let (from, text) = message(&bytes);
            if from == pid {
                line(&text);
            }
        }
        if Instant::now() >= check {
            joined = if holders(&data) > 1 { joined + 1 } else { 0 };
            if joined >= JOINED || !running() {
                break;
            }
            check = Instant::now() + CHECK;
        }
    }
    LISTENING.store(false, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use windows_sys::Win32::System::Diagnostics::Debug::OutputDebugStringA;

    use super::*;

    fn say(text: &str) {
        let text = std::ffi::CString::new(text).unwrap();
        // SAFETY: a NUL-terminated string that outlives the call.
        unsafe { OutputDebugStringA(text.as_ptr().cast()) };
    }

    fn wait_for(what: impl Fn() -> bool) -> bool {
        (0..100).any(|_| {
            std::thread::sleep(Duration::from_millis(50));
            what()
        })
    }

    /// One test, as the names are the whole session's: this process stands in for the game.
    #[test]
    fn lines_arrive_at_once_and_another_tool_goes_first() {
        let heard = Arc::new(Mutex::new(Vec::<String>::new()));
        let has = |text: &str| heard.lock().unwrap().iter().any(|h| h.contains(text));
        let stop = CancellationToken::new();
        let (into, until) = (Arc::clone(&heard), stop.clone());
        let switch = Arc::new(AtomicBool::new(true));
        let on = Arc::clone(&switch);
        let thread = std::thread::spawn(move || {
            let on = || on.load(Ordering::Relaxed);
            follow(std::process::id(), Duration::ZERO, &on, &|l: &str| into.lock().unwrap().push(l.into()), &until);
        });
        assert!(wait_for(listening), "nobody else listens");
        let started = Instant::now();
        for n in 0..50 {
            say(&format!("line {n} OmegaRerollSelection.lua: Diorama setup\n"));
        }
        assert!(started.elapsed() < Duration::from_secs(2), "the writer is not held up");
        assert!(wait_for(|| has("line 49 ")));
        assert_eq!(heard.lock().unwrap().len(), 50, "every line");

        // Another tool opens the same events and block: this one steps back and only looks.
        let open = |name| handle(unsafe { CreateEventW(std::ptr::null(), 0, 0, name) }).unwrap();
        let (ready, _data) = (open(w!("DBWIN_BUFFER_READY")), open(w!("DBWIN_DATA_READY")));
        let (all, size) = (std::ptr::null(), SIZE as u32);
        let block = handle(unsafe {
            CreateFileMappingW(INVALID_HANDLE_VALUE, all, PAGE_READWRITE, 0, size, w!("DBWIN_BUFFER"))
        });
        assert!(wait_for(|| !listening()), "it steps back");
        std::thread::sleep(CHECK * 2);
        unsafe { SetEvent(ready.0) };
        say("seen in passing\n");
        assert!(wait_for(|| has("seen in passing")));
        assert!(!listening());

        // That tool closes, and this one listens again.
        drop((ready, _data, block));
        assert!(wait_for(listening));
        say("back again\n");
        assert!(wait_for(|| has("back again")));

        // Switched off in Settings: it lets go of everything.
        switch.store(false, Ordering::Relaxed);
        thread.join().unwrap();
        assert!(!listening() && !someone_listens(), "nothing is left for the game to wait on");
    }
}
