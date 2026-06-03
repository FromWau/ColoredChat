//! FromWau.ColoredChat — native send-side chat color tags.
//!
//! Detours engine.dll `ClientSayText` (RVA 0x54780), the function EVERY outgoing
//! chat path funnels through (chat box, `say`, `say_team`, script ClientCommand).
//! In the hook we expand Server-Utilities format tokens (`%H`/`%T`/`%E`/... and
//! `#rrggbb` hex) into ANSI escape codes BEFORE the message is transmitted, so the
//! real color goes on the wire and EVERY Northstar client sees it — only the sender
//! needs this plugin. The format matches a default-themed Server Utilities server
//! (see coloredchat-core), so typed messages render identically to server messages.
//!
//! Signature (Win64 = Rust `extern "C"` on x86_64-windows: rcx,rdx,r8,r9):
//!   void ClientSayText(void* a1, const char* message, uint64_t isIngameChat, bool isTeamChat)
//!
//! Uses retour's `GenericDetour` (stable-compatible; the `static_detour!` macro
//! needs nightly).

use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

use retour::GenericDetour;
use rrplug::offset_functions;
use rrplug::prelude::*;

type SayFn = unsafe extern "C" fn(*mut c_void, *const c_char, u64, bool);

// Resolve ClientSayText from engine.dll at load. try_init is a no-op for
// non-engine dlls, so calling it from on_dll_load for every dll is safe.
offset_functions! {
    ENGINE_SAY + EngineSay for WhichDll::Engine => {
        client_say_text = unsafe extern "C" fn(*mut c_void, *const c_char, u64, bool) where offset(0x54780);
    }
}

static DETOUR: OnceLock<GenericDetour<SayFn>> = OnceLock::new();
static INSTALLED: AtomicBool = AtomicBool::new(false);

/// The detour: expand tags in `message`, then call the original via the trampoline.
unsafe extern "C" fn say_detour(a1: *mut c_void, message: *const c_char, is_ingame: u64, is_team: bool) {
    // Build a rewritten CString only if the message actually contains a tag.
    let rewritten: Option<CString> = if message.is_null() {
        None
    } else {
        // SAFETY: the engine/caller passes a valid NUL-terminated C string.
        let raw = unsafe { CStr::from_ptr(message) };
        raw.to_str()
            .ok()
            .and_then(coloredchat_core::expand_tags)
            .and_then(|s| CString::new(s).ok())
    };

    let Some(detour) = DETOUR.get() else { return };
    // SAFETY: call the original through the trampoline. The rewritten CString
    // outlives this call; otherwise pass the untouched original pointer.
    unsafe {
        match &rewritten {
            Some(c) => detour.call(a1, c.as_ptr(), is_ingame, is_team),
            None => detour.call(a1, message, is_ingame, is_team),
        }
    }
}

fn install_hook(target: SayFn) {
    if INSTALLED.swap(true, Ordering::SeqCst) {
        return; // on_dll_load fires per-dll; install exactly once
    }
    let detour = match unsafe { GenericDetour::<SayFn>::new(target, say_detour) } {
        Ok(d) => d,
        Err(e) => {
            log::error!("ClientSayText detour creation failed: {e}");
            return;
        }
    };
    // Store BEFORE enabling so say_detour can always find the trampoline.
    if DETOUR.set(detour).is_err() {
        return;
    }
    if let Err(e) = unsafe { DETOUR.get().unwrap().enable() } {
        log::error!("ClientSayText detour enable failed: {e}");
        return;
    }
    log::info!("ClientSayText detour installed (engine.dll+0x54780) — <tag> color on send is live");
}

pub struct ColoredChat;

impl Plugin for ColoredChat {
    const PLUGIN_INFO: PluginInfo = PluginInfo::new(
        c"FromWau.ColoredChat",
        c"COLORCHAT", // log tag — MUST be exactly 9 chars
        c"COLOREDCHAT",
        PluginContext::CLIENT,
    );

    fn new(_reloaded: bool) -> Self {
        Self
    }

    fn on_dll_load(&self, _engine: Option<&EngineData>, dll_ptr: &DLLPointer, _token: EngineToken) {
        unsafe { EngineSay::try_init(dll_ptr, &ENGINE_SAY) };
        if let Some(f) = ENGINE_SAY.get() {
            install_hook(f.client_say_text);
        }
    }
}

entry!(ColoredChat);
