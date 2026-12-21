use std::fmt;

/// Standardized error codes for DFIR forensic auditing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[allow(dead_code)]
pub enum ErrorCode {
    // I/O & Filesystem (E1xxx)
    IoError = 1001,
    FileNotFound = 1002,
    PermissionDenied = 1003,

    // Windows NTFS & MFT (E2xxx)
    MftInitFailed = 2001,
    MftEntryCorrupt = 2002,
    MftAttributeInvalid = 2003,
    MftResidentExtractionFailed = 2004,

    // USN Journal (E3xxx)
    UsnTruncated = 3001,
    UsnInvalidRecordLength = 3002,
    UsnUnsupportedVersion = 3003,

    // Linux Ext4 (E4xxx)
    Ext4SuperblockInvalid = 4001,
    Ext4DirectoryTraversalFailed = 4002,
    Ext4MetadataReadFailed = 4003,
    // XFS and LVM (E41xx, E42xx)
    XfsSuperblockInvalid = 4101,
    XfsMetadataReadFailed = 4102,
    LvmMetadataInvalid = 4201,

    // Archives (E5xxx)
    ArchiveDecompressionFailed = 5001,
    ArchiveCorrupt = 5002,
    ArchiveUnsupportedFormat = 5003,

    // Disk Images (E6xxx)
    ImageReadFailed = 6001,
    ImagePartitionTableCorrupt = 6002,
    ImageUnsupportedFormat = 6003,
    ImageContainerDamaged = 6004,
    ImageHasParent = 6005,
    ImageExtentMissing = 6006,

    // Bodyfile (E7xxx)
    BodyfileInvalidFieldCount = 7001,
    BodyfileTimestampInvalid = 7002,
    BodyfileNumericFieldInvalid = 7003,

    // Timestamps (E8xxx)
    TimestampOutOfRange = 8001,
    FiletimeInvalid = 8002,

    // Export & Formatting (E9xxx)
    CsvExportFailed = 9001,

    // Evidence ingestion (E10xxx)
    EvidenceUnrecognized = 10001,
    EvidenceNothingParsed = 10002,

    // A timeline written before: the window and the table operations (E11xxx to E16xxx,
    // see docs/window.md)
    TableNotFound = 11001,
    TableUnreadable = 11002,
    TableIsDirectory = 11003,
    TableEmpty = 11004,
    TableNotAllymacb = 11005,
    TableColumnCount = 11006,
    TableIsHuntTable = 11007,
    TableRowColumns = 11008,
    TableReadFailed = 11009,
    TableChangedOnDisk = 11010,
    TableTooLarge = 11011,
    TableBinary = 11012,
    TableOldLayout = 11013,
    TableRowTime = 11014,
    HuntTableInvalid = 11015,
    TableGivenTwice = 11016,
    TableNoneGiven = 11017,
    TableLoadCancelled = 11018,
    TableMemory = 11019,
    FilterUnknownColumn = 12001,
    FilterUnterminatedQuote = 12002,
    FilterBadNumber = 12003,
    FilterEmptyValue = 12004,
    FilterBadOperator = 12005,
    FilterBadTime = 12006,
    FilterTimeOrder = 12007,
    FilterBadEvent = 12008,
    FilterEventsFile = 12009,
    FilterBadMacb = 12010,
    FilterBadHunt = 12011,
    FilterBadVerdict = 12012,
    FilterBadDeleted = 12013,
    FilterTooLong = 12014,
    FilterTimeColumn = 12015,
    MarksBadVerdict = 13001,
    MarksNoteTooLong = 13002,
    MarksNoteLineBreak = 13003,
    MarksFileChanged = 13004,
    MarksSaveFailed = 13005,
    MarksReadOnly = 13006,
    MarksNoFilter = 13007,
    MarksNoRows = 13008,
    MarksTooMany = 13009,
    MarksNothingAsked = 13010,
    AgentNotFound = 14001,
    AgentStartFailed = 14002,
    AgentRefused = 14003,
    AgentCaseOpenElsewhere = 14004,
    AgentTimelineMissing = 14005,
    AgentCaseName = 14006,
    AgentTooManyRows = 14007,
    AgentEventsWrite = 14008,
    AgentCasesFailed = 14009,
    AgentFolderIsFile = 14010,
    AgentNoRows = 14011,
    WindowNotBuilt = 15001,
    WindowPictureNeedsShot = 15002,
    WindowShotWrite = 15003,
    WindowBadRenderer = 15004,
    WindowOpenFailed = 15005,
    WindowBadView = 15006,
    WindowBadShotSize = 15007,
    WindowShotTimeout = 15008,
    WindowBadColumns = 15009,
    WindowOptionNeedsUi = 15010,
    WindowRowNotFound = 15011,
    WindowConflict = 15012,
    WindowFellBack = 15013,
    WindowSlowFrames = 15014,
    WindowStartAgain = 15015,
    ExportWriteFailed = 16001,
    ExportOverInput = 16002,
    ExportBadBucket = 16003,
    ExportBadDepth = 16004,
    // What allymacb keeps of a timeline, in one file (E17xxx, see docs/window.md)
    StateCorrupt = 17001,
    StateWrite = 17002,
    StateAdopt = 17003,
    StateBusy = 17004,
    StatePart = 17005,
    StateStale = 17006,
    StateOther = 17007,
    StateTable = 17008,
    StateNoLock = 17009,
    StateOptions = 17010,
    SavedFilterName = 17011,
    SavedFilterNotFound = 17012,
    SavedFilterEmpty = 17013,
    StateUnread = 17014,
    StateAdoptKept = 17015,
    StateAdoptEmpty = 17016,
    StateAdoptNotMine = 17017,
    StateAdoptDocument = 17018,
}

