//! this_file: tools/overlay/crates/recording/src/vexy_capture.rs
//!
//! What the recorder does not capture, written beside what it does (`vexy-events.json` in each
//! segment's folder, next to `cursor.json`):
//!
//! - `text`: the characters typing produced. The recorder polls which keys are down, which says
//!   "Shift and 2" but not "@", and nothing at all for dead keys, other layouts or input methods.
//! - `scroll`: wheel and trackpad scrolling, which the pointer's position does not show.
//! - `caret`: where the text insertion point is, and in which application, a few times a second.
//!   Vexy Social follows the pointer; while someone types, the pointer is parked and the action is
//!   at the caret.
//! - `private`: stretches during which nothing was captured because the person asked for it
//!   (Control+Option+Command+P, again to end it; a notification says so both times). The recorder's
//!   own key capture asks `private()` and records no keys meanwhile. Password fields need no chord: macOS gives event taps nothing
//!   while secure input is on.
//!
//! The recorder's loop owns one `Capture`, tells it the time (`poll`), and tells it when to write
//! (`flush`). Times are the loop's own milliseconds, the clock of `cursor.json`. Positions are
//! global screen points, as macOS reports them, and every caret sample carries the pointer's
//! position in the same units: the exporter pairs those with the pointer's recorded positions and
//! works out where a caret lies in the recording, whatever was recorded (a display, a window, an
//! area), without this file having to know the recorder's cropping.
//!
//! Needs the Accessibility permission the app already asks for. Without it, or on other systems,
//! nothing is captured, and the file is still written to say so: `"source": "none: why"`.

use std::path::{Path, PathBuf};

use serde::Serialize;

