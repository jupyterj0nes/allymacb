use std::path::PathBuf;
use clap::Parser;

#[derive(Parser, Debug)]
#[command(
    name = "allymacb",
    author = "DFIR Rust Team",
    version,
    about = "Pure Rust MFT, USN, and Linux Filesystem MACB Timeline Generator\nSupports Forensic Images (E01, RAW, DD, split RAW, VMDK, VHD, VHDX, QCOW2), Archives (ZIP, TAR, TAR.GZ), Triages & Loose Files"
)]
pub struct Cli {
    /// Input file(s): $MFT, $UsnJrnl:$J, bodyfile, forensic disk image (E01, DD, RAW), archive (ZIP, TAR.GZ), etc.
    #[arg(short = 'f', long = "file", num_args = 0..)]
    pub files: Vec<PathBuf>,

    /// Evidence directory or triage folder (KAPE, Velociraptor, UAC, or loose files)
    #[arg(short = 'd', long = "dir", num_args = 0..)]
    pub directories: Vec<PathBuf>,

    /// Path to USN Journal ($UsnJrnl:$J) file
    #[arg(short = 'u', long = "usn")]
    pub usn: Option<PathBuf>,

    /// Output CSV timeline file (prints to stdout if omitted; all status messages go to stderr)
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,

    /// Drive letter for Windows paths (default: 'C')
    #[arg(short = 'm', long = "drive", default_value = "C")]
    pub drive: char,

    /// Include $FILE_NAME (0x30) timestamp entries in the timeline
    #[arg(short = 'n', long = "file-name")]
    pub include_file_name: bool,

    /// Dump the resident $DATA streams of the MFT into this folder. Off unless given;
    /// the folder must be new or empty, and no file is ever overwritten (a second
    /// record with the same path gets `.rec<N>`)
    #[arg(short = 'r', long = "resident", value_name = "DIR")]
    pub resident: Option<PathBuf>,

    /// Summary of the resident dump of the whole run (needs --resident; the file must not exist)
    #[arg(long = "resident-report", value_name = "FILE")]
    pub resident_report: Option<PathBuf>,

    /// Suppress progress bars, banner and informational messages (warnings are still printed)
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,

    /// Carve NTFS FILE records and $I30 index entries from the raw sectors of disk images
    /// and unrecognised files (old $MFT copies, VSS remnants, unallocated space).
    /// Off by default. Recovered rows say `carved` in the source column and carry the image offset.
    #[arg(long = "carve")]
    pub carve: bool,

    /// Statistical hunt for manipulated timestamps. Records active at or after this
    /// time (UTC: "YYYY-MM-DD", "YYYY-MM-DD HH:MM:SS" or RFC 3339) are tested against
    /// the earlier records of the same volume; every row gets the verdict on its record
    /// in the hunt, hunt_score and hunt_why columns. Off unless given.
    #[arg(long = "investigation-from", value_name = "TIME")]
    pub investigation_from: Option<String>,

    /// False discovery rate of the hunt (Benjamini-Hochberg)
    #[arg(long = "alpha", default_value_t = 0.05, value_name = "RATE")]
    pub alpha: f64,

    /// Write the hunt's findings table (19 columns, laid out like masstin's) to this CSV
    #[arg(long = "hunt-out", value_name = "CSV")]
    pub hunt_out: Option<PathBuf>,

    /// Threads to use; 0 (the default) uses every logical processor of the system.
    /// The output is byte for byte the same with any number
    #[arg(long = "threads", value_name = "N", default_value_t = 0)]
    pub threads: usize,

    /// Open the window: timelines written before (-o), read by their bursts of activity.
    /// A strip of rows over time to drag a time range on; the table of the 19 columns with
    /// fast filters (host, action, the letters of macb, source, deleted, hunt, verdict) and
    /// the detail of the row picked; the records the hunt flagged, one a line; the activity
    /// of each folder. Your verdict and note are written into the CSV itself. Reads no
    /// evidence: it cannot go with -f, -d or -u. Every key and view: docs/window.md
    #[arg(long = "ui", help_heading = "Window")]
    pub ui: bool,