impl ErrorCode {
    pub fn as_str(&self) -> &'static str {
        match self {
            ErrorCode::IoError => "ERR_IO_1001",
            ErrorCode::FileNotFound => "ERR_FILE_NOT_FOUND_1002",
            ErrorCode::PermissionDenied => "ERR_PERMISSION_DENIED_1003",
            ErrorCode::MftInitFailed => "ERR_MFT_INIT_2001",
            ErrorCode::MftEntryCorrupt => "ERR_MFT_ENTRY_CORRUPT_2002",
            ErrorCode::MftAttributeInvalid => "ERR_MFT_ATTR_INVALID_2003",
            ErrorCode::MftResidentExtractionFailed => "ERR_MFT_RESIDENT_DUMP_2004",
            ErrorCode::UsnTruncated => "ERR_USN_TRUNCATED_3001",
            ErrorCode::UsnInvalidRecordLength => "ERR_USN_INVALID_LENGTH_3002",
            ErrorCode::UsnUnsupportedVersion => "ERR_USN_UNSUPPORTED_VERSION_3003",
            ErrorCode::Ext4SuperblockInvalid => "ERR_EXT4_SUPERBLOCK_4001",
            ErrorCode::Ext4DirectoryTraversalFailed => "ERR_EXT4_TRAVERSAL_4002",
            ErrorCode::Ext4MetadataReadFailed => "ERR_EXT4_METADATA_4003",
            ErrorCode::XfsSuperblockInvalid => "ERR_XFS_SUPERBLOCK_4101",
            ErrorCode::XfsMetadataReadFailed => "ERR_XFS_METADATA_4102",
            ErrorCode::LvmMetadataInvalid => "ERR_LVM_METADATA_4201",
            ErrorCode::ArchiveDecompressionFailed => "ERR_ARCHIVE_DECOMPRESS_5001",
            ErrorCode::ArchiveCorrupt => "ERR_ARCHIVE_CORRUPT_5002",
            ErrorCode::ArchiveUnsupportedFormat => "ERR_ARCHIVE_UNSUPPORTED_5003",
            ErrorCode::ImageReadFailed => "ERR_IMAGE_READ_6001",
            ErrorCode::ImagePartitionTableCorrupt => "ERR_IMAGE_PARTITION_6002",
            ErrorCode::ImageUnsupportedFormat => "ERR_IMAGE_UNSUPPORTED_6003",
            ErrorCode::ImageContainerDamaged => "ERR_IMAGE_CONTAINER_DAMAGED_6004",
            ErrorCode::ImageHasParent => "ERR_IMAGE_HAS_PARENT_6005",
            ErrorCode::ImageExtentMissing => "ERR_IMAGE_EXTENT_MISSING_6006",
            ErrorCode::BodyfileInvalidFieldCount => "ERR_BODYFILE_FIELDS_7001",
            ErrorCode::BodyfileTimestampInvalid => "ERR_BODYFILE_TIMESTAMP_7002",
            ErrorCode::BodyfileNumericFieldInvalid => "ERR_BODYFILE_NUMERIC_7003",
            ErrorCode::TimestampOutOfRange => "ERR_TIMESTAMP_RANGE_8001",
            ErrorCode::FiletimeInvalid => "ERR_FILETIME_INVALID_8002",
            ErrorCode::CsvExportFailed => "ERR_CSV_EXPORT_9001",
            ErrorCode::EvidenceUnrecognized => "ERR_EVIDENCE_UNRECOGNIZED_10001",
            ErrorCode::EvidenceNothingParsed => "ERR_EVIDENCE_NOTHING_PARSED_10002",
            ErrorCode::TableNotFound => "ERR_TABLE_NOT_FOUND_11001",
            ErrorCode::TableUnreadable => "ERR_TABLE_UNREADABLE_11002",
            ErrorCode::TableIsDirectory => "ERR_TABLE_IS_DIRECTORY_11003",
            ErrorCode::TableEmpty => "ERR_TABLE_EMPTY_11004",
            ErrorCode::TableNotAllymacb => "ERR_TABLE_NOT_ALLYMACB_11005",
            ErrorCode::TableColumnCount => "ERR_TABLE_COLUMN_COUNT_11006",
            ErrorCode::TableIsHuntTable => "ERR_TABLE_IS_HUNT_TABLE_11007",
            ErrorCode::TableRowColumns => "ERR_TABLE_ROW_COLUMNS_11008",
            ErrorCode::TableReadFailed => "ERR_TABLE_READ_FAILED_11009",
            ErrorCode::TableChangedOnDisk => "ERR_TABLE_CHANGED_ON_DISK_11010",
            ErrorCode::TableTooLarge => "ERR_TABLE_TOO_LARGE_11011",
            ErrorCode::TableBinary => "ERR_TABLE_BINARY_11012",
            ErrorCode::TableOldLayout => "ERR_TABLE_OLD_LAYOUT_11013",
            ErrorCode::TableRowTime => "ERR_TABLE_ROW_TIME_11014",
            ErrorCode::HuntTableInvalid => "ERR_HUNT_TABLE_INVALID_11015",
            ErrorCode::TableGivenTwice => "ERR_TABLE_GIVEN_TWICE_11016",
            ErrorCode::TableNoneGiven => "ERR_TABLE_NONE_GIVEN_11017",
            ErrorCode::TableLoadCancelled => "ERR_TABLE_LOAD_CANCELLED_11018",
            ErrorCode::TableMemory => "ERR_TABLE_MEMORY_11019",
            ErrorCode::FilterUnknownColumn => "ERR_FILTER_UNKNOWN_COLUMN_12001",
            ErrorCode::FilterUnterminatedQuote => "ERR_FILTER_UNTERMINATED_QUOTE_12002",
            ErrorCode::FilterBadNumber => "ERR_FILTER_BAD_NUMBER_12003",
            ErrorCode::FilterEmptyValue => "ERR_FILTER_EMPTY_VALUE_12004",
            ErrorCode::FilterBadOperator => "ERR_FILTER_BAD_OPERATOR_12005",
            ErrorCode::FilterBadTime => "ERR_FILTER_BAD_TIME_12006",
            ErrorCode::FilterTimeOrder => "ERR_FILTER_TIME_ORDER_12007",
            ErrorCode::FilterBadEvent => "ERR_FILTER_BAD_EVENT_12008",
            ErrorCode::FilterEventsFile => "ERR_FILTER_EVENTS_FILE_12009",
            ErrorCode::FilterBadMacb => "ERR_FILTER_BAD_MACB_12010",
            ErrorCode::FilterBadHunt => "ERR_FILTER_BAD_HUNT_12011",
            ErrorCode::FilterBadVerdict => "ERR_FILTER_BAD_VERDICT_12012",
            ErrorCode::FilterBadDeleted => "ERR_FILTER_BAD_DELETED_12013",
            ErrorCode::FilterTooLong => "ERR_FILTER_TOO_LONG_12014",
            ErrorCode::FilterTimeColumn => "ERR_FILTER_TIME_COLUMN_12015",
            ErrorCode::MarksBadVerdict => "ERR_MARKS_BAD_VERDICT_13001",
            ErrorCode::MarksNoteTooLong => "ERR_MARKS_NOTE_TOO_LONG_13002",
            ErrorCode::MarksNoteLineBreak => "ERR_MARKS_NOTE_LINE_BREAK_13003",
            ErrorCode::MarksFileChanged => "ERR_MARKS_FILE_CHANGED_13004",
            ErrorCode::MarksSaveFailed => "ERR_MARKS_SAVE_FAILED_13005",
            ErrorCode::MarksReadOnly => "ERR_MARKS_READ_ONLY_13006",
            ErrorCode::MarksNoFilter => "ERR_MARKS_NO_FILTER_13007",
            ErrorCode::MarksNoRows => "ERR_MARKS_NO_ROWS_13008",
            ErrorCode::MarksTooMany => "ERR_MARKS_TOO_MANY_13009",
            ErrorCode::MarksNothingAsked => "ERR_MARKS_NOTHING_ASKED_13010",
            ErrorCode::AgentNotFound => "ERR_AGENT_NOT_FOUND_14001",
            ErrorCode::AgentStartFailed => "ERR_AGENT_START_FAILED_14002",
            ErrorCode::AgentRefused => "ERR_AGENT_REFUSED_14003",
            ErrorCode::AgentCaseOpenElsewhere => "ERR_AGENT_CASE_OPEN_ELSEWHERE_14004",
            ErrorCode::AgentTimelineMissing => "ERR_AGENT_TIMELINE_MISSING_14005",
            ErrorCode::AgentCaseName => "ERR_AGENT_CASE_NAME_14006",
            ErrorCode::AgentTooManyRows => "ERR_AGENT_TOO_MANY_ROWS_14007",
            ErrorCode::AgentEventsWrite => "ERR_AGENT_EVENTS_WRITE_14008",
            ErrorCode::AgentCasesFailed => "ERR_AGENT_CASES_FAILED_14009",
            ErrorCode::AgentFolderIsFile => "ERR_AGENT_FOLDER_IS_FILE_14010",
            ErrorCode::AgentNoRows => "ERR_AGENT_NO_ROWS_14011",
            ErrorCode::WindowNotBuilt => "ERR_WINDOW_NOT_BUILT_15001",
            ErrorCode::WindowPictureNeedsShot => "ERR_WINDOW_PICTURE_NEEDS_SHOT_15002",
            ErrorCode::WindowShotWrite => "ERR_WINDOW_SHOT_WRITE_15003",
            ErrorCode::WindowBadRenderer => "ERR_WINDOW_BAD_RENDERER_15004",
            ErrorCode::WindowOpenFailed => "ERR_WINDOW_OPEN_FAILED_15005",
            ErrorCode::WindowBadView => "ERR_WINDOW_BAD_VIEW_15006",
            ErrorCode::WindowBadShotSize => "ERR_WINDOW_BAD_SHOT_SIZE_15007",
            ErrorCode::WindowShotTimeout => "ERR_WINDOW_SHOT_TIMEOUT_15008",
            ErrorCode::WindowBadColumns => "ERR_WINDOW_BAD_COLUMNS_15009",
            ErrorCode::WindowOptionNeedsUi => "ERR_WINDOW_OPTION_NEEDS_UI_15010",
            ErrorCode::WindowRowNotFound => "ERR_WINDOW_ROW_NOT_FOUND_15011",
            ErrorCode::WindowConflict => "ERR_WINDOW_CONFLICT_15012",
            ErrorCode::WindowFellBack => "ERR_WINDOW_FELL_BACK_15013",
            ErrorCode::WindowSlowFrames => "ERR_WINDOW_SLOW_FRAMES_15014",
            ErrorCode::WindowStartAgain => "ERR_WINDOW_START_AGAIN_15015",
            ErrorCode::ExportWriteFailed => "ERR_EXPORT_WRITE_16001",
            ErrorCode::ExportOverInput => "ERR_EXPORT_OVER_INPUT_16002",
            ErrorCode::ExportBadBucket => "ERR_EXPORT_BAD_BUCKET_16003",
            ErrorCode::ExportBadDepth => "ERR_EXPORT_BAD_DEPTH_16004",
            ErrorCode::StateCorrupt => "ERR_STATE_CORRUPT_17001",
            ErrorCode::StateWrite => "ERR_STATE_WRITE_17002",
            ErrorCode::StateAdopt => "ERR_STATE_ADOPT_17003",
            ErrorCode::StateBusy => "ERR_STATE_BUSY_17004",
            ErrorCode::StatePart => "ERR_STATE_PART_17005",
            ErrorCode::StateStale => "ERR_STATE_STALE_17006",
            ErrorCode::StateOther => "ERR_STATE_OTHER_17007",
            ErrorCode::StateTable => "ERR_STATE_TABLE_17008",
            ErrorCode::StateNoLock => "ERR_STATE_NO_LOCK_17009",
            ErrorCode::StateOptions => "ERR_STATE_OPTIONS_17010",
            ErrorCode::SavedFilterName => "ERR_STATE_FILTER_NAME_17011",
            ErrorCode::SavedFilterNotFound => "ERR_STATE_FILTER_NOT_FOUND_17012",
            ErrorCode::SavedFilterEmpty => "ERR_STATE_FILTER_EMPTY_17013",
            ErrorCode::StateUnread => "ERR_STATE_UNREAD_17014",
            ErrorCode::StateAdoptKept => "ERR_STATE_ADOPT_KEPT_17015",
            ErrorCode::StateAdoptEmpty => "ERR_STATE_ADOPT_EMPTY_17016",
            ErrorCode::StateAdoptNotMine => "ERR_STATE_ADOPT_NOT_MINE_17017",
            ErrorCode::StateAdoptDocument => "ERR_STATE_ADOPT_DOCUMENT_17018",
        }
    }
}