pub const FILE_NAME: &str = "vexy-events.json";
const CARET_EVERY_MS: f64 = 200.0;
/// Screen points the pointer must have moved for a sample to be worth keeping for that alone.
const POINTER_MOVED: f64 = 40.0;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Text {
    pub t: f64,
    pub s: String,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Scroll {
    pub t: f64,
    pub dx: f64,
    pub dy: f64,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Caret {
    pub t: f64,
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    /// The pointer at the same moment, in the same units: see the module's note on positions.
    pub px: f64,
    pub py: f64,
    pub app: String,
    /// "caret": the insertion point itself. "field": the application does not say where that is
    /// (most terminals), so this is the frame of whatever has the keyboard focus instead.
    pub kind: &'static str,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Private {
    pub from: f64,
    /// None while it is still on (the recording ended in private).
    pub to: Option<f64>,
}

#[derive(Serialize, Default, Debug)]
pub struct Events {
    pub version: u32,
    /// Where the events came from: "tap", or "none: why". With none, the recorder's own polled key
    /// events are all there is, and the exporter shows keys by their names.
    pub source: String,
    pub text: Vec<Text>,
    pub scroll: Vec<Scroll>,
    pub caret: Vec<Caret>,
    pub private: Vec<Private>,
}

/// What the event tap hands over, before it has a time.
#[derive(Debug, Clone, PartialEq)]
pub enum Raw {
    Text(String),
    Scroll { dx: f64, dy: f64 },
    TogglePrivate,
}

/// Characters worth keeping from a key press: what it typed, not what it did. Control characters
/// (Return, Tab, Escape, Backspace, arrows as macOS reports them in the private-use block) are the
/// recorder's own key events' business.
pub fn typed(text: &str) -> Option<String> {
    let kept: String = text
        .chars()
        .filter(|c| !c.is_control() && !('\u{f700}'..='\u{f8ff}').contains(c))
        .collect();
    (!kept.is_empty()).then_some(kept)
}

/// The bookkeeping, apart from where events come from: times, privacy, coalescing.
#[derive(Default)]
pub struct Log {
    events: Events,
    last_caret_at: Option<f64>,
}

impl Log {
    pub fn private(&self) -> bool {
        self.events.private.last().is_some_and(|p| p.to.is_none())
    }

    pub fn take(&mut self, raw: Vec<Raw>, now: f64) {
        let mut scrolled = (0.0, 0.0);
        for event in raw {
            match event {
                Raw::TogglePrivate => match self.events.private.last_mut() {
                    Some(open) if open.to.is_none() => open.to = Some(now),
                    _ => self.events.private.push(Private { from: now, to: None }),
                },
                _ if self.private() => {}
                Raw::Text(s) => match self.events.text.last_mut() {
                    // Keys arrive faster than the loop turns; what came in one turn is one entry.
                    Some(last) if last.t == now => last.s.push_str(&s),
                    _ => self.events.text.push(Text { t: now, s }),
                },
                Raw::Scroll { dx, dy } => scrolled = (scrolled.0 + dx, scrolled.1 + dy),
            }
        }
        if scrolled != (0.0, 0.0) {
            self.events.scroll.push(Scroll { t: now, dx: scrolled.0, dy: scrolled.1 });
        }
    }

    pub fn caret_due(&self, now: f64) -> bool {
        !self.private() && self.last_caret_at.is_none_or(|at| now - at >= CARET_EVERY_MS)
    }

    /// A sample is kept when it says something new. That is a caret that moved, or a pointer that
    /// did: the exporter places carets by pairing the pointer's position here with its recorded
    /// one, and needs the pointer seen in places well apart. A caret that sits still while the
    /// pointer crosses the screen must therefore still leave samples; one that sits still under a
    /// still pointer is one entry.
    pub fn caret(&mut self, now: f64, sample: Option<Caret>) {
        self.last_caret_at = Some(now);
        let Some(sample) = sample else { return };
        let news = self.events.caret.last().is_none_or(|last| {
            (last.x, last.y, last.w, last.h, &last.app, last.kind)
                != (sample.x, sample.y, sample.w, sample.h, &sample.app, sample.kind)
                || (last.px - sample.px).abs() >= POINTER_MOVED
                || (last.py - sample.py).abs() >= POINTER_MOVED
        });
        if news {
            self.events.caret.push(Caret { t: now, ..sample });
        }
    }

    pub fn is_empty(&self) -> bool {
        let e = &self.events;
        e.text.is_empty() && e.scroll.is_empty() && e.caret.is_empty() && e.private.is_empty()
    }

    pub fn to_json(&self, source: &str) -> String {
        let mut events = serde_json::to_value(&self.events).unwrap_or_default();
        events["version"] = 1.into();
        events["source"] = source.into();
        events.to_string()
    }
}

/// Starting a listener on its own thread, as a handshake: the thread offers its handle, and
/// listens only once the caller has taken it. A caller that gave up waiting has no handle to stop
/// the thread with, so a late thread must not go on listening to someone's keys on its own.
#[cfg(any(target_os = "macos", test))]
mod handover {
    use std::sync::mpsc::{Receiver, Sender};
    use std::time::Duration;

    /// The thread's side. False: nobody took the handle, so the thread must stop now.
    pub fn offer<T>(started: &Sender<Option<T>>, taken: &Receiver<()>, handle: T) -> bool {
        started.send(Some(handle)).is_ok() && taken.recv().is_ok()
    }

    /// The caller's side. Dropping `taken` unanswered is what tells a late thread to stop.
    pub fn accept<T>(started: &Receiver<Option<T>>, taken: Sender<()>, wait: Duration) -> Result<T, &'static str> {
        match started.recv_timeout(wait) {
            Ok(Some(handle)) => taken.send(()).map(|()| handle).map_err(|_| "the event tap stopped at once"),
            Ok(None) => Err("the event tap was refused"),
            Err(_) => Err("the event tap did not start in time"),
        }
    }
}

pub struct Capture {
    path: Option<PathBuf>,
    log: Log,
    source: platform::Source,
}

impl Capture {
    /// `beside` is the segment's `cursor.json`; ours goes next to it. None: nothing is captured.
    pub fn start(beside: Option<&Path>) -> Self {
        let path = beside.and_then(Path::parent).map(|dir| dir.join(FILE_NAME));
        let source = if path.is_some() { platform::Source::start() } else { platform::Source::none("no cursor file") };
        Self { path, log: Log::default(), source }
    }

    pub fn private(&self) -> bool {
        self.log.private()
    }

    pub fn poll(&mut self, now_ms: f64) {
        let raw = self.source.drain();
        let was = self.log.private();
        self.log.take(raw, now_ms);
        if self.log.private() != was {
            // Someone who asks for privacy must be able to see that they got it, and when it ended.
            platform::announce(self.log.private());
        }
        if self.source.active() && self.log.caret_due(now_ms) {
            let sample = platform::caret();
            self.log.caret(now_ms, sample);
        }
    }

    /// Written whole each time, beside the target and moved into place: a crash leaves the last
    /// complete file, never half of one. Nothing captured from a working source, nothing written;
    /// a source that could not be had is itself worth saying, so that a recording with no typed
    /// text can be told from one where nothing was typed.
    pub fn flush(&self) {
        let Some(path) = &self.path else { return };
        if self.log.is_empty() && self.source.active() {
            return;
        }
        let staged = path.with_extension("json.writing");
        if std::fs::write(&staged, self.log.to_json(&self.source.state())).is_ok() {
            let _ = std::fs::rename(&staged, path);
        }
    }
}

#[cfg(target_os = "macos")]
mod platform {
    use super::{Caret, Raw, typed};
    use core_foundation::base::{CFRelease, CFTypeRef, TCFType};
    use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
    use core_foundation::string::{CFString, CFStringRef};
    use core_graphics::event::{
        CGEvent, CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement, CGEventType,
        EventField,
    };
    use core_graphics::event_source::{CGEventSource, CGEventSourceStateID};
    use core_graphics::geometry::{CGPoint, CGRect, CGSize};
    use foreign_types_shared::ForeignType;
    use std::ffi::c_void;
    use std::sync::mpsc::{Receiver, Sender, channel};

    const KEY_P: i64 = 35;

    #[link(name = "ApplicationServices", kind = "framework")]
    unsafe extern "C" {
        fn CGEventKeyboardGetUnicodeString(
            event: *mut c_void,
            max_length: std::ffi::c_ulong,
            actual_length: *mut std::ffi::c_ulong,
            unicode_string: *mut u16,
        );
        fn AXIsProcessTrusted() -> bool;
        fn AXUIElementCreateApplication(pid: i32) -> CFTypeRef;
        fn AXUIElementCopyAttributeValue(element: CFTypeRef, attribute: CFStringRef, value: *mut CFTypeRef) -> i32;
        fn AXUIElementCopyParameterizedAttributeValue(
            element: CFTypeRef,
            attribute: CFStringRef,
            parameter: CFTypeRef,
            value: *mut CFTypeRef,
        ) -> i32;
        fn AXValueGetValue(value: CFTypeRef, kind: u32, out: *mut c_void) -> bool;
    }
    const AX_VALUE_CGPOINT: u32 = 1;
    const AX_VALUE_CGSIZE: u32 = 2;
    const AX_VALUE_CGRECT: u32 = 3;

    pub struct Source {
        events: Option<Receiver<Raw>>,
        run_loop: Option<CFRunLoop>,
        why_not: &'static str,
    }

    impl Source {
        pub fn none(why_not: &'static str) -> Self {
            Self { events: None, run_loop: None, why_not }
        }

        pub fn state(&self) -> String {
            if self.active() { "tap".into() } else { format!("none: {}", self.why_not) }
        }

        pub fn start() -> Self {
            if !unsafe { AXIsProcessTrusted() } {
                tracing::info!("vexy capture: no Accessibility permission, so no typed text, scroll or caret");
                return Self::none("no Accessibility permission");
            }
            let (events_tx, events) = channel();
            let (loop_tx, loop_rx) = channel();
            let (taken_tx, taken_rx) = channel();
            std::thread::spawn(move || tap_thread(events_tx, loop_tx, taken_rx));
            // The thread says whether the tap could be made; its run loop is how it is stopped.
            match super::handover::accept(&loop_rx, taken_tx, std::time::Duration::from_secs(2)) {
                Ok(run_loop) => Self { events: Some(events), run_loop: Some(run_loop), why_not: "" },
                Err(why_not) => Self::none(why_not),
            }
        }

        pub fn active(&self) -> bool {
            self.events.is_some()
        }

        pub fn drain(&self) -> Vec<Raw> {
            self.events.as_ref().map(|events| events.try_iter().collect()).unwrap_or_default()
        }
    }

    impl Drop for Source {
        fn drop(&mut self) {
            if let Some(run_loop) = self.run_loop.take() {
                run_loop.stop();
            }
        }
    }

    fn tap_thread(events: Sender<Raw>, started: Sender<Option<CFRunLoop>>, taken: Receiver<()>) {
        let tap = CGEventTap::new(
            CGEventTapLocation::Session,
            CGEventTapPlacement::TailAppendEventTap,
            CGEventTapOptions::ListenOnly,
            vec![CGEventType::KeyDown, CGEventType::ScrollWheel],
            move |_proxy, kind, event| {
                if let Some(raw) = read(kind, event) {
                    let _ = events.send(raw);
                }
                None
            },
        );
        let Ok(tap) = tap else {
            tracing::warn!("vexy capture: the event tap could not be created");
            let _ = started.send(None);
            return;
        };
        let Ok(source) = tap.mach_port.create_runloop_source(0) else {
            let _ = started.send(None);
            return;
        };
        let run_loop = CFRunLoop::get_current();
        run_loop.add_source(&source, unsafe { kCFRunLoopCommonModes });
        // Listening begins only once the caller holds the run loop that stops it. Too late, and the
        // tap is dropped here, never enabled.
        if !super::handover::offer(&started, &taken, run_loop) {
            tracing::warn!("vexy capture: the event tap came up too late and was given up");
            return;
        }
        tap.enable();
        CFRunLoop::run_current();
    }

    fn read(kind: CGEventType, event: &CGEvent) -> Option<Raw> {
        match kind {
            CGEventType::ScrollWheel => {
                let dy = event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_1);
                let dx = event.get_double_value_field(EventField::SCROLL_WHEEL_EVENT_POINT_DELTA_AXIS_2);
                (dx != 0.0 || dy != 0.0).then_some(Raw::Scroll { dx, dy })
            }
            CGEventType::KeyDown => {
                let flags = event.get_flags();
                let chord = CGEventFlags::CGEventFlagControl | CGEventFlags::CGEventFlagAlternate | CGEventFlags::CGEventFlagCommand;
                let repeat = event.get_integer_value_field(EventField::KEYBOARD_EVENT_AUTOREPEAT) != 0;
                if flags.contains(chord) && event.get_integer_value_field(EventField::KEYBOARD_EVENT_KEYCODE) == KEY_P {
                    return (!repeat).then_some(Raw::TogglePrivate);
                }
                // With Command or Control held a key is a shortcut, not typing.
                if flags.intersects(CGEventFlags::CGEventFlagCommand | CGEventFlags::CGEventFlagControl) {
                    return None;
                }
                let mut buffer = [0u16; 8];
                let mut length: std::ffi::c_ulong = 0;
                unsafe {
                    CGEventKeyboardGetUnicodeString(
                        event.as_ptr() as *mut c_void,
                        buffer.len() as std::ffi::c_ulong,
                        &mut length,
                        buffer.as_mut_ptr(),
                    );
                }
                let length = (length as usize).min(buffer.len());
                typed(&String::from_utf16_lossy(&buffer[..length])).map(Raw::Text)
            }
            _ => None,
        }
    }

    /// An owned Core Foundation value that came from a "Copy" call.
    struct Owned(CFTypeRef);

    impl Drop for Owned {
        fn drop(&mut self) {
            unsafe { CFRelease(self.0) }
        }
    }

    fn attribute(element: CFTypeRef, name: &str) -> Option<Owned> {
        let name = CFString::new(name);
        let mut value: CFTypeRef = std::ptr::null();
        let status = unsafe { AXUIElementCopyAttributeValue(element, name.as_concrete_TypeRef(), &mut value) };
        (status == 0 && !value.is_null()).then(|| Owned(value))
    }

    fn pointer() -> CGPoint {
        CGEventSource::new(CGEventSourceStateID::CombinedSessionState)
            .and_then(CGEvent::new)
            .map(|event| event.location())
            .unwrap_or(CGPoint::new(0.0, 0.0))
    }

    fn app_name(pid: i32) -> String {
        // The executable's name is enough to tell a terminal from a browser, and costs no Objective-C.
        let mut buffer = [0u8; 4096];
        let length = unsafe { libc_proc_pidpath(pid, buffer.as_mut_ptr() as *mut c_void, buffer.len() as u32) };
        let path = String::from_utf8_lossy(&buffer[..length.max(0) as usize]).to_string();
        path.rsplit('/').next().unwrap_or_default().to_string()
    }

    #[link(name = "proc")]
    unsafe extern "C" {
        #[link_name = "proc_pidpath"]
        fn libc_proc_pidpath(pid: i32, buffer: *mut c_void, size: u32) -> i32;
    }

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    /// A notification, through the system's own script runner: it needs no window of ours, no
    /// application handle, and works from whatever thread the recorder's loop runs on.
    pub fn announce(private: bool) {
        let (title, body) = if private {
            ("Vexy Screensese: private", "Keys, typed text, scrolling and the caret are not being recorded. Control+Option+Command+P ends it.")
        } else {
            ("Vexy Screensese: recording input again", "Keys, typed text, scrolling and the caret are being recorded.")
        };
        let script = format!("display notification {body:?} with title {title:?}");
        let _ = std::process::Command::new("/usr/bin/osascript")
            .args(["-e", &script])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn();
    }

    fn frontmost_pid() -> Option<i32> {
        use objc::{msg_send, sel, sel_impl};
        unsafe {
            let class = objc::runtime::Class::get("NSWorkspace")?;
            let workspace: *mut objc::runtime::Object = msg_send![class, sharedWorkspace];
            let application: *mut objc::runtime::Object = msg_send![workspace, frontmostApplication];
            if application.is_null() {
                return None;
            }
            let pid: i32 = msg_send![application, processIdentifier];
            (pid > 0).then_some(pid)
        }
    }

    fn caret_rect(focused: CFTypeRef) -> Option<CGRect> {
        let range = attribute(focused, "AXSelectedTextRange")?;
        let name = CFString::new("AXBoundsForRange");
        let mut bounds: CFTypeRef = std::ptr::null();
        let status =
            unsafe { AXUIElementCopyParameterizedAttributeValue(focused, name.as_concrete_TypeRef(), range.0, &mut bounds) };
        if status != 0 || bounds.is_null() {
            return None;
        }
        let bounds = Owned(bounds);
        let mut rect = CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(0.0, 0.0));
        let read = unsafe { AXValueGetValue(bounds.0, AX_VALUE_CGRECT, &mut rect as *mut CGRect as *mut c_void) };
        // Some applications answer with an empty rectangle at the origin.
        (read && rect.size.height > 0.0).then_some(rect)
    }

    fn field_rect(focused: CFTypeRef) -> Option<CGRect> {
        let (position, size) = (attribute(focused, "AXPosition")?, attribute(focused, "AXSize")?);
        let (mut origin, mut extent) = (CGPoint::new(0.0, 0.0), CGSize::new(0.0, 0.0));
        let read = unsafe {
            AXValueGetValue(position.0, AX_VALUE_CGPOINT, &mut origin as *mut CGPoint as *mut c_void)
                && AXValueGetValue(size.0, AX_VALUE_CGSIZE, &mut extent as *mut CGSize as *mut c_void)
        };
        (read && extent.width > 0.0 && extent.height > 0.0).then(|| CGRect::new(&origin, &extent))
    }

    /// The insertion point of whatever has the keyboard focus, if the application says where that
    /// is (native text views, browsers, most editors); otherwise the frame of what has the focus.
    pub fn caret() -> Option<Caret> {
        // Through the frontmost application. Asking the system-wide element for the focus answers
        // "cannot complete" (-25204) as often as not; asking the application itself does not.
        let pid = frontmost_pid()?;
        let application = Owned(unsafe { AXUIElementCreateApplication(pid) });
        if application.0.is_null() {
            return None;
        }
        let focused = attribute(application.0, "AXFocusedUIElement")?;
        let (rect, kind) = match caret_rect(focused.0) {
            Some(rect) => (rect, "caret"),
            None => (field_rect(focused.0)?, "field"),
        };
        if !(rect.origin.x.is_finite() && rect.origin.y.is_finite()) {
            return None;
        }
        let at = pointer();
        Some(Caret {
            t: 0.0,
            x: rect.origin.x,
            y: rect.origin.y,
            w: rect.size.width,
            h: rect.size.height,
            px: at.x,
            py: at.y,
            app: app_name(pid),
            kind,
        })
    }
}

