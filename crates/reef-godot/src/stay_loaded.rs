//! Keeps this library in memory until the program ends.
//!
//! Godot unloads it on closing, while flows may still be worked out in the background
//! (`reef_core::obstruction`) or rock be meshed. Waiting for those can take a minute, and a thread whose
//! code is gone crashes the program. Kept loaded, they end with it.

#[cfg(windows)]
pub fn stay_loaded() {
    use std::ffi::c_void;

    const PIN: u32 = 0x1;
    /// The module is given by an address in it, not by its name
    const FROM_ADDRESS: u32 = 0x4;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleExW(flags: u32, address: *const c_void, module: *mut *mut c_void) -> i32;
    }

    let mut module = std::ptr::null_mut();
    let here = stay_loaded as *const () as *const c_void;
    // SAFETY: `here` lies in this library, and `module` is written before the call returns.
    let kept = unsafe { GetModuleHandleExW(PIN | FROM_ADDRESS, here, &mut module) };
    if kept == 0 {
        godot::global::godot_warn!(
            "The viewer may crash on closing: its library cannot be kept loaded"
        );
    }
}

/// Elsewhere the destructors of thread locals that Rust registers keep a library loaded.
#[cfg(not(windows))]
pub fn stay_loaded() {}