    /// A timeline allymacb wrote (-o), to open in the window or to work on with the table
    /// options below. Repeat it for several: their rows are read as one table, in time
    /// order. The same file twice is refused
    #[arg(long = "ui-timeline", value_name = "CSV", help_heading = "Window")]
    pub ui_timeline: Vec<PathBuf>,

    /// The hunt's own table (--hunt-out) of the timeline: gives each finding its rank, p, q
    /// and signature in the Hunt view and in --findings-out. Without it, the file beside the
    /// first timeline named `<name>.hunt.csv` is read when it is there
    #[arg(long = "ui-hunt", value_name = "CSV", help_heading = "Window")]
    pub ui_hunt: Option<PathBuf>,

    /// The view the window opens on: timeline (every row, the default), hunt (the records
    /// the hunt flagged) or folders (activity per folder)
    #[arg(long = "ui-view", value_name = "VIEW", help_heading = "Window")]
    pub ui_view: Option<String>,

    /// Only rows from this time on, UTC: "YYYY-MM-DD", "YYYY-MM-DD HH:MM[:SS]" or RFC 3339.
    /// Rows with no readable time are left out of any range. Window and table options
    #[arg(long = "ui-from", value_name = "TIME", help_heading = "Window")]
    pub ui_from: Option<String>,

    /// Only rows up to this time, itself included, UTC. A day alone ends at its last second
    #[arg(long = "ui-to", value_name = "TIME", help_heading = "Window")]
    pub ui_to: Option<String>,

    /// Narrow the rows; the same text the filter box of the window takes. A bare word is
    /// looked for in the path. `column:text` contains (any case), `column=text` is,
    /// `column!=text` is not, `-term` leaves rows out, `a|b` either, quotes keep spaces.
    /// `size>10k`, `hunt_score>=50` compare; `macb:mb` rows with m or b; `hunt=flagged`;
    /// `deleted=yes|no`; `verdict=marked|unmarked|confirmed|suspicious|benign`; `=none` an
    /// empty cell. Columns: the 19 of the CSV, and path, macb, score, why, note. Terms of
    /// one filter and repeated filters are all asked (AND).
    /// Example: --ui-filter "temp .exe -path:\"Program Files\" macb:b size>1m"
    #[arg(long = "ui-filter", allow_hyphen_values = true, value_name = "FILTER", help_heading = "Window")]
    pub ui_filter: Vec<String>,

    /// Only this row, named as agentc00pr names rows: TIME,UID,VOLUME,HOST,ACTION,FILE_NAME
    /// in CSV quoting, an empty field asking nothing. Repeatable: the rows of any of them.
    /// It is how agentc00pr opens this window on the rows picked there
    #[arg(long = "ui-event", allow_hyphen_values = true, value_name = "ROW", help_heading = "Window")]
    pub ui_event: Vec<String>,

    /// A file of rows as --ui-event takes them, one a line (empty lines and lines starting
    /// with # are skipped). What agentc00pr passes when the rows are many
    #[arg(long = "ui-events-file", value_name = "FILE", help_heading = "Window")]
    pub ui_events_file: Option<PathBuf>,

    /// Open with this row picked and its detail shown: its place among the rows the
    /// filters leave, counted from 1 in the order shown. Needs --ui
    #[arg(long = "ui-row", value_name = "N", help_heading = "Window")]
    pub ui_row: Option<u64>,

    /// The columns of the table: `default` (time_created, host, action, type, source, size,
    /// deleted, file_name, hunt, hunt_score, verdict, notes), `all` (the 19), or names
    /// between commas. Shown in the order of the CSV whatever the order given. Needs --ui
    #[arg(long = "ui-columns", value_name = "LIST", help_heading = "Window")]
    pub ui_columns: Option<String>,