#[cfg(not(target_os = "macos"))]
mod platform {
    use super::{Caret, Raw};

    pub struct Source;

    impl Source {
        pub fn none(_why_not: &'static str) -> Self {
            Self
        }
        pub fn start() -> Self {
            Self
        }
        pub fn state(&self) -> String {
            "none: not captured on this platform yet".into()
        }
        pub fn active(&self) -> bool {
            false
        }
        pub fn drain(&self) -> Vec<Raw> {
            Vec::new()
        }
    }

    pub fn caret() -> Option<Caret> {
        None
    }

    pub fn announce(_private: bool) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caret(x: f64, app: &str) -> Option<Caret> {
        Some(Caret { t: 0.0, x, y: 10.0, w: 1.0, h: 16.0, px: 5.0, py: 6.0, app: app.into(), kind: "caret" })
    }

    #[test]
    fn typed_keeps_what_was_written_and_drops_what_was_done() {
        assert_eq!(typed("@"), Some("@".into()));
        assert_eq!(typed("é"), Some("é".into()));
        assert_eq!(typed("\r"), None, "Return");
        assert_eq!(typed("\u{7f}"), None, "Backspace");
        assert_eq!(typed("\u{f700}"), None, "an arrow key, as macOS reports it");
        assert_eq!(typed("a\u{1b}"), Some("a".into()));
    }

