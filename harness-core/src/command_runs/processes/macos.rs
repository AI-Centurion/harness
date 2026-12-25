//! macOS's process calls (libproc and sysctl).

use super::*;
use std::ffi::{c_int, c_void, CStr};
use std::mem::{size_of, zeroed};
use std::os::unix::ffi::OsStrExt;

pub struct SystemProcesses;

impl Processes for SystemProcesses {
    fn list(&self) -> Vec<ProcessEntry> {
        all_ids().into_iter().filter_map(process_entry).collect()
    }

    fn program(&self, id: i32) -> Option<PathBuf> {
        let mut path = [0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
        // SAFETY: `path` holds the number of bytes given.
        let length = unsafe { libc::proc_pidpath(id, path.as_mut_ptr().cast(), path.len() as u32) };
        let length = usize::try_from(length).ok().filter(|&l| l > 0)?;
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(&path[..length])))
    }

    fn arguments(&self, id: i32) -> Option<String> {
        let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, id];
        let mut size = 0;
        let read = |buffer: *mut c_void, size: &mut usize, name: &mut [c_int; 3]| {
            // SAFETY: `name` holds 3 integers, and `buffer` is null or has room for `size` bytes.
            unsafe { libc::sysctl(name.as_mut_ptr(), 3, buffer, size, std::ptr::null_mut(), 0) == 0 }
        };
        if !read(std::ptr::null_mut(), &mut size, &mut name) {
            return None;
        }
        let mut bytes = vec![0u8; size];
        if !read(bytes.as_mut_ptr().cast(), &mut size, &mut name) {
            return None;
        }
        bytes.truncate(size);
        joined_arguments(&bytes)
    }

    fn usage(&self, id: i32) -> Option<ProcessUsage> {
        // SAFETY: all zeros is a valid `rusage_info_v4`, which RUSAGE_INFO_V4 fills.
        let mut info: libc::rusage_info_v4 = unsafe { zeroed() };
        if unsafe { libc::proc_pid_rusage(id, libc::RUSAGE_INFO_V4, (&raw mut info).cast()) } != 0 {
            return None;
        }
        let ticks = info.ri_user_time + info.ri_system_time + info.ri_child_user_time + info.ri_child_system_time;
        Some(ProcessUsage {
            processor_seconds: ticks as f64 * seconds_per_tick(),
            memory_bytes: info.ri_phys_footprint,
            written_bytes: info.ri_diskio_byteswritten,
        })
    }

    fn current_folder(&self, id: i32) -> Option<PathBuf> {
        let info: libc::proc_vnodepathinfo = process_info(id, libc::PROC_PIDVNODEPATHINFO)?;
        // SAFETY: the system ends the path with a zero byte; libc splits its 1024 bytes into rows, which lie in a row.
        let path = unsafe { CStr::from_ptr(info.pvi_cdir.vip_path.as_ptr().cast()) };
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(path.to_bytes()))).filter(|p| p.is_absolute())
    }
}

/// The process `id`, None when it has ended. The short information is all that macOS gives for other users' processes.
pub fn process_entry(id: i32) -> Option<ProcessEntry> {
    let info: libc::proc_bsdshortinfo = process_info(id, libc::PROC_PIDT_SHORTBSDINFO)?;
    let name: Vec<u8> = info.pbsi_comm.iter().map(|&c| c as u8).take_while(|&b| b != 0).collect();
    Some(ProcessEntry { id, parent: info.pbsi_ppid as i32, name: String::from_utf8_lossy(&name).into_owned() })
}

/// The ids of every running process, with room for some that start between the two calls.
fn all_ids() -> Vec<i32> {
    // SAFETY: the first call only counts; the second is given the size of `ids` in bytes.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) }.max(0) as usize;
    let mut ids = vec![0i32; count + 64];
    let bytes = (ids.len() * size_of::<i32>()) as c_int;
    let filled = unsafe { libc::proc_listallpids(ids.as_mut_ptr().cast(), bytes) }.max(0) as usize;
    ids.truncate(filled);
    ids
}

/// The structure `T` that the system gives for `kind` of process `id`. `T` must be the one libproc names for `kind`.
fn process_info<T>(id: i32, kind: c_int) -> Option<T> {
    let size = size_of::<T>() as c_int;
    // SAFETY: libproc's structures are plain numbers and arrays, so all zeros is valid, and `info` holds `size` bytes.
    let mut info: T = unsafe { zeroed() };
    let filled = unsafe { libc::proc_pidinfo(id, kind, 0, (&raw mut info).cast(), size) };
    (filled == size).then_some(info)
}

/// The arguments in what KERN_PROCARGS2 gives: how many there are, the program's path, zero bytes, then each argument
/// ended by a zero byte, and the environment, which is left out.
fn joined_arguments(bytes: &[u8]) -> Option<String> {
    let (count, rest) = bytes.split_at_checked(size_of::<c_int>())?;
    let count = c_int::from_ne_bytes(count.try_into().ok()?) as usize;
    let after_path = &rest[rest.iter().position(|&b| b == 0)?..];
    let arguments = &after_path[after_path.iter().position(|&b| b != 0)?..];
    let arguments: Vec<_> = arguments.split(|&b| b == 0).take(count).map(String::from_utf8_lossy).collect();
    Some(arguments.join(" "))
}

/// The length of the unit macOS counts processor time in.
#[allow(deprecated)] // libc points to the crate mach2 for this one call; not worth a dependency.
fn seconds_per_tick() -> f64 {
    let mut base = libc::mach_timebase_info { numer: 0, denom: 0 };
    // SAFETY: fills `base`, which cannot fail on macOS.
    unsafe { libc::mach_timebase_info(&mut base) };
    f64::from(base.numer) / f64::from(base.denom.max(1)) / 1e9
}