    /// Show the newest row first; the oldest is first otherwise. Needs --ui
    #[arg(long = "ui-newest-first", help_heading = "Window")]
    pub ui_newest_first: bool,

    /// Open on the dialog that takes the timeline to a case of agentc00pr. Needs --ui.
    /// Without a window: --to-agentc00pr
    #[arg(long = "ui-agentc00pr", help_heading = "Window")]
    pub ui_agentc00pr: bool,

    /// Open on the list of keys. Needs --ui
    #[arg(long = "ui-keys", help_heading = "Window")]
    pub ui_keys: bool,

    /// What draws the window: glow (OpenGL), software (the CPU, for a VM or a remote
    /// desktop without a GPU) or picture (no window at all: frames drawn in memory, for
    /// --ui-shot on a host with no screen). Chosen by itself when not given. Needs --ui
    #[arg(long = "ui-renderer", value_name = "NAME", help_heading = "Window")]
    pub ui_renderer: Option<String>,

    /// Write a picture (PNG) of the window once what it opens with has opened, and close
    /// it. For documentation and tests. Needs --ui
    #[arg(long = "ui-shot", value_name = "PNG", help_heading = "Window")]
    pub ui_shot: Option<PathBuf>,

    /// Seconds to wait, once everything has opened, before the picture is taken (0.4)
    #[arg(long = "ui-shot-after", value_name = "SECONDS", help_heading = "Window")]
    pub ui_shot_after: Option<f64>,

    /// Pixels for each point of the picture, 1 to 3 (1). 2 is a 4K picture of a 1920x1080 window
    #[arg(long = "ui-shot-scale", value_name = "N", help_heading = "Window")]
    pub ui_shot_scale: Option<f32>,

    /// The size of the window in the picture, WIDTHxHEIGHT in points, 800x500 to
    /// 7680x4320 (1500x940)
    #[arg(long = "ui-shot-size", value_name = "WxH", help_heading = "Window")]
    pub ui_shot_size: Option<String>,

    /// Keep the effects of the window (the fade of a tip, the slide of a menu) when the
    /// CPU draws it. They are off then, because each frame of an effect is drawn by the
    /// processor; with OpenGL they are always on. Needs --ui
    #[arg(long = "ui-motion", help_heading = "Window")]
    pub ui_motion: bool,

    /// Open the window as if it had never been opened on this timeline: the view, filter,
    /// range, columns and row remembered from the last time are not put back. What is
    /// remembered stays in its file until something is changed in the window. Needs --ui
    #[arg(long = "ui-fresh", help_heading = "Window")]
    pub ui_fresh: bool,

    /// Narrow the rows with a filter saved under this name for the first timeline given
    /// (saved in the window with Saved > Save, or with --save-filter): its filter text is
    /// added to --ui-filter, and its range is used where --ui-from or --ui-to is not given.
    /// Capital letters in the name do not matter. Window and table options.
    /// Example: --ui-timeline WS01.csv --use-filter "births in temp" --filter-out rows.csv
    #[arg(long = "use-filter", value_name = "NAME", help_heading = "Window")]
    pub use_filter: Option<String>,

    /// Refuse a table of more rows than this instead of reading it (4,294,967,294, what
    /// a table can hold). Each row takes about 110 bytes of memory plus its path
    #[arg(long = "ui-max-rows", value_name = "N", help_heading = "Window")]
    pub ui_max_rows: Option<u64>,

    /// Write the rows of --ui-timeline that pass --ui-from, --ui-to, --ui-filter and
    /// --ui-event to this CSV, byte for byte as the timeline has them, with the 19-column
    /// header, in time order; `-` writes to standard output. What the window shows, with no
    /// window. Must not be one of the timelines read
    #[arg(long = "filter-out", value_name = "CSV", help_heading = "Tables of a timeline (no window)")]
    pub filter_out: Option<PathBuf>,

