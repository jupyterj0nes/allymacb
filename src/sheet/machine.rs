//! What the machine has, asked before work that could take all of it: the memory that is
//! free before a large timeline is read, and how many threads to work on while a window is
//! open.
//!
//! The same in every tool but for [`MEMORY_PER_BYTE`] and [`CHECK_ENV`]. It uses the
//! standard library alone: the two system calls it needs are declared here.

/// Memory a timeline takes once read, for each byte of its file. Measured on a timeline of
/// 2,000,000 rows (318 MB of CSV): 354 MB at the highest, 1.11 for each byte; the figure
/// here leaves room for the filter and the tables worked out from it.
pub const MEMORY_PER_BYTE: f64 = 1.5;

/// The environment variable of the check of the memory: `off` turns it off; a number of
/// bytes (`8000000000`, or with k, m or g: `512m`, `8g`) is taken as the memory that is
/// free, in the place of what the system says.
pub const CHECK_ENV: &str = "ALLYMACB_UI_MEMORY_CHECK";

/// A timeline smaller than this is read without asking the system anything.
pub const SMALL: u64 = 64 << 20;

/// Physical memory free right now, in bytes, when the system tells. Windows: what
/// `GlobalMemoryStatusEx` gives as available. Linux: `MemAvailable` of `/proc/meminfo`, or
/// the room left under the memory limit of the container when that is smaller. macOS: the
/// system has no figure for it, so half of the memory installed.
pub fn available_memory() -> Option<u64> {
    sys::available_memory()
}

#[cfg(windows)]
mod sys {
    #[repr(C)]
    struct MemoryStatusEx {
        length: u32,
        memory_load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page_file: u64,
        avail_page_file: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended_virtual: u64,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(buffer: *mut MemoryStatusEx) -> i32;
    }

    pub fn available_memory() -> Option<u64> {
        let mut m = MemoryStatusEx { length: std::mem::size_of::<MemoryStatusEx>() as u32, memory_load: 0, total_phys: 0, avail_phys: 0, total_page_file: 0, avail_page_file: 0, total_virtual: 0, avail_virtual: 0, avail_extended_virtual: 0 };
        // SAFETY: a documented Win32 call that fills the struct whose size it is told.
        let ok = unsafe { GlobalMemoryStatusEx(&mut m) };
        (ok != 0 && m.avail_phys > 0).then_some(m.avail_phys)
    }
}

#[cfg(target_os = "linux")]
mod sys {
    pub fn available_memory() -> Option<u64> {
        let text = std::fs::read_to_string("/proc/meminfo").ok()?;
        let free = super::mem_available(&text)?;
        Some(match limit_room() {
            Some(room) => free.min(room),
            None => free,
        })
    }

    /// The room left under the memory limit of the container, when it has one.
    fn limit_room() -> Option<u64> {
        for (max, used) in [("/sys/fs/cgroup/memory.max", "/sys/fs/cgroup/memory.current"), ("/sys/fs/cgroup/memory/memory.limit_in_bytes", "/sys/fs/cgroup/memory/memory.usage_in_bytes")] {
            let read = |p: &str| std::fs::read_to_string(p).ok().and_then(|t| t.trim().parse::<u64>().ok());
            // ("max", or a limit larger than any machine, is no limit)
            if let Some(limit) = read(max).filter(|l| *l < 1 << 50) {
                return Some(limit.saturating_sub(read(used).unwrap_or(0)));
            }
        }
        None
    }
}

#[cfg(target_os = "macos")]
mod sys {
    unsafe extern "C" {
        fn sysctlbyname(name: *const std::os::raw::c_char, oldp: *mut std::os::raw::c_void, oldlenp: *mut usize, newp: *const std::os::raw::c_void, newlen: usize) -> i32;
    }

    pub fn available_memory() -> Option<u64> {
        let mut total: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        // SAFETY: hw.memsize is a u64; the buffer and its length are given.
        let rc = unsafe { sysctlbyname(c"hw.memsize".as_ptr(), &mut total as *mut u64 as *mut _, &mut len, std::ptr::null(), 0) };
        // the system does not say what is free: half of what there is
        (rc == 0 && total > 0).then_some(total / 2)
    }
}