impl ErrorCode {
    /// The short form the documentation uses: `E11005`.
    pub fn short(&self) -> String {
        format!("E{}", *self as u32)
    }
}

/// The codes of the window and of the table operations, each with what it means: what
/// `docs/window.md` lists, and what the tests check one by one.
pub const TABLE_CODES: &[(ErrorCode, &str)] = &[
    (ErrorCode::TableNotFound, "The timeline named with `--ui-timeline` (or opened in the window) does not exist"),
    (ErrorCode::TableUnreadable, "The timeline exists and cannot be opened (permissions, a lock of another program)"),
    (ErrorCode::TableIsDirectory, "A folder was given where a timeline CSV goes"),
    (ErrorCode::TableEmpty, "The file has no bytes, or no header line"),
    (ErrorCode::TableNotAllymacb, "The header has 19 columns and they are not allymacb's: the timeline of another tool"),
    (ErrorCode::TableColumnCount, "The header does not have 19 columns"),
    (ErrorCode::TableIsHuntTable, "The file is a `--hunt-out` findings table, given where a timeline goes (it goes in `--ui-hunt`)"),
    (ErrorCode::TableRowColumns, "Rows without the 19 columns: skipped and counted when some rows are good, an error when none is"),
    (ErrorCode::TableReadFailed, "Reading failed after the file was opened (a disk or network error halfway)"),
    (ErrorCode::TableChangedOnDisk, "Another program wrote the timeline while the window had it open"),
    (ErrorCode::TableTooLarge, "More rows than one table holds (4,294,967,294, or `--ui-max-rows`)"),
    (ErrorCode::TableBinary, "The first line is not text (NUL bytes or not UTF-8): not a CSV"),
    (ErrorCode::TableOldLayout, "A timeline written by an earlier allymacb, with other columns: write it again with this version"),
    (ErrorCode::TableRowTime, "Rows whose `time_created` cannot be read: kept, counted, and left out of any time range"),
    (ErrorCode::HuntTableInvalid, "The file given with `--ui-hunt` is not a `--hunt-out` findings table"),
    (ErrorCode::TableGivenTwice, "The same timeline was named twice"),
    (ErrorCode::TableNoneGiven, "An option that works on timelines was given without `--ui-timeline`"),
    (ErrorCode::TableLoadCancelled, "The reading of a timeline was stopped before its end (another one was opened, the window closed)"),
    (ErrorCode::TableMemory, "The timelines would take more memory than is free: they are not read (`ALLYMACB_UI_MEMORY_CHECK=off` reads them whatever the memory)"),
    (ErrorCode::FilterUnknownColumn, "`--ui-filter` names a column the timeline does not have"),
    (ErrorCode::FilterUnterminatedQuote, "A quote of the filter is opened and never closed"),
    (ErrorCode::FilterBadNumber, "A comparison (`size>`, `hunt_score>=`) with something that is not a number"),
    (ErrorCode::FilterEmptyValue, "A column with nothing after its `:` or `=`"),
    (ErrorCode::FilterBadOperator, "`>` or `<` on a column that is not a number (only `size` and `hunt_score` are)"),
    (ErrorCode::FilterBadTime, "`--ui-from` or `--ui-to` is not a UTC time"),
    (ErrorCode::FilterTimeOrder, "`--ui-from` is later than `--ui-to`"),
    (ErrorCode::FilterBadEvent, "`--ui-event` (or a line of `--ui-events-file`) names no row: every field empty, or a time that is not one"),
    (ErrorCode::FilterEventsFile, "The file of `--ui-events-file` cannot be read"),
    (ErrorCode::FilterBadMacb, "`macb:` with a letter that is not m, a, c or b"),
    (ErrorCode::FilterBadHunt, "`hunt=` with a word that is not a state of the hunt"),
    (ErrorCode::FilterBadVerdict, "`verdict=` with a word that is not a verdict"),
    (ErrorCode::FilterBadDeleted, "`deleted=` with a word that is not yes, no or a way of being deleted"),
    (ErrorCode::FilterTooLong, "A filter of more than 64 terms or 4096 characters"),
    (ErrorCode::FilterTimeColumn, "`time_created` in `--ui-filter`: a time range goes in `--ui-from` and `--ui-to`"),
    (ErrorCode::MarksBadVerdict, "`--mark` with a word that is not confirmed, suspicious, benign or none"),
    (ErrorCode::MarksNoteTooLong, "A note of more than 4000 characters"),
    (ErrorCode::MarksNoteLineBreak, "A note given with `--note` has a line break: a note is one line of the CSV"),
    (ErrorCode::MarksFileChanged, "The row to mark is not where it was when the timeline was read: another program wrote the file. Nothing is written"),
    (ErrorCode::MarksSaveFailed, "The marks could not be written (disk full, the file locked); the timeline is as it was"),
    (ErrorCode::MarksReadOnly, "The timeline or its folder cannot be written to; the marks stay in the window"),
    (ErrorCode::MarksNoFilter, "`--mark` or `--note` with no filter: marking every row needs `--mark-all`"),
    (ErrorCode::MarksNoRows, "No row passes the filters: nothing was marked"),
    (ErrorCode::MarksTooMany, "More rows pass the filters than `--mark-limit` allows in one go"),
    (ErrorCode::MarksNothingAsked, "`--mark-all` or `--mark-limit` without `--mark` or `--note`"),
    (ErrorCode::AgentNotFound, "agentc00pr is not where `AGENTC00PR_EXE` says, nor next to allymacb, nor on the PATH"),
    (ErrorCode::AgentStartFailed, "agentc00pr was found and could not be started"),
    (ErrorCode::AgentRefused, "agentc00pr did not take the timeline; its own last line says why"),
    (ErrorCode::AgentCaseOpenElsewhere, "The case is open in a window of agentc00pr, which is the one that saves it"),
    (ErrorCode::AgentTimelineMissing, "A timeline to take to agentc00pr does not exist"),
    (ErrorCode::AgentCaseName, "A new case needs a name and the folder gives none (`--agentc00pr-name`)"),
    (ErrorCode::AgentTooManyRows, "More than 2000 rows handed to agentc00pr at once"),
    (ErrorCode::AgentEventsWrite, "The file that names the rows to agentc00pr could not be written in the temporary folder"),
    (ErrorCode::AgentCasesFailed, "agentc00pr could not list its cases"),
    (ErrorCode::AgentFolderIsFile, "`--to-agentc00pr` names a file: a case is a folder"),
    (ErrorCode::AgentNoRows, "None of the rows named by agentc00pr (`--ui-event`) is in the timelines opened"),
    (ErrorCode::WindowNotBuilt, "This allymacb was built without the window (`--no-default-features`)"),
    (ErrorCode::WindowPictureNeedsShot, "`--ui-renderer picture` opens no window: it needs `--ui-shot`"),
    (ErrorCode::WindowShotWrite, "The picture of `--ui-shot` could not be written"),
    (ErrorCode::WindowBadRenderer, "`--ui-renderer` is not glow, software or picture"),
    (ErrorCode::WindowOpenFailed, "Neither OpenGL nor the CPU renderer could open a window (no display)"),
    (ErrorCode::WindowBadView, "`--ui-view` is not timeline, hunt or folders"),
    (ErrorCode::WindowBadShotSize, "`--ui-shot-size` is not WIDTHxHEIGHT between 800x500 and 7680x4320, or `--ui-shot-scale` is not between 1 and 3"),
    (ErrorCode::WindowShotTimeout, "The picture was not taken in fifteen minutes: what was opening did not end"),
    (ErrorCode::WindowBadColumns, "`--ui-columns` names a column the timeline does not have"),
    (ErrorCode::WindowOptionNeedsUi, "An option of the window was given without `--ui`"),
    (ErrorCode::WindowRowNotFound, "`--ui-row` names a row the timelines do not have"),
    (ErrorCode::WindowConflict, "`--ui` together with evidence to parse or with an option that works without the window"),
    (ErrorCode::WindowFellBack, "OpenGL could not open the window: the same command is started again drawn by the CPU (a warning: the window opens)"),
    (ErrorCode::WindowSlowFrames, "Frames came slowly for a while: the effects were turned off so the window answers at once (a warning; `--ui-motion` keeps them on)"),
    (ErrorCode::WindowStartAgain, "OpenGL could not open the window, and allymacb could not be started again drawn by the CPU (`--ui-renderer software` asks for the CPU from the start)"),
    (ErrorCode::ExportWriteFailed, "A table (`--filter-out`, `--folders-out`, `--density-out`, `--findings-out`) could not be written"),
    (ErrorCode::ExportOverInput, "An output names one of the timelines being read: it would be overwritten while read"),
    (ErrorCode::ExportBadBucket, "`--density-bucket` is not a span of time (`auto`, `90s`, `15m`, `1h`, `1d`)"),
    (ErrorCode::ExportBadDepth, "`--folders-depth` is not a number from 0 to 32"),
    (ErrorCode::StateCorrupt, "The file allymacb keeps of a timeline (`BASE.allymacb`, or the `case.agentc00pr` of its case) is there and is not a JSON object: it is left as it is and never written over"),
    (ErrorCode::StateWrite, "That file could not be written (a folder without write permission, a full disk): what is remembered stays in the window until it closes"),
    (ErrorCode::StateAdopt, "A file an older version left (the doubled name, a `NAME.agentc00pr`, a `NAME.hunt.csv`), next to the timeline or given with `--state-adopt`, could not be taken into the one file (it is not there, does not read, or did not read back the same): it is left where it is"),
    (ErrorCode::StateBusy, "Another program held that file for more than 5 seconds: the change is written at the next one, or when the window closes"),
    (ErrorCode::StatePart, "`--state-part` names a part that is not kept of the timeline"),
    (ErrorCode::StateStale, "The hunt table kept, or one given with `--state-adopt`, was worked out from another content of the timeline than the one read now: it is not used (a warning)"),
    (ErrorCode::StateOther, "The file under the name this timeline would use is the one of another timeline: nothing is written to it"),
    (ErrorCode::StateTable, "The hunt table kept cannot be read back (cut, or packed in a way this allymacb does not know): it is not used (a warning)"),
    (ErrorCode::StateNoLock, "The folder gives no file locks (a network share): what is kept is written and read back to check it, but two programs saving in the same instant could lose a change (a warning)"),
    (ErrorCode::StateOptions, "An option of `--state` given without what it goes with or with something it cannot go with, or `--state-out` naming a file that exists"),
    (ErrorCode::SavedFilterName, "The name of a saved filter is empty, longer than 80 characters or has a line break, or `--rename-filter` gives the name of another saved filter"),
    (ErrorCode::SavedFilterNotFound, "No filter is saved under that name for the timeline"),
    (ErrorCode::SavedFilterEmpty, "`--save-filter` with no filter to save: give `--ui-filter`, `--ui-from` or `--ui-to` with it"),
    (ErrorCode::StateUnread, "One part of what is kept of a timeline is not of the kind this allymacb reads (a value of another type, a word a later allymacb added): that part alone is not used, it is left in the file and written back as found with every writing, and the rest is used (a warning)"),
    (ErrorCode::StateAdoptKept, "`--state-adopt`: the timeline already has that part kept, and a part that is kept is never written over: the file given is left as it is (not a failure)"),
    (ErrorCode::StateAdoptEmpty, "`--state-adopt`: the file given has nothing to take (no bytes, a table with no line, no key besides the ones that name its timeline) (not a failure)"),
    (ErrorCode::StateAdoptNotMine, "`--state-adopt`: the file given is not one allymacb keeps things in (another tool's file, the file of a whole case, a `NAME.hunt.csv` that is not a hunt table): it is left as it is (not a failure)"),
    (ErrorCode::StateAdoptDocument, "`--state-adopt`: the file given is a document for people, which allymacb never reads back: where it goes is for whoever copies the timeline to decide (not a failure)"),
];

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

