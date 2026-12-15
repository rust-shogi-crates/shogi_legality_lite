// unoptimized version of memory-related functions

use core::ffi::c_void;

#[no_mangle]
pub unsafe extern "C" fn memcpy(dest: *mut c_void, src: *const c_void, n: usize) -> *mut c_void {
    for i in 0..n {
        let value = core::ptr::read(src.cast::<u8>().add(i));
        core::ptr::write(dest.cast::<u8>().add(i), value);
    }
    dest
}

#[no_mangle]
pub unsafe extern "C" fn memset(b: *mut c_void, c: i32, n: usize) -> *mut c_void {
    for i in 0..n {
        core::ptr::write(b.cast::<u8>().add(i), c as u8);
    }
    b
}

#[no_mangle]
pub unsafe extern "C" fn memcmp(s1: *const c_void, s2: *const c_void, n: usize) -> i32 {
    for i in 0..n {
        let value1 = core::ptr::read(s1.cast::<u8>().add(i));
        let value2 = core::ptr::read(s2.cast::<u8>().add(i));
        if value1 != value2 {
            return value1 as i32 - value2 as i32;
        }
    }
    0
}

// Found in https://refspecs.linuxfoundation.org/LSB_1.1.0/gLSB/baselib---bzero-1.html.
// Some targets (cdylib, rustc 1.74, x86_64-apple-darwin, LLVM version 3.9.0svn) might need this symbol.
#[no_mangle]
pub unsafe extern "C" fn __bzero(s: *mut u8, n: usize) {
    // Really want to suppress all optimizations.
    // memset(s, 0, n) seems to be optimized to ___bzero(s, n), which causes an infinite loop.
    for i in 0..n {
        core::ptr::write(s.add(i), 0);
    }
}

// panic-related functions

#[panic_handler]
fn panic(_panic: &core::panic::PanicInfo<'_>) -> ! {
    loop {}
}

// alloc-related functions

#[cfg(feature = "alloc")]
#[alloc_error_handler]
fn error_handler(_: core::alloc::Layout) -> ! {
    loop {}
}

// SimpleAllocator found in https://doc.rust-lang.org/1.84.1/core/alloc/trait.GlobalAlloc.html.
// Modified so that ARENA_BSS is on .bss section and SimpleAllocator doesn't take much space.
#[cfg(feature = "alloc")]
mod simple_alloc {
    use core::alloc::{GlobalAlloc, Layout};
    use core::cell::UnsafeCell;
    use core::ptr::null_mut;
    use core::sync::atomic::{AtomicUsize, Ordering::Relaxed};

    const ARENA_SIZE: usize = 128 * 1024;
    const MAX_SUPPORTED_ALIGN: usize = 4096;
    #[repr(C, align(4096))] // 4096 == MAX_SUPPORTED_ALIGN
    struct SimpleAllocator {
        remaining: AtomicUsize, // we allocate from the top, counting down
    }
    #[global_allocator]
    static ALLOCATOR: SimpleAllocator = SimpleAllocator {
        remaining: AtomicUsize::new(ARENA_SIZE),
    };
    unsafe impl Sync for SimpleAllocator {}

    #[repr(C, align(4096))] // 4096 == MAX_SUPPORTED_ALIGN
    struct SimpleAllocatorData {
        arena: UnsafeCell<[u8; ARENA_SIZE]>,
    }
    unsafe impl Sync for SimpleAllocatorData {}
    static ARENA_BSS: SimpleAllocatorData = SimpleAllocatorData {
        arena: UnsafeCell::new([0x00; ARENA_SIZE]),
    };

    unsafe impl GlobalAlloc for SimpleAllocator {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            let size = layout.size();
            let align = layout.align();

            // `Layout` contract forbids making a `Layout` with align=0, or align not power of 2.
            // So we can safely use a mask to ensure alignment without worrying about UB.
            let align_mask_to_round_down = !(align - 1);

            if align > MAX_SUPPORTED_ALIGN {
                return null_mut();
            }

            let mut remaining = self.remaining.load(Relaxed);
            let allocated = loop {
                if size > remaining {
                    return null_mut();
                }
                let next = (remaining - size) & align_mask_to_round_down;
                match self
                    .remaining
                    .compare_exchange_weak(remaining, next, Relaxed, Relaxed)
                {
                    Ok(_) => break next,
                    Err(current) => remaining = current,
                }
            };
            ARENA_BSS.arena.get().cast::<u8>().add(allocated)
        }
        unsafe fn dealloc(&self, _ptr: *mut u8, _layout: Layout) {}
    }
}
