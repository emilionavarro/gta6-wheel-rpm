// Modified 2026-12-19 for the independent RPM Dial fork. See NOTICE.md.
// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the runner's already-open SDL wheel. No new device, acquisition,
//! motor effects, OS input or changes to the gamepad mapping.
use std::ffi::c_void;
use std::time::{Duration, Instant};
use wheel_core::types::RawWheel;
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleExW, GetProcAddress};

type Ptr = *mut c_void;
type Lock = unsafe extern "C" fn();
type Count = unsafe extern "C" fn(Ptr) -> i32;
type Identity = unsafe extern "C" fn(u32) -> u16;

struct Api {
    ready: unsafe extern "C" fn(u32) -> u32,
    lock: Lock,
    unlock: Lock,
    list: unsafe extern "C" fn(*mut i32) -> *mut u32,
    free: unsafe extern "C" fn(Ptr),
    vendor: Identity,
    product: Identity,
    pad: unsafe extern "C" fn(u32) -> Ptr,
    joy: unsafe extern "C" fn(Ptr) -> Ptr,
    axes: Count,
    buttons: Count,
    stick: unsafe extern "C" fn(Ptr, i32) -> i16,
    pedal: unsafe extern "C" fn(Ptr, i32) -> i16,
    button: unsafe extern "C" fn(Ptr, i32) -> bool,
}

impl Api {
    fn bind() -> Option<Self> {
        let name: Vec<u16> = "SDL3.dll\0".encode_utf16().collect();
        let mut module = std::ptr::null_mut();
        // SAFETY: keep one reference for this process-lifetime reader. Never
        // load another SDL, including when the game's SDL has not started yet.
        unsafe {
            if GetModuleHandleExW(0, name.as_ptr(), &mut module) == 0 {
                return None;
            }
            macro_rules! get {
                ($name:literal, $ty:ty) => {{
                    let symbol = GetProcAddress(module, concat!($name, "\0").as_ptr())?;
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(symbol)
                }};
            }
            // Function signatures from the SDL 3.4.20 headers.
            Some(Self {
                ready: get!("SDL_WasInit", unsafe extern "C" fn(u32) -> u32),
                lock: get!("SDL_LockJoysticks", Lock),
                unlock: get!("SDL_UnlockJoysticks", Lock),
                list: get!(
                    "SDL_GetJoysticks",
                    unsafe extern "C" fn(*mut i32) -> *mut u32
                ),
                free: get!("SDL_free", unsafe extern "C" fn(Ptr)),
                vendor: get!("SDL_GetJoystickVendorForID", Identity),
                product: get!("SDL_GetJoystickProductForID", Identity),
                pad: get!("SDL_GetGamepadFromID", unsafe extern "C" fn(u32) -> Ptr),
                joy: get!("SDL_GetGamepadJoystick", unsafe extern "C" fn(Ptr) -> Ptr),
                axes: get!("SDL_GetNumJoystickAxes", Count),
                buttons: get!("SDL_GetNumJoystickButtons", Count),
                stick: get!("SDL_GetGamepadAxis", unsafe extern "C" fn(Ptr, i32) -> i16),
                pedal: get!("SDL_GetJoystickAxis", unsafe extern "C" fn(Ptr, i32) -> i16),
                button: get!(
                    "SDL_GetJoystickButton",
                    unsafe extern "C" fn(Ptr, i32) -> bool
                ),
            })
        }
    }

    fn find(&self) -> u32 {
        // SAFETY: SDL returns exactly count IDs and owns the allocator.
        unsafe {
            let mut count = 0;
            let ids = (self.list)(&mut count);
            if ids.is_null() {
                return 0;
            }
            let id = (0..count)
                .map(|i| *ids.add(i as usize))
                .find(|&id| (self.vendor)(id) == 0x046d && (self.product)(id) == 0xc24f);
            (self.free)(ids.cast());
            id.unwrap_or(0)
        }
    }
}

struct Guard(Lock);
impl Drop for Guard {
    fn drop(&mut self) {
        // SAFETY: only constructed immediately after SDL_LockJoysticks.
        unsafe { (self.0)() }
    }
}

fn convert(steer: i16, pedals: [i16; 3], buttons: u128) -> RawWheel {
    let mut axes = [0; 8];
    for (index, value) in [0, 1, 5, 6]
        .into_iter()
        .zip([steer, pedals[0], pedals[1], pedals[2]])
    {
        axes[index] = i32::from(value) + 32768;
    }
    RawWheel {
        axes,
        buttons,
        pov: None,
    }
}

#[derive(Default)]
pub(crate) struct Reader {
    api: Option<Api>,
    id: u32,
    scan: Option<Instant>,
}

impl Reader {
    pub(crate) fn poll(&mut self, focused: bool) -> Option<RawWheel> {
        if !focused {
            return None;
        }
        let now = Instant::now();
        let due = self.scan.is_none_or(|t| now >= t);
        if self.api.is_none() && due {
            self.api = Api::bind();
            self.scan = Some(now + Duration::from_secs(1));
        }
        let a = self.api.as_ref()?;
        // SAFETY: all borrowed handles stay inside the SDL joystick lock.
        // Only the instance ID survives the poll. A reconnect gets a fresh ID.
        unsafe {
            if (a.ready)(0x2000) == 0 {
                return None;
            }
            (a.lock)();
            let _guard = Guard(a.unlock);
            if self.id == 0 {
                if !due {
                    return None;
                }
                self.scan = Some(now + Duration::from_millis(800));
                self.id = a.find();
                if self.id == 0 {
                    return None;
                }
            }
            let pad = (a.pad)(self.id);
            if pad.is_null() {
                self.id = 0;
                return None;
            }
            let joy = (a.joy)(pad);
            if joy.is_null() || (a.axes)(joy) < 4 || (a.buttons)(joy) < 19 {
                return None;
            }
            // Use the mapped, seat-gated left stick for the live range setting.
            // Gas and brake are raw SDL axes 1 and 2 in the supported mapping.
            let steer = (a.stick)(pad, 0);
            let pedals = [1, 2, 3].map(|axis| (a.pedal)(joy, axis));
            // Only the seven physical gear switches. No dial, face buttons or D-pad.
            let bits = (12..=18).fold(0u128, |b, n| b | ((a.button)(joy, n) as u128) << n);
            Some(convert(steer, pedals, bits))
        }
    }
}

#[cfg(test)]
#[path = "g29_tests.rs"]
mod tests;