    #[test]
    fn what_arrives_in_one_turn_of_the_loop_is_one_entry() {
        let mut log = Log::default();
        log.take(vec![Raw::Text("h".into()), Raw::Text("i".into()), Raw::Scroll { dx: 0.0, dy: -3.0 }, Raw::Scroll { dx: 1.0, dy: -2.0 }], 16.0);
        log.take(vec![Raw::Text("!".into())], 32.0);
        assert_eq!(log.events.text, [Text { t: 16.0, s: "hi".into() }, Text { t: 32.0, s: "!".into() }]);
        assert_eq!(log.events.scroll, [Scroll { t: 16.0, dx: 1.0, dy: -5.0 }]);
    }

    #[test]
    fn while_private_nothing_is_kept_and_the_stretch_is_on_record() {
        let mut log = Log::default();
        log.take(vec![Raw::Text("a".into())], 10.0);
        log.take(vec![Raw::TogglePrivate, Raw::Text("secret".into()), Raw::Scroll { dx: 0.0, dy: 9.0 }], 20.0);
        assert!(log.private() && !log.caret_due(500.0));
        log.take(vec![Raw::Text("more".into())], 30.0);
        log.take(vec![Raw::TogglePrivate, Raw::Text("b".into())], 40.0);
        assert!(!log.private());
        assert_eq!(log.events.text, [Text { t: 10.0, s: "a".into() }, Text { t: 40.0, s: "b".into() }]);
        assert!(log.events.scroll.is_empty());
        assert_eq!(log.events.private, [Private { from: 20.0, to: Some(40.0) }]);
        log.take(vec![Raw::TogglePrivate], 50.0);
        assert_eq!(log.events.private[1], Private { from: 50.0, to: None }, "still on when the recording ends");
    }