/// Rich, contextual error type carrying forensic error codes.
#[derive(Debug)]
#[allow(dead_code)]
pub enum AllyError {
    Io {
        code: ErrorCode,
        source: std::io::Error,
        context: String,
    },
    Mft {
        code: ErrorCode,
        entry: Option<u64>,
        message: String,
    },
    Usn {
        code: ErrorCode,
        offset: u64,
        message: String,
    },
    Ext4 {
        code: ErrorCode,
        message: String,
    },
    Archive {
        code: ErrorCode,
        path: String,
        message: String,
    },
    Image {
        code: ErrorCode,
        path: String,
        message: String,
    },
    Bodyfile {
        code: ErrorCode,
        line: usize,
        message: String,
    },
    Timestamp {
        code: ErrorCode,
        raw_value: i64,
        message: String,
    },
    Csv {
        code: ErrorCode,
        message: String,
    },
    Evidence {
        code: ErrorCode,
        path: String,
        message: String,
    },
    /// A timeline written before, read as a table.
    Table {
        code: ErrorCode,
        path: String,
        message: String,
    },
    /// A filter over the rows of a table.
    Filter {
        code: ErrorCode,
        text: String,
        message: String,
    },
    /// The analyst's verdict and notes, written into a timeline.
    Marks {
        code: ErrorCode,
        path: String,
        message: String,
    },
    /// The hand-over with agentc00pr.
    Agent {
        code: ErrorCode,
        message: String,
    },
    /// The window itself.
    Window {
        code: ErrorCode,
        message: String,
    },
    /// A table written from a timeline.
    Export {
        code: ErrorCode,
        path: String,
        message: String,
    },
    /// What allymacb keeps of a timeline, in one file.
    State {
        code: ErrorCode,
        message: String,
    },
}