#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod sys {
    pub fn available_memory() -> Option<u64> {
        None
    }
}

/// `MemAvailable` of the text of `/proc/meminfo`, in bytes.
#[cfg_attr(not(any(test, target_os = "linux")), allow(dead_code))]
fn mem_available(meminfo: &str) -> Option<u64> {
    let line = meminfo.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kb: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kb * 1024)
}

/// What [`CHECK_ENV`] asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Check {
    /// Ask the system what is free (the variable is not set, or says nothing readable).
    System,
    /// No check.
    Off,
    /// Take this many bytes as what is free.
    Free(u64),
}

/// Reads the value of [`CHECK_ENV`].
pub fn check_asked(env: Option<&str>) -> Check {
    let Some(v) = env.map(|v| v.trim().to_ascii_lowercase()).filter(|v| !v.is_empty()) else { return Check::System };
    if v == "off" {
        return Check::Off;
    }
    let (digits, times) = match v.as_bytes()[v.len() - 1] {
        b'k' => (&v[..v.len() - 1], 1u64 << 10),
        b'm' => (&v[..v.len() - 1], 1 << 20),
        b'g' => (&v[..v.len() - 1], 1 << 30),
        _ => (v.as_str(), 1),
    };
    match digits.parse::<u64>() {
        Ok(n) => Check::Free(n.saturating_mul(times)),
        Err(_) => Check::System,
    }
}

/// What does not fit: how large the files are, what reading them would take, what is free.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooLarge {
    pub bytes: u64,
    pub need: u64,
    pub available: u64,
}

impl TooLarge {
    /// `1.2 GB`, for a message.
    pub fn gb(bytes: u64) -> String {
        format!("{:.1} GB", bytes as f64 / (1u64 << 30) as f64)
    }

    /// The sentence that says it, without the code of the tool: `the timelines are 9.0 GB
    /// and would take about 13.5 GB of memory; 8.0 GB are free: they are not read. ...`.
    pub fn text(&self) -> String {
        format!(
            "the timelines are {} and would take about {} of memory; {} are free: they are not read. Close other programs, or open fewer timelines at once, or write a shorter one (a narrower range of time, one host at a time) and open that. {}=off reads them whatever the memory",
            Self::gb(self.bytes),
            Self::gb(self.need),
            Self::gb(self.available),
            CHECK_ENV
        )
    }
}

/// Whether timelines of `bytes` bytes of file fit in the memory that is free (`available`,
/// when the system tells). A table open in the window is let go before the new one is read,
/// so what is open does not count.
pub fn fits_in_memory(bytes: u64, available: Option<u64>) -> Result<(), TooLarge> {
    let Some(available) = available else { return Ok(()) };
    let need = (bytes as f64 * MEMORY_PER_BYTE) as u64;
    if need <= available { Ok(()) } else { Err(TooLarge { bytes, need, available }) }
}

/// The check as the tool runs it before a load: the sizes of the files added up, and what
/// [`CHECK_ENV`] says. With nothing said, a small total ([`SMALL`]) is read without asking
/// the system anything.
pub fn check(paths: &[std::path::PathBuf]) -> Result<(), TooLarge> {
    check_as(paths, check_asked(std::env::var(CHECK_ENV).ok().as_deref()))
}

/// [`check`], with what the variable asks given.
pub fn check_as(paths: &[std::path::PathBuf], asked: Check) -> Result<(), TooLarge> {
    let bytes: u64 = paths.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    match asked {
        Check::Off => Ok(()),
        Check::Free(free) => fits_in_memory(bytes, Some(free)),
        Check::System if bytes < SMALL => Ok(()),
        Check::System => fits_in_memory(bytes, available_memory()),
    }
}

/// Threads to work on: `requested` when it is not 0; otherwise every logical processor
/// (`processors`), less one when a window is open (`window`), so that the thread that draws
/// it always has a processor to answer on. Never fewer than one.
pub fn workers(requested: usize, processors: usize, window: bool) -> usize {
    if requested > 0 {
        return requested;
    }
    let all = processors.max(1);
    if window && all > 1 { all - 1 } else { all }
}