    /// Write the rows that pass the filters counted over time (the strip of the window) to
    /// this CSV: bucket_start, rows, m, a, c, b, deleted, flagged; `-` for standard output
    #[arg(long = "density-out", value_name = "CSV", help_heading = "Tables of a timeline (no window)")]
    pub density_out: Option<PathBuf>,

    /// The length of each bucket of --density-out: a number and s, m, h or d (10m, 1h, 1d),
    /// or auto (the default: about 240 buckets over the rows)
    #[arg(long = "density-bucket", value_name = "LENGTH", help_heading = "Tables of a timeline (no window)")]
    pub density_bucket: Option<String>,

    /// Write the activity of each folder among the rows that pass the filters (the Folders
    /// view) to this CSV: host, folder, rows, m, a, c, b, deleted, flagged, first, last;
    /// most rows first; `-` for standard output
    #[arg(long = "folders-out", value_name = "CSV", help_heading = "Tables of a timeline (no window)")]
    pub folders_out: Option<PathBuf>,

    /// Sum every folder into its ancestor this many levels under the root, 0 to 32
    /// (C:\Users\alice is 2). 0, the default: each folder on its own. With --ui, the depth
    /// the Folders view opens at
    #[arg(long = "folders-depth", value_name = "N", help_heading = "Tables of a timeline (no window)")]
    pub folders_depth: Option<String>,

    /// Write the records the hunt flagged among the rows that pass the filters (the Hunt
    /// view), one a line, strongest first, to this CSV; `-` for standard output. With
    /// --ui-hunt each carries its rank, p, q and signature
    #[arg(long = "findings-out", value_name = "CSV", help_heading = "Tables of a timeline (no window)")]
    pub findings_out: Option<PathBuf>,

    /// Write this verdict on the rows of --ui-timeline that pass the filters: confirmed,
    /// suspicious, benign, or none to take it off. Written into the timeline itself, in
    /// its verdict column, through a temporary file beside it, the rest untouched. Refused
    /// without a filter unless --mark-all is given
    #[arg(long = "mark", value_name = "VERDICT", help_heading = "Tables of a timeline (no window)")]
    pub mark: Option<String>,

    /// Write this note on the rows that pass the filters (the notes column); an empty text
    /// takes the note off. One line, 4000 characters at most. Goes with or without --mark
    #[arg(long = "note", allow_hyphen_values = true, value_name = "TEXT", help_heading = "Tables of a timeline (no window)")]
    pub note: Option<String>,

    /// Let --mark and --note write on every row when no filter is given
    #[arg(long = "mark-all", help_heading = "Tables of a timeline (no window)")]
    pub mark_all: bool,

    /// The most rows --mark and --note may write on (100000): more is refused and nothing
    /// is written, so a filter wider than meant does not mark a whole timeline
    #[arg(long = "mark-limit", value_name = "N", help_heading = "Tables of a timeline (no window)")]
    pub mark_limit: Option<u64>,

    /// Take the timelines of --ui-timeline into a case of agentc00pr, the case workbench of
    /// the family, and open its window on it, with no window of allymacb. FOLDER is a case
    /// (a folder with case.json) or a folder a new case is made in. agentc00pr is found
    /// through AGENTC00PR_EXE, beside allymacb, or on the PATH
    #[arg(long = "to-agentc00pr", value_name = "FOLDER", help_heading = "Tables of a timeline (no window)")]
    pub to_agentc00pr: Option<PathBuf>,

    /// The name of the case --to-agentc00pr makes when FOLDER is not one yet (the name of
    /// the folder otherwise)
    #[arg(long = "agentc00pr-name", value_name = "NAME", help_heading = "Tables of a timeline (no window)")]
    pub agentc00pr_name: Option<String>,

