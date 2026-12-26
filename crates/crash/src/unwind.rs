//! The return addresses of a thread, innermost first, without allocation or locks of ours, so
//! a signal handler can call these. The calling thread unwinds through the platform's unwinder
//! (`_Unwind_Backtrace`: libgcc on Linux), which reads each library's unwind tables. A signal's
//! interrupted thread starts from the registers the kernel saved: the unwinder steps through
//! the signal frame.

use std::ffi::c_int;
use std::ffi::c_void;

#[repr(C)]
struct UnwindContext {
    _private: [u8; 0],
}

type TraceFn = extern "C" fn(*mut UnwindContext, *mut c_void) -> c_int;

unsafe extern "C" {
    fn _Unwind_Backtrace(trace: TraceFn, data: *mut c_void) -> c_int;
    fn _Unwind_GetIP(ctx: *mut UnwindContext) -> usize;
}

const URC_NO_REASON: c_int = 0;
const URC_NORMAL_STOP: c_int = 4;

struct Buf<'a> {
    frames: &'a mut [u64],
    len: usize,
}

/// The calling thread's stack into `frames`; returns how many it filled.
#[inline(never)]
pub(crate) fn here(frames: &mut [u64]) -> usize {
    extern "C" fn each(ctx: *mut UnwindContext, data: *mut c_void) -> c_int {
        // SAFETY: `data` is the `Buf` passed below, alive during the call.
        let buf = unsafe { &mut *data.cast::<Buf>() };
        // SAFETY: `ctx` is the unwinder's context for this frame.
        let ip = unsafe { _Unwind_GetIP(ctx) } as u64;
        if ip == 0 || buf.len == buf.frames.len() {
            return URC_NORMAL_STOP;
        }
        buf.frames[buf.len] = ip;
        buf.len += 1;
        URC_NO_REASON
    }
    let mut buf = Buf { frames, len: 0 };
    // SAFETY: the callback only writes into `buf`, which outlives the call.
    unsafe { _Unwind_Backtrace(each, (&raw mut buf).cast()) };
    buf.len
}

/// The stack of the thread a signal interrupted, from the handler's `ucontext` argument; the
/// handler's own frames are not in it.
pub(crate) fn interrupted(context: *mut c_void, frames: &mut [u64]) -> usize {
    let pc = context_pc(context);
    let len = here(frames);
    // The unwinder passes the handler and the kernel's signal frame, then reaches the
    // interrupted instruction itself.
    match frames[..len].iter().position(|&ip| ip == pc) {
        Some(at) => {
            frames.copy_within(at..len, 0);
            len - at
        }
        None if pc != 0 && len > 0 => {
            frames.copy_within(0..len - 1, 1);
            frames[0] = pc;
            len
        }
        None => len,
    }
}

#[cfg(target_arch = "x86_64")]
fn context_pc(context: *mut c_void) -> u64 {
    // SAFETY: the kernel passes a valid ucontext to an SA_SIGINFO handler.
    unsafe {
        (*context.cast::<libc::ucontext_t>()).uc_mcontext.gregs[libc::REG_RIP as usize] as u64
    }
}

#[cfg(target_arch = "aarch64")]
fn context_pc(context: *mut c_void) -> u64 {
    // SAFETY: the kernel passes a valid ucontext to an SA_SIGINFO handler.
    unsafe { (*context.cast::<libc::ucontext_t>()).uc_mcontext.pc }
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
fn context_pc(_: *mut c_void) -> u64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[inline(never)]
    fn deeper(frames: &mut [u64]) -> usize {
        std::hint::black_box(here(frames))
    }

    #[test]
    fn the_calling_thread_unwinds_into_its_callers() {
        let mut frames = [0u64; 64];
        let len = deeper(&mut frames);
        assert!(len > 3, "only {len} frames");
        let test = the_calling_thread_unwinds_into_its_callers as *const () as usize as u64;
        // A return address into this test is a few bytes after its start.
        assert!(
            frames[..len]
                .iter()
                .any(|&ip| ip > test && ip - test < 4096),
            "no frame in the test"
        );
    }
}