impl AllyError {
    #[allow(dead_code)]
    pub fn code(&self) -> ErrorCode {
        match self {
            AllyError::Io { code, .. } => *code,
            AllyError::Mft { code, .. } => *code,
            AllyError::Usn { code, .. } => *code,
            AllyError::Ext4 { code, .. } => *code,
            AllyError::Archive { code, .. } => *code,
            AllyError::Image { code, .. } => *code,
            AllyError::Bodyfile { code, .. } => *code,
            AllyError::Timestamp { code, .. } => *code,
            AllyError::Csv { code, .. } => *code,
            AllyError::Evidence { code, .. } => *code,
            AllyError::Table { code, .. } => *code,
            AllyError::Filter { code, .. } => *code,
            AllyError::Marks { code, .. } => *code,
            AllyError::Agent { code, .. } => *code,
            AllyError::Window { code, .. } => *code,
            AllyError::Export { code, .. } => *code,
            AllyError::State { code, .. } => *code,
        }
    }

    /// Builds an I/O error with a path-bearing context, mapping the
    /// `ErrorKind` to the matching forensic code.
    pub fn io_with_context(err: std::io::Error, context: impl Into<String>) -> Self {
        let code = match err.kind() {
            std::io::ErrorKind::NotFound => ErrorCode::FileNotFound,
            std::io::ErrorKind::PermissionDenied => ErrorCode::PermissionDenied,
            _ => ErrorCode::IoError,
        };
        AllyError::Io {
            code,
            source: err,
            context: context.into(),
        }
    }
}