    #[test]
    fn the_caret_is_asked_for_a_few_times_a_second_and_kept_only_when_it_moved() {
        let mut log = Log::default();
        assert!(log.caret_due(0.0));
        log.caret(0.0, caret(100.0, "Terminal"));
        assert!(!log.caret_due(150.0) && log.caret_due(200.0));
        log.caret(200.0, caret(100.0, "Terminal"));
        log.caret(400.0, None);
        log.caret(600.0, caret(108.0, "Terminal"));
        log.caret(800.0, caret(108.0, "Safari"));
        let kept: Vec<(f64, f64, &str)> = log.events.caret.iter().map(|c| (c.t, c.x, c.app.as_str())).collect();
        assert_eq!(kept, [(0.0, 100.0, "Terminal"), (600.0, 108.0, "Terminal"), (800.0, 108.0, "Safari")]);
    }

    #[test]
    fn a_still_caret_under_a_moving_pointer_still_leaves_the_samples_that_place_it() {
        let mut log = Log::default();
        let at = |px: f64| Some(Caret { px, ..caret(100.0, "Notes").unwrap() });
        log.caret(0.0, at(5.0));
        log.caret(200.0, at(20.0)); // the pointer barely moved: nothing new
        log.caret(400.0, at(600.0));
        log.caret(600.0, at(1205.0));
        let seen: Vec<f64> = log.events.caret.iter().map(|c| c.px).collect();
        assert_eq!(seen, [5.0, 600.0, 1205.0], "the exporter can fit a line through these");
    }

