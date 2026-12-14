//! The exported functions. Each one only forwards to [`State`]; see `lib.rs` for the layouts.
//!
//! `#[unsafe(no_mangle)]` is the only unsafe thing in this crate: it promises that no other
//! symbol has the same name. Every export starts with `pg_`, and the module is built once.
#![allow(unsafe_code)]

use std::cell::RefCell;

use crate::State;

thread_local! {
    static STATE: RefCell<State> = RefCell::new(State::default());
}

fn with<T>(f: impl FnOnce(&mut State) -> T) -> T {
    STATE.with(|s| f(&mut s.borrow_mut()))
}

/// The interface version; the TypeScript loader refuses another one.
#[unsafe(no_mangle)]
pub extern "C" fn pg_abi() -> u32 {
    crate::ABI
}

/// Sizes the input buffer to `len` bytes and returns where the caller writes them.
#[unsafe(no_mangle)]
pub extern "C" fn pg_in(len: u32) -> *mut u8 {
    with(|s| s.input_ptr(len as usize))
}

/// Where the output of the last call starts.
#[unsafe(no_mangle)]
pub extern "C" fn pg_out() -> *const u8 {
    with(|s| s.output.as_ptr())
}

/// The length of the output of the last call in bytes.
#[unsafe(no_mangle)]
pub extern "C" fn pg_out_len() -> u32 {
    with(|s| s.output.len() as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_outline(stroke_len: u32, has_xf: u32, width: u32) -> i32 {
    with(|s| s.outline(stroke_len as usize, has_xf != 0, width))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_live_begin(
    tool: u32,
    colour: u32,
    width: u32,
    input: u32,
    channels: u32,
    t0: f64,
) -> i32 {
    with(|s| s.live_begin(tool, colour, width, input, channels, t0))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_live_push(n: u32, predicted: u32) -> i32 {
    with(|s| s.live_push(n as usize, predicted as usize))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_live_end() -> i32 {
    with(State::live_end)
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_live_cancel() {
    with(|s| s.live = None);
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_put(
    page: u32,
    handle: u32,
    stroke_len: u32,
    has_xf: u32,
    width: u32,
) -> i32 {
    with(|s| s.scene_put(page, handle, stroke_len as usize, has_xf != 0, width))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_remove(page: u32, handle: u32) -> i32 {
    with(|s| s.scene_remove(page, handle))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_drop(page: u32) -> i32 {
    with(|s| s.scene_drop(page))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_transform(page: u32, handle: u32, has_xf: u32) -> i32 {
    with(|s| s.scene_transform(page, handle, has_xf != 0))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_hit(page: u32, ax: f64, ay: f64, bx: f64, by: f64, r: f64) -> i32 {
    with(|s| s.scene_hit(page, [ax, ay, bx, by], r))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_erase(
    page: u32,
    ax: f64,
    ay: f64,
    bx: f64,
    by: f64,
    r: f64,
    next_handle: u32,
) -> i32 {
    with(|s| s.scene_erase(page, [ax, ay, bx, by], r, next_handle))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_lasso(page: u32, points: u32) -> i32 {
    with(|s| s.scene_lasso(page, points as usize))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_pick(page: u32, x: f64, y: f64, slack: f64) -> i32 {
    with(|s| s.scene_pick(page, x, y, slack))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_scene_bounds(page: u32, handles: u32) -> i32 {
    with(|s| s.scene_bounds(page, handles))
}

#[unsafe(no_mangle)]
pub extern "C" fn pg_selftest(seed: u32, rounds: u32) -> i32 {
    with(|s| s.selftest(seed, rounds))
}