    /// Say where allymacb keeps what it remembers of this timeline, why there, and what it
    /// holds, one line a part; nothing is read but that file and nothing is written.
    /// Outside a case it is BASE.allymacb next to the timeline (WS01.csv -> WS01.allymacb).
    /// Inside a case of agentc00pr (a folder above the timeline holds case.json) it is the
    /// case.agentc00pr of the case, under the path of the timeline, and the hunt's table in
    /// cache/allymacb/ of the case. Goes alone, or with one of the options under this heading
    #[arg(long = "state", value_name = "CSV", help_heading = "What is remembered of a timeline (no window)")]
    pub state: Option<PathBuf>,

    /// With --state: write one part of what is kept as JSON to standard output: window
    /// (how the window was left), filters (the saved filters), agentc00pr (the case the
    /// timeline was taken to), hunt (the hunt's table as it is kept, packed), any other key
    /// the file has, or all. hunt-table writes the hunt's table as the CSV --hunt-out wrote
    #[arg(long = "state-part", value_name = "NAME", help_heading = "What is remembered of a timeline (no window)")]
    pub state_part: Option<String>,

    /// With --state-part: write the part to this file and not to standard output. A file
    /// that exists is not written over: name a new one
    #[arg(long = "state-out", value_name = "FILE", help_heading = "What is remembered of a timeline (no window)")]
    pub state_out: Option<PathBuf>,

    /// With --state: list the filters saved for the timeline on standard output, one a
    /// line: name, filter, from, to, separated by tabs. What the Saved menu of the window lists
    #[arg(long = "list-filters", help_heading = "What is remembered of a timeline (no window)")]
    pub list_filters: bool,

    /// With --state: save the filter given with --ui-filter, --ui-from and --ui-to under
    /// this name for the timeline (80 characters at most, one line). A filter already saved
    /// under the name is written over. What Saved > Save does in the window.
    /// Example: --state WS01.csv --save-filter "births in temp" --ui-filter "temp macb:b"
    #[arg(long = "save-filter", value_name = "NAME", help_heading = "What is remembered of a timeline (no window)")]
    pub save_filter: Option<String>,

    /// With --state: give a saved filter another name, as OLD=NEW. Refused when NEW is the
    /// name of another saved filter. Example: --rename-filter "night=the night of the 3rd"
    #[arg(long = "rename-filter", value_name = "OLD=NEW", help_heading = "What is remembered of a timeline (no window)")]
    pub rename_filter: Option<String>,

    /// With --state: delete the filter saved under this name for the timeline. The rows
    /// and the marks of the timeline are not touched: only the saved filter goes
    #[arg(long = "delete-filter", value_name = "NAME", help_heading = "What is remembered of a timeline (no window)")]
    pub delete_filter: Option<String>,

