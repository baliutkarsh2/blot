//! How he knows that there is music. Music and Spotify tell every program on the
//! Mac when they start and stop, and macOS says which programs are sending sound
//! to the speakers. No sound is opened, heard or kept, and nothing here needs a
//! permission or keeps the speakers awake.

use std::ptr::NonNull;

use blot_core::Music;
use objc2::rc::Retained;
use objc2::runtime::NSObject;
use objc2::{define_class, msg_send, sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSRunningApplication, NSWorkspace, NSWorkspaceApplicationKey, NSWorkspaceDidTerminateApplicationNotification};
use objc2_core_audio::*;
use objc2_core_foundation::{CFRetained, CFString};
use objc2_foundation::*;

use crate::app::{post, Msg};
use crate::eyes::audio;
use crate::tune::{self, Tune, TALKERS};

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "BlotEars"]
    struct Listener;

    unsafe impl NSObjectProtocol for Listener {}

    impl Listener {
        /// The message also says which song it is. That part is left alone.
        #[unsafe(method(said:))]
        fn said(&self, n: &NSNotification) {
            let name = n.name().to_string();
            let state = n.userInfo().and_then(|i| i.objectForKey(ns_string!("Player State")));
            let state = state.and_then(|s| s.downcast::<NSString>().ok());
            if let (Some(who), Some(state)) = (TALKERS.iter().position(|t| t.1 == name), state) {
                post(Msg::Player(who, state.to_string() == "Playing"));
            }
        }
        #[unsafe(method(quit:))]
        fn quit(&self, n: &NSNotification) {
            let app = n.userInfo().and_then(|i| i.objectForKey(unsafe { NSWorkspaceApplicationKey }));
            let app = app.and_then(|a| a.downcast::<NSRunningApplication>().ok());
            if let Some(who) = app.and_then(|a| a.bundleIdentifier()).and_then(|b| tune::talker(&b.to_string())) {
                post(Msg::Player(who, false));
            }
        }
    }
);

pub struct Ears {
    pub tune: Tune,
    /// The centres do not keep it alive, so this does.
    _listener: Retained<Listener>,
}

impl Ears {
    pub fn new(mtm: MainThreadMarker) -> Ears {
        let l: Retained<Listener> = unsafe { msg_send![Listener::alloc(mtm), init] };
        let all = NSDistributedNotificationCenter::defaultCenter();
        for (_, name) in TALKERS {
            // An app that is not in front would otherwise hear all of it much later.
            let (name, now) = (NSString::from_str(name), NSNotificationSuspensionBehavior::DeliverImmediately);
            unsafe { all.addObserver_selector_name_object_suspensionBehavior(&l, sel!(said:), Some(&name), None, now) };
        }
        let apps = NSWorkspace::sharedWorkspace().notificationCenter();
        let gone = unsafe { NSWorkspaceDidTerminateApplicationNotification };
        unsafe { apps.addObserver_selector_name_object(&l, sel!(quit:), Some(gone), None) };
        Ears { tune: Tune::default(), _listener: l }
    }

    /// `now` is in seconds. As long as he has no wish to dance, nothing is asked.
    pub fn music(&mut self, wanted: bool, now: f64) -> Option<Music> {
        if !wanted {
            return None;
        }
        if self.tune.curious(now) {
            let names = sounding();
            self.tune.look(now, names.iter().map(String::as_str));
        }
        self.tune.music(now)
    }
}

/// Every program that is connected to the sound system. None before macOS 14.2.
fn programs() -> Option<Vec<u32>> {
    let mut at = AudioObjectPropertyAddress {
        mSelector: kAudioHardwarePropertyProcessObjectList,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let (system, none) = (kAudioObjectSystemObject as u32, std::ptr::null());
    let mut size = 0u32;
    if unsafe { AudioObjectGetPropertyDataSize(system, NonNull::from(&mut at), 0, none, NonNull::from(&mut size)) } != 0 {
        return None;
    }
    let mut all = vec![0u32; size as usize / 4];
    let to = NonNull::new(all.as_mut_ptr())?.cast();
    if unsafe { AudioObjectGetPropertyData(system, NonNull::from(&mut at), 0, none, NonNull::from(&mut size), to) } != 0 {
        return None;
    }
    all.truncate(size as usize / 4);
    Some(all)
}

fn is(program: u32, what: u32) -> bool {
    audio::<u32>(program, what, kAudioObjectPropertyScopeGlobal).is_some_and(|n| n != 0)
}

/// What the programs that send sound to the speakers are called, such as
/// com.apple.Music.
pub fn sounding() -> Vec<String> {
    let all = programs().unwrap_or_default().into_iter();
    all.filter(|p| is(*p, kAudioProcessPropertyIsRunningOutput)).filter_map(name).collect()
}

fn name(program: u32) -> Option<String> {
    let s: usize = audio(program, kAudioProcessPropertyBundleID, kAudioObjectPropertyScopeGlobal)?;
    // Whoever asks for the name has to let go of it.
    let s = NonNull::new(s as *mut CFString)?;
    Some(unsafe { CFRetained::from_raw(s) }.to_string())
}

/// Whether any program takes in sound. None if macOS does not say.
pub fn recording() -> Option<bool> {
    Some(programs()?.into_iter().any(|p| is(p, kAudioProcessPropertyIsRunningInput)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what a look costs, for the Macs at GitHub.
    #[test]
    fn a_look_is_cheap() {
        let t = std::time::Instant::now();
        let all = programs();
        println!("{:?} programs, found in {:?}", all.map(|a| a.len()), t.elapsed());
        let t = std::time::Instant::now();
        for _ in 0..20 {
            sounding();
        }
        println!("a look takes {:?}, {:?} make a sound, recording {:?}", t.elapsed() / 20, sounding(), recording());
        assert!(t.elapsed().as_secs_f32() < 4.0);
    }
}
