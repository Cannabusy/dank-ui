use std::mem::size_of;
use windows::Win32::System::Memory::{
    MEMORY_BASIC_INFORMATION, MEM_COMMIT, PAGE_GUARD, PAGE_NOACCESS, VirtualQuery,
};

#[derive(Clone, Copy)]
struct Region {
    base: usize,
    len: usize,
}

static CACHE: parking_lot::Mutex<Vec<Region>> = parking_lot::Mutex::new(Vec::new());

fn query(addr: usize, len: usize) -> Option<()> {
    let end = addr.checked_add(len)?;
    let mut cur = addr;
    let mut prot = u32::MAX;
    while cur < end {
        let mut mbi = MEMORY_BASIC_INFORMATION::default();
        let n = unsafe {
            VirtualQuery(
                Some(cur as *const _),
                &mut mbi,
                size_of::<MEMORY_BASIC_INFORMATION>(),
            )
        };
        if n == 0 || mbi.State != MEM_COMMIT {
            return None;
        }
        prot &= mbi.Protect.0;
        cur = mbi.BaseAddress as usize + mbi.RegionSize;
    }
    if prot & (PAGE_NOACCESS.0 | PAGE_GUARD.0) != 0 {
        return None;
    }
    let mut c = CACHE.lock();
    if c.len() >= 64 {
        c.remove(0);
    }
    c.push(Region { base: addr & !0xFFF, len });
    Some(())
}

pub unsafe fn read<T: Copy>(addr: usize) -> Option<T> {
    if addr == 0 {
        return None;
    }
    query(addr, size_of::<T>())?;
    Some(unsafe { std::ptr::read_unaligned(addr as *const T) })
}

pub unsafe fn read_slice<T: Copy>(addr: usize, n: usize) -> Option<&'static [T]> {
    let bytes = n.checked_mul(size_of::<T>())?;
    query(addr, bytes)?;
    Some(unsafe { std::slice::from_raw_parts(addr as *const T, n) })
}

pub unsafe fn read_ptr(addr: usize) -> Option<usize> {
    unsafe { read::<usize>(addr) }.filter(|p| *p != 0)
}
