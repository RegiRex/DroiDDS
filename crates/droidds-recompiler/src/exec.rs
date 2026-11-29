//! FableOne: Putting an image where the processor can run it.
//!
//! The code is copied into fresh memory that is writable until it is all
//! there and executable only afterwards, never both at once.

use std::ffi::c_void;

use recomp_abi::{Code, Entry, Linked};

use crate::{Arch, Image};

/// FableOne: An image in executable memory, with the table hosts look entries up in.
pub struct Loaded {
    memory: *mut u8,
    size: usize,
    entries: Vec<Entry>,
}

// SAFETY: the mapping is read and execute only once made, and the table is
// never changed.
unsafe impl Send for Loaded {}
unsafe impl Sync for Loaded {}

impl Image {
    /// FableOne: Makes the image runnable. Only an image for the processor this
    /// program runs on can be.
    pub fn load(&self) -> Result<Loaded, String> {
        if Some(self.arch) != Arch::host() {
            return Err(format!("the image is for {:?}, which is not this processor", self.arch));
        }
        if self.code.is_empty() {
            return Err("the image has no code".into());
        }
        // SAFETY: a private anonymous mapping of our own, filled before
        // anything can run it
        unsafe {
            let page = libc::sysconf(libc::_SC_PAGESIZE).max(4096) as usize;
            let size = self.code.len().next_multiple_of(page);
            let memory = libc::mmap(
                std::ptr::null_mut(),
                size,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            );
            if memory == libc::MAP_FAILED {
                return Err(format!("no memory for the code: {}", std::io::Error::last_os_error()));
            }
            let memory = memory as *mut u8;
            std::ptr::copy_nonoverlapping(self.code.as_ptr(), memory, self.code.len());
            if libc::mprotect(memory as *mut c_void, size, libc::PROT_READ | libc::PROT_EXEC) != 0 {
                let error = std::io::Error::last_os_error();
                libc::munmap(memory as *mut c_void, size);
                return Err(format!("the code could not be made executable: {error}"));
            }
            flush(memory, self.code.len());
            let entries = self
                .entries
                .iter()
                .map(|&(address, offset)| Entry {
                    address,
                    code: std::mem::transmute::<*mut u8, Code>(memory.add(offset as usize)),
                })
                .collect();
            Ok(Loaded { memory, size, entries })
        }
    }
}

/// FableOne: Makes the processor forget whatever it had cached for the addresses the
/// code now occupies, which ARM needs after code is written.
#[cfg(target_arch = "aarch64")]
unsafe fn flush(start: *mut u8, length: usize) {
    use std::arch::asm;
    unsafe {
        let ctr: u64;
        asm!("mrs {}, ctr_el0", out(reg) ctr, options(nomem, nostack));
        let data_line = 4usize << ((ctr >> 16) & 0xF);
        let code_line = 4usize << (ctr & 0xF);
        let (start, end) = (start as usize, start as usize + length);
        let mut at = start & !(data_line - 1);
        while at < end {
            asm!("dc cvau, {}", in(reg) at, options(nostack));
            at += data_line;
        }
        asm!("dsb ish", options(nostack));
        let mut at = start & !(code_line - 1);
        while at < end {
            asm!("ic ivau, {}", in(reg) at, options(nostack));
            at += code_line;
        }
        asm!("dsb ish", "isb", options(nostack));
    }
}

#[cfg(not(target_arch = "aarch64"))]
unsafe fn flush(_: *mut u8, _: usize) {}

impl Loaded {
    /// FableOne: The entry table, sorted by address, bit 0 set for Thumb.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// FableOne: The code that can run from an address, bit 0 set for Thumb.
    pub fn lookup(&self, address: u32) -> Option<Code> {
        let i = self.entries.binary_search_by_key(&address, |entry| entry.address).ok()?;
        Some(self.entries[i].code)
    }

    /// FableOne: The tables as a host takes code that is linked in.
    ///
    /// # Safety
    ///
    /// Whatever is made from the result must not outlive this `Loaded`.
    pub unsafe fn linked(&self, program_id: u64) -> Linked {
        // SAFETY: the table is the layout hosts expect and lives as long as
        // the caller keeps self
        unsafe {
            Linked::new(
                program_id,
                recomp_abi::ABI,
                self.entries.as_ptr().cast(),
                self.entries.len() as u32,
                std::ptr::NonNull::<Entry>::dangling().as_ptr().cast(),
                0,
            )
        }
    }
}

impl Drop for Loaded {
    fn drop(&mut self) {
        // SAFETY: the mapping made in load, which nothing uses any more
        unsafe {
            libc::munmap(self.memory as *mut c_void, self.size);
        }
    }
}