    /// The exporter reads what this writes. The same file is a fixture of its tests
    /// (`screensese/tests/fixtures/vexy-events.json`; a tooling test holds the two copies equal),
    /// so neither side can change the format without the other's tests noticing.
    #[test]
    fn what_is_written_is_what_the_exporter_is_tested_against() {
        let mut log = Log::default();
        log.caret(0.0, caret(100.0, "Terminal"));
        log.take(vec![Raw::Text("h".into()), Raw::Text("i".into()), Raw::Scroll { dx: 1.0, dy: -5.0 }], 16.0);
        log.take(vec![Raw::TogglePrivate], 20.0);
        log.take(vec![Raw::TogglePrivate], 40.0);
        log.take(vec![Raw::TogglePrivate], 50.0);
        log.caret(
            600.0,
            Some(Caret { t: 0.0, x: 900.0, y: 10.0, w: 300.0, h: 40.0, px: 1205.0, py: 6.0, app: "Safari".into(), kind: "field" }),
        );
        let written: serde_json::Value = serde_json::from_str(&log.to_json("tap")).unwrap();
        let fixture: serde_json::Value = serde_json::from_str(include_str!("vexy-events.fixture.json")).unwrap();
        assert_eq!(written, fixture);
    }

    #[test]
    fn a_listener_that_comes_up_after_the_caller_gave_up_is_told_to_stop() {
        use super::handover::{accept, offer};
        use std::sync::mpsc::channel;
        use std::time::Duration;

        let (started_tx, started_rx) = channel::<Option<u8>>();
        let (taken_tx, taken_rx) = channel();
        let late = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            offer(&started_tx, &taken_rx, 7)
        });
        assert_eq!(accept(&started_rx, taken_tx, Duration::from_millis(10)), Err("the event tap did not start in time"));
        drop(started_rx);
        assert!(!late.join().unwrap(), "nobody holds its handle, so it must not start listening");

        let (started_tx, started_rx) = channel::<Option<u8>>();
        let (taken_tx, taken_rx) = channel();
        let prompt = std::thread::spawn(move || offer(&started_tx, &taken_rx, 7));
        assert_eq!(accept(&started_rx, taken_tx, Duration::from_secs(2)), Ok(7));
        assert!(prompt.join().unwrap(), "taken in time: it listens");

        let (started_tx, started_rx) = channel::<Option<u8>>();
        let (taken_tx, _taken_rx) = channel();
        started_tx.send(None).unwrap();
        assert_eq!(accept(&started_rx, taken_tx, Duration::from_secs(2)), Err("the event tap was refused"));
    }

    #[test]
    fn the_file_is_versioned_json_and_is_only_written_when_there_is_something_to_say() {
        let dir = std::env::temp_dir().join(format!("vexy-capture-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let read = || -> serde_json::Value {
            serde_json::from_str(&std::fs::read_to_string(dir.join(FILE_NAME)).unwrap()).unwrap()
        };
        let mut capture =
            Capture { path: Some(dir.join(FILE_NAME)), log: Log::default(), source: platform::Source::none("refused") };
        capture.flush();
        let source = read()["source"].as_str().unwrap().to_owned();
        assert!(source.starts_with("none: "), "a source that could not be had is said, with why: {source}");
        assert_eq!(read()["text"], serde_json::json!([]));
        capture.log.take(vec![Raw::Text("ok".into())], 5.0);
        capture.flush();
        let written = read();
        assert_eq!(written["version"], 1);
        assert_eq!(written["text"][0], serde_json::json!({"t": 5.0, "s": "ok"}));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1, "no staging file left");
        assert!(Capture::start(None).path.is_none(), "no cursor file, no capture");
        std::fs::remove_dir_all(&dir).ok();
    }
}