impl fmt::Display for AllyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AllyError::Io { code, source, context } => {
                write!(f, "[{}] I/O Error: {} (Context: {})", code, source, context)
            }
            AllyError::Mft { code, entry, message } => {
                if let Some(e) = entry {
                    write!(f, "[{}] MFT Entry #{}: {}", code, e, message)
                } else {
                    write!(f, "[{}] MFT: {}", code, message)
                }
            }
            AllyError::Usn { code, offset, message } => {
                write!(f, "[{}] USN Journal at offset 0x{:X}: {}", code, offset, message)
            }
            AllyError::Ext4 { code, message } => {
                write!(f, "[{}] Linux filesystem error: {}", code, message)
            }
            AllyError::Archive { code, path, message } => {
                write!(f, "[{}] Archive '{}': {}", code, path, message)
            }
            AllyError::Image { code, path, message } => {
                write!(f, "[{}] Forensic Image '{}': {}", code, path, message)
            }
            AllyError::Bodyfile { code, line, message } => {
                write!(f, "[{}] Bodyfile line {}: {}", code, line, message)
            }
            AllyError::Timestamp { code, raw_value, message } => {
                write!(f, "[{}] Timestamp (raw: {}): {}", code, raw_value, message)
            }
            AllyError::Csv { code, message } => {
                write!(f, "[{}] CSV Timeline: {}", code, message)
            }
            AllyError::Evidence { code, path, message } => {
                write!(f, "[{}] Evidence '{}': {}", code, path, message)
            }
            AllyError::Table { code, path, message } => {
                write!(f, "[{}] Timeline '{}': {}", code, path, message)
            }
            AllyError::Filter { code, text, message } => {
                write!(f, "[{}] Filter '{}': {}", code, text, message)
            }
            AllyError::Marks { code, path, message } => {
                write!(f, "[{}] Marks of '{}': {}", code, path, message)
            }
            AllyError::Agent { code, message } => {
                write!(f, "[{}] agentc00pr: {}", code, message)
            }
            AllyError::Window { code, message } => {
                write!(f, "[{}] Window: {}", code, message)
            }
            AllyError::Export { code, path, message } => {
                write!(f, "[{}] Output '{}': {}", code, path, message)
            }
            AllyError::State { code, message } => {
                write!(f, "[{}] {}", code, message)
            }
        }
    }
}