/// The logical processors the system reports.
pub fn processors() -> usize {
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeline_larger_than_the_memory_free_is_not_read() {
        let gb = 1u64 << 30;
        assert_eq!(fits_in_memory(2 * gb, Some(8 * gb)), Ok(()));
        assert_eq!(fits_in_memory(2 * gb, None), Ok(()), "a system that does not tell stops nothing");
        assert_eq!(fits_in_memory(0, Some(0)), Ok(()));
        let e = fits_in_memory(9 * gb, Some(8 * gb)).unwrap_err();
        assert_eq!(e, TooLarge { bytes: 9 * gb, need: (9.0 * MEMORY_PER_BYTE * gb as f64) as u64, available: 8 * gb });
        let text = e.text();
        assert!(text.contains("9.0 GB") && text.contains("13.5 GB") && text.contains("8.0 GB are free") && text.contains(&format!("{}=off", CHECK_ENV)), "{text}");
        // right at the edge
        let edge = (8.0 * gb as f64 / MEMORY_PER_BYTE) as u64;
        assert!(fits_in_memory(edge, Some(8 * gb)).is_ok());
        assert!(fits_in_memory(edge + gb / 100, Some(8 * gb)).is_err());
    }

    #[test]
    fn the_check_is_off_or_told_what_is_free_only_when_asked() {
        for v in [None, Some(""), Some("  "), Some("on"), Some("many"), Some("-5"), Some("1.5g")] {
            assert_eq!(check_asked(v), Check::System, "{v:?}");
        }
        assert_eq!(check_asked(Some("off")), Check::Off);
        assert_eq!(check_asked(Some(" OFF ")), Check::Off);
        assert_eq!(check_asked(Some("8000000000")), Check::Free(8_000_000_000));
        assert_eq!(check_asked(Some("512k")), Check::Free(512 << 10));
        assert_eq!(check_asked(Some("512M")), Check::Free(512 << 20));
        assert_eq!(check_asked(Some("8g")), Check::Free(8 << 30));
        assert_eq!(check_asked(Some("0")), Check::Free(0));
    }

    #[test]
    fn small_files_and_files_that_are_not_there_are_not_asked_about() {
        assert_eq!(check_as(&[], Check::System), Ok(()));
        assert_eq!(check_as(&[std::path::PathBuf::from("/nowhere/at/all.csv")], Check::System), Ok(()));
        // a file of a few bytes: read whatever the system has, refused when told nothing is free
        let d = std::env::temp_dir().join(format!("machine_check_{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("WS01.csv");
        std::fs::write(&p, vec![b'x'; 4000]).unwrap();
        let paths = [p.clone(), p];
        assert_eq!(check_as(&paths, Check::System), Ok(()));
        assert_eq!(check_as(&paths, Check::Off), Ok(()));
        assert_eq!(check_as(&paths, Check::Free(1 << 20)), Ok(()));
        let e = check_as(&paths, Check::Free(6000)).unwrap_err();
        assert_eq!(e, TooLarge { bytes: 8000, need: 12000, available: 6000 }, "the files given are added up");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_memory_free_is_a_plausible_figure_here() {
        // (every system the tests run on tells: Windows, Linux, macOS)
        let free = available_memory().expect("the system tells");
        assert!(free > 16 << 20 && free < 1 << 50, "{free}");
        assert_eq!(mem_available("MemTotal:       16000000 kB\nMemAvailable:    8000000 kB\n"), Some(8_000_000 * 1024));
        assert_eq!(mem_available("MemTotal: 1 kB\n"), None);
    }

    #[test]
    fn a_window_leaves_one_processor_for_itself() {
        assert_eq!(workers(0, 8, false), 8);
        assert_eq!(workers(0, 8, true), 7, "one left to draw the window");
        assert_eq!(workers(0, 1, true), 1, "never none");
        assert_eq!(workers(0, 0, true), 1);
        assert_eq!(workers(0, 2, true), 1);
        assert_eq!(workers(3, 8, true), 3, "a number asked for is the number");
        assert_eq!(workers(12, 8, false), 12);
        assert!(processors() >= 1);
    }
}