    /// With --state: take files an older allymacb wrote for a timeline into what is kept
    /// for the timeline of --state: its BASE.allymacb, or the case.agentc00pr of the
    /// agentc00pr case it is inside of (the hunt's table: the cache/allymacb/ of that case).
    /// The files can be in any folder and carry the name of another timeline: for a
    /// timeline that was copied somewhere, give the files that were next to the original.
    /// It is a copy: the files given are only read, never changed, moved or removed.
    /// Several files go after one --state-adopt, or with --state-adopt again. Each is told
    /// by the end of its name and checked by its content. NAME.hunt.csv (the table
    /// --hunt-out wrote, kind hunt_table) goes under `hunt`, only when its header is the
    /// one of that table and it speaks of at least one record the rows of this timeline
    /// say the hunt flagged; the timeline is read for that check. NAME.allymacb
    /// (allymacb's own file of the other timeline, kind state) and a per-timeline
    /// NAME.agentc00pr (its `allymacb` object, kind agentc00pr_state) give each of their
    /// keys (`window`, `filters`, `hunt`, any other), but for `timeline` and `agentc00pr`,
    /// which name the other timeline and the case it was taken to; a `hunt` table in them
    /// is taken only when its row count and content mark are the ones of this timeline. A
    /// summary written by --resident-report is kind resident_report; any other file is
    /// kind other. Each file ends in one outcome: `taken` (written, and read back to
    /// check); `kept_existing` (the timeline already has that key: a key that is kept is
    /// never written over, ERR_STATE_ADOPT_KEPT_17015); `empty` (no bytes, a table with no
    /// line, no key to take, ERR_STATE_ADOPT_EMPTY_17016); `unreadable` (not there, not
    /// text, not JSON: left alone, ERR_STATE_ADOPT_17003, and the other files are still
    /// taken); `stale` (a hunt table of another timeline or of another content of this
    /// one, ERR_STATE_STALE_17006); `not_mine` (not a file allymacb keeps things in:
    /// another tool's, the case.agentc00pr of a whole case, a NAME.hunt.csv with another
    /// header, ERR_STATE_ADOPT_NOT_MINE_17017); `document` (a --resident-report summary:
    /// allymacb never reads it back, so where it goes is for whoever copies the timeline
    /// to decide, ERR_STATE_ADOPT_DOCUMENT_17018); `not_written` (what is kept could not
    /// be written, with the code of why: ERR_STATE_WRITE_17002, ERR_STATE_CORRUPT_17001,
    /// ERR_STATE_BUSY_17004, ERR_STATE_OTHER_17007). A file with a part this allymacb
    /// does not read (a word a later allymacb added) is taken as found and the part is
    /// named (ERR_STATE_UNREAD_17014). The keys go in one writing under the lock of the
    /// file, so other programs writing at the same moment lose nothing; when nothing is
    /// taken nothing is written, so running it twice leaves every file as it was, byte for
    /// byte. Exit code 0 when every file was taken or left for one of the reasons above; 2
    /// when what is kept could not be written; 1 for a mistake in what was asked (the
    /// timeline is not there). --state-json prints the result for a program.
    /// Example: --state /cases/one/processed/WS01/allymacb/WS01.allymacb.csv --state-adopt
    /// /results/WS01.hunt.csv /results/WS01.allymacb --state-json
    #[arg(long = "state-adopt", value_name = "FILE", num_args = 1.., help_heading = "What is remembered of a timeline (no window)")]
    pub state_adopt: Vec<PathBuf>,

    /// With --state-adopt: print the result as one JSON object on standard output and
    /// nothing else there (the lines for a person go to standard error):
    /// {"allymacb_adopt": 1, "timeline": the CSV, "kept_in": the file what is kept is in,
    /// "slot": the key of the timeline in the file of a case or null, "changed": whether
    /// anything was written (that file, or the cache of the case for a table), "rev": the
    /// count of writings of the file of a case (0 for BASE.allymacb, which keeps no count;
    /// null when the file is not there),
    /// "error": null or why what is kept could not be written, "files": [one object a
    /// file given, in the order given]}. Each file: {"path": as given, "kind": hunt_table |
    /// state | agentc00pr_state | resident_report | other, "outcome": taken |
    /// kept_existing | empty | unreadable | not_mine | document | stale | not_written,
    /// "code": the ERR_STATE code of why it was not taken or null when it was, "key": the
    /// key it goes under (`hunt`) or null for a file of several keys, "keys_taken": [the
    /// keys written], "keys_kept": [the keys the timeline already had], "unread": [the
    /// parts this allymacb does not read, as `window.span`], "detail": a sentence}
    #[arg(long = "state-json", help_heading = "What is remembered of a timeline (no window)")]
    pub state_json: bool,

    /// With --state: add one to a number kept under KEY in the object of TOOL, TIMES
    /// times, each as one writing of its own. For the tests of the shared file with
    /// several processes
    #[arg(long = "state-add", value_name = "TOOL:KEY:TIMES", hide = true)]
    pub state_add: Option<String>,
}