impl std::error::Error for AllyError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AllyError::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

impl From<std::io::Error> for AllyError {
    fn from(err: std::io::Error) -> Self {
        AllyError::io_with_context(err, "Standard filesystem I/O")
    }
}

impl AllyError {
    pub fn table(code: ErrorCode, path: &std::path::Path, message: impl Into<String>) -> Self {
        AllyError::Table { code, path: path.display().to_string(), message: message.into() }
    }

    pub fn filter(code: ErrorCode, text: &str, message: impl Into<String>) -> Self {
        AllyError::Filter { code, text: text.to_string(), message: message.into() }
    }

    pub fn marks(code: ErrorCode, path: &std::path::Path, message: impl Into<String>) -> Self {
        AllyError::Marks { code, path: path.display().to_string(), message: message.into() }
    }

    pub fn agent(code: ErrorCode, message: impl Into<String>) -> Self {
        AllyError::Agent { code, message: message.into() }
    }

    pub fn window(code: ErrorCode, message: impl Into<String>) -> Self {
        AllyError::Window { code, message: message.into() }
    }

    pub fn state(code: ErrorCode, message: impl Into<String>) -> Self {
        AllyError::State { code, message: message.into() }
    }

    pub fn export(code: ErrorCode, path: &std::path::Path, message: impl Into<String>) -> Self {
        AllyError::Export { code, path: path.display().to_string(), message: message.into() }
    }

    /// Whether the mistake is in what was asked (an option, a filter): exit code 1. The
    /// rest is something that could not be done: exit code 2.
    pub fn is_usage(&self) -> bool {
        use ErrorCode::*;
        matches!(self, AllyError::Filter { .. })
            || matches!(
                self.code(),
                TableGivenTwice | TableNoneGiven | MarksBadVerdict | MarksNoteTooLong | MarksNoteLineBreak | MarksNoFilter | MarksNothingAsked | AgentCaseName | AgentFolderIsFile
                    | WindowPictureNeedsShot | WindowBadRenderer | WindowBadView | WindowBadShotSize | WindowBadColumns | WindowOptionNeedsUi | WindowConflict | ExportOverInput | ExportBadBucket | ExportBadDepth | StatePart | StateOptions | SavedFilterName | SavedFilterNotFound | SavedFilterEmpty
            )
    }
}

pub type Result<T> = std::result::Result<T, AllyError>;
