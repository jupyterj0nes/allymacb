# Output

[← README](../README.md)

The timeline CSV column by column, what each source fills, what goes to stdout and stderr, exit codes and error codes.

```csv
time_created,host,action,type,source,uid,gid,volume,size,mode,deleted,meta,file_name,evidence,hunt,hunt_score,hunt_why,verdict,notes
1991-10-03T02:25:06Z,uac_results_server01,,m...,bodyfile,0,0,,72834,-rw-r--r--,,8989,/usr/share/fonts/putb.pfa,uac_results_server01.tar.gz:bodyfile.txt,,,rule m_before_b (medium): modification before creation,,
2024-02-04T12:35:00Z,,,macb,mft,0,0,p2,1024,-/-rwxrwxrwx,,34567,C:\Windows\System32\cmd.exe,disk.E01:p2:$MFT,,,,,
2024-02-04T12:35:00Z,,,macb,mft,0,0,p2,1024,-/-rwxrwxrwx,,34567,C:\Windows\System32\cmd.exe ($FILE_NAME: cmd.exe),disk.E01:p2:$MFT,,,,,
2024-02-03T09:12:41Z,,,macb,carved,0,0,p2,1024,-/-rwxrwxrwx,unallocated,34567,C:\Windows\System32\cmd.exe (carved @0x1A2B3C00),disk.E01:p2,,,,,
2026-09-23T23:05:14Z,uac-server02,,.a..,ext4,0,0,p1,1261,drwxr-xr-x,dtime,1572998,/boot/grub2/datetime.mod,uac-server02.tar.gz:disk.img:p1,,,,,
2026-09-24T18:42:22Z,,created,....,usn,0,0,C:,4096,-/-rwxrwxrwx,,45120,C:\Windows\Temp\payload.exe (USN: FILE_CREATE+CLOSE),$J,significant,17,$SI creation before the $FILE_NAME creation; creation time in whole seconds,,
2001-01-01T00:00:00Z,,,macb,mft,0,0,C:,4096,-/-rwxrwxrwx,,45120,C:\Windows\Temp\payload.exe,$MFT,significant,40,"rule si_before_fn (high): $SI creation before the $FILE_NAME creation; rule si_subsec_zero (high): $SI times in whole seconds, the $FILE_NAME ones not; $SI creation before the $FILE_NAME creation; creation time in whole seconds",,
```

The last two rows come from a run with `--investigation-from`. The last one has both voices: its rules (23 points, measured) and the statistical hunt (17 points) add up to 40. Without `--investigation-from`, a row with rules carries the state they give and their points; a row without any is left with an empty tail. The first row shows a rule measured common on its kind of record (`m_before_b` on Unix, see [Anti-forensics indicators](anti-forensics.md#how-much-a-rule-is-worth)): it gives no state and no points, only its clause.

The 19 columns are those of [masstin's timeline](https://github.com/jupyterj0nes/masstin/blob/main/docs/csv-format.md), each in the position of the masstin column closest in meaning, so a timeline of each read side by side keeps the same kind of value in the same column:

| # | masstin | allymacb | |
|---|---|---|---|
| 1 | `time_created` | `time_created` | UTC ISO 8601 timestamp of the event the row represents. Sub-second digits are printed when present. |
| 2 | `dst_computer` | `host` | The collection the row came from: the name of a UAC or KAPE archive, or the stem of a bodyfile (`server01.body`). Empty for a loose `$MFT` or an image. |
| 3 | `event_type` | `action` | What happened to the file, when the evidence says it: `created`, `deleted`, `renamed`, `modified` or `metadata`. Only USN rows carry it for now. |
| 4 | `event_id` | `type` | MACB flags of that timestamp (`macb`, `m...`, `.a..`, `..c.`, `...b`, combinations, or `....` for USN rows). |
| 5 | `logon_type` | `source` | What the row was built from: `mft`, `usn`, `bodyfile`, `ext4`, `xfs`, `fs` (host filesystem metadata of a directory walk or an extracted archive) or `carved`. |
| 6 | `target_user_name` | `uid` | Unix owner, `0` for NTFS. |
| 7 | `target_domain_name` | `gid` | Unix group, `0` for NTFS. |
| 8 | `src_computer` | `volume` | `C:` for a loose `$MFT` or `$J` (the drive letter of `-m`), `p1`, `p2`... for the partitions of an image in the order they were found, `p2:vg/lv` for a logical volume in an LVM partition. |
| 9 | `src_ip` | `size` | File size in bytes. |
| 10 | `subject_user_name` | `mode` | `ls -l` style permissions. NTFS has none, so NTFS rows use the `mactime` convention `-/-rwxrwxrwx` and `d/drwxrwxrwx`. |
| 11 | `subject_domain_name` | `deleted` | How the file is known to be deleted: `unallocated` (NTFS record not in use, ext4 inode without links, freed XFS inode), `dtime` (ext4 inode with a deletion time), `usn` (USN record with `FILE_DELETE`). Empty for a live file. |
| 12 | `logon_id` | `meta` | Inode or MFT record number: what ties the rows of one file together. |
| 13 | `detail` | `file_name` | Full path, with tags: `($FILE_NAME: name)`, `(USN: REASON+REASON)`, `($I30)`, `(carved @0xOFFSET)`. |
| 14 | `log_filename` | `evidence` | The input the row was read from, outermost first: `disk.E01:p2:$MFT`, `kape.zip:C/$MFT`, `triage:C/$Extend/$UsnJrnl%3A$J`. |
| 15 | `hunt` | `hunt` | The verdict on the row's file (see below). |
| 16 | `hunt_score` | `hunt_score` | How rare the file is, 0 to 100, on the scale of the four tools (`-10 · log10` of the share of normal records that show at least this): the stronger of the [statistical hunt](hunt.md)'s rarity on the volume's own baseline and the measured rarity of its [rules](anti-forensics.md), capped at 100. |
| 17 | `hunt_why` | `hunt_why` | One clause per rule, `rule <id> (<level>): ...`, strongest first, then what the hunt found unusual, in words. Clauses are separated by `; `. |
| 18 | `verdict` | `verdict` | The analyst's; written empty. |
| 19 | `notes` | `notes` | The analyst's; written empty. |

On masstin's columns 6 to 11 sit who logged in and from where; a filesystem keeps no author of a change, so those positions hold the file's attributes. The last five columns are masstin's analysis tail, with its names and its vocabulary, which masstin, caarea, faramir and allymacb share ([masstin's csv-format](https://github.com/jupyterj0nes/masstin/blob/main/docs/csv-format.md#the-same-tail-in-caarea-faramir-and-allymacb)). `hunt` holds one of six words: `significant`, `candidate`, `habitual`, `not_evaluated`, `baseline`, or nothing. The statistical hunt gives one, a rule another (a high rule `significant`, a medium one `candidate`), and the stronger wins; the volume has the first word on its own records (installed with it: `baseline`; one of a burst: `habitual`, see [Anti-forensics indicators](anti-forensics.md#the-volume-speaks-first)). `suspicious` is not among them: that is the analyst's word, in `verdict`. To keep only what the rules said, filter `hunt_why` on `rule `; to keep only the statistics, on its absence.

Every column is RFC 4180 escaped. `meta` and `file_name` come from the evidence, so a value starting with `=`, `+`, `-`, `@`, tab or CR is written quoted with a leading apostrophe. A file named `=cmd|' /C calc'!A0` does not execute when the CSV is opened in a spreadsheet.

## Per source

| Source | m | a | c | b | Notes |
|---|---|---|---|---|---|
| `$MFT`, `$STANDARD_INFORMATION` | yes | yes | yes | yes | `-n` adds `$FILE_NAME` rows. Size comes from the non-resident `$DATA` header, so files above the resident limit report their real size. ADS get their own rows with the same flags as the host record. Pre-1970 timestamps are kept; only FILETIME 0 is dropped. |
| `$UsnJrnl:$J` | | | | | Rows are `....` with the reason flags in the name; `action` and `deleted` come from them. |
| Bodyfile | yes | yes | yes | yes | Split from the right, so a `\|` inside a path does not shift the columns. `0` means unset. Lines with non-numeric uid, gid or size are rejected and counted. |
| ext4 | yes | yes | yes | yes | Read from the on-disk structures: inode number in `meta`, `ctime`, timestamps past 2038, and the inodes still marked deleted in the tables, with `deleted` set. SUID, SGID, sticky and device types are rendered. ext2 and ext3 block maps are followed too. |
| XFS | yes | yes | yes | yes (v5) | Every inode of every allocation group, read with the [rust-fs-xfs](https://github.com/antimatter-studios/rust-fs-xfs) driver: inode number in `meta`, nanoseconds, `crtime` on v5 filesystems (the default since RHEL 7.3). Freed inodes keep their creation time and the time of their last change (usually the deletion): `deleted` is `unallocated`, the name comes from directory slack when it survives (`(dir slack)`), otherwise `/[UNKNOWN]/inode_N`. |
| LVM2 | | | | | Not a filesystem: each linear logical volume of a physical volume is read as the ext4 or XFS it holds, with `volume` set to `p2:vg/lv`. |
| Directory walk | yes | yes | Unix only | yes | Timestamps come from the host filesystem, and the tool says so. They are read before anything of the run opens the folder, and every file and directory is opened with its access time frozen, so the rows show the folder as found and the run leaves no time on it. Real mode, uid, gid and inode on Unix hosts. |
| Extracted archive | yes | | | | Only the modification time the archive gives each entry, files and directories, nothing of the extracted copy: a folder the extraction made for a file has no row, an entry without a time (a gzip member with `MTIME` 0) has none either, and the rules see only the archive's time. `uid`, `gid` and `mode` are the ones the archive names (0 when it names no owner, as zip), and `meta` is 0: the copy's owner and inode are the analyst's machine. ZIP times are DOS local times with no zone, read as UTC. |
| Archive without artifacts | yes | | | | A zip or tar only preserves modification times. |
| Carved `FILE` record | yes | yes | yes | yes | Same rows as a live record (`-n` applies), tagged `(carved @0xOFFSET)` with the absolute offset in the image or file. `source` is `carved`. |
| Carved `$I30` entry | yes | yes | yes | yes | The `$FILE_NAME` copy kept in the directory index, tagged `($I30)`. Size and timestamps are the index's own. |

Orphans: an NTFS parent reference carries the sequence number of the directory record it pointed to. When that record has since been freed and reused, the file is reported as `[ORPHAN]\name` instead of being attached to whatever directory lives there now. This is what SleuthKit does with `$OrphanFiles`. A parent chain that loops, which only a crafted `$MFT` produces, is reported as `[CYCLE]\name`.

## stdout, stderr and exit codes

The CSV is the only thing written to stdout. The banner, progress bars, `[*]` status lines, `[!]` warnings and the final summary go to stderr.

| Exit code | Meaning |
|---|---|
| 0 | Every source was parsed. |
| 1 | Usage error. |
| 2 | Nothing could be parsed. No CSV is written. |
| 3 | CSV written, but at least one source failed or was missing, or the hunt CSV could not be written. The failures are listed on stderr. |

Anything skipped is reported: unreadable images, corrupt archives, rejected bodyfile lines, archive entries that tried to escape the extraction directory, ext4 inodes that could not be decoded. A short timeline is never silent.

## Error codes

| Code | Identifier | Meaning |
|---|---|---|
| E1001 | `ERR_IO_1001` | Filesystem I/O error |
| E1002 | `ERR_FILE_NOT_FOUND_1002` | Evidence file or path does not exist |
| E1003 | `ERR_PERMISSION_DENIED_1003` | Cannot read the evidence |
| E2001 | `ERR_MFT_INIT_2001` | Not an `$MFT`, or too damaged to parse |
| E2002 | `ERR_MFT_ENTRY_CORRUPT_2002` | Record corrupted or bad fixup array |
| E2003 | `ERR_MFT_ATTR_INVALID_2003` | Attribute record corrupted |
| E2004 | `ERR_MFT_RESIDENT_DUMP_2004` | Resident file could not be written |
| E3001 | `ERR_USN_TRUNCATED_3001` | USN stream ends inside a record |
| E3002 | `ERR_USN_INVALID_LENGTH_3002` | USN record length invalid |
| E3003 | `ERR_USN_UNSUPPORTED_VERSION_3003` | USN major version is not 2, 3 or 4 |
| E4001 | `ERR_EXT4_SUPERBLOCK_4001` | ext4 superblock missing or corrupt |
| E4002 | `ERR_EXT4_TRAVERSAL_4002` | Directory could not be read |
| E4003 | `ERR_EXT4_METADATA_4003` | Inode metadata could not be read |
| E4101 | `ERR_XFS_SUPERBLOCK_4101` | XFS superblock missing, corrupt or of a version the driver refuses |
| E4102 | `ERR_XFS_METADATA_4102` | XFS inode or directory could not be read |
| E4201 | `ERR_LVM_METADATA_4201` | LVM physical volume label or metadata could not be read |
| E5001 | `ERR_ARCHIVE_DECOMPRESS_5001` | Decompression failed |
| E5002 | `ERR_ARCHIVE_CORRUPT_5002` | Archive structure corrupted |
| E5003 | `ERR_ARCHIVE_UNSUPPORTED_5003` | Archive type not supported |
| E6001 | `ERR_IMAGE_READ_6001` | Image read or seek failure |
| E6002 | `ERR_IMAGE_PARTITION_6002` | No NTFS, ext4, XFS or LVM volume found |
| E6003 | `ERR_IMAGE_UNSUPPORTED_6003` | VirtualBox VDI container, a VMDK extent type that cannot be read, or a QCOW2 that is encrypted, keeps its data in an external file or is QCOW version 1 |
| E6004 | `ERR_IMAGE_CONTAINER_DAMAGED_6004` | A VMDK, VHD, VHDX or QCOW2 whose header, footer, grain directory, block table or metadata cannot be trusted (truncated streamOptimized export, damaged sparse header, table larger than the file) |
| E6005 | `ERR_IMAGE_HAS_PARENT_6005` | A differencing VHD/VHDX or a VMDK snapshot delta: it only holds the changes over its parent; give the merged disk |
| E6006 | `ERR_IMAGE_EXTENT_MISSING_6006` | A VMDK descriptor names an extent file that is not there (only the descriptor was collected), or a QCOW2 overlay names a backing file that is not in its folder |
| E7001 | `ERR_BODYFILE_FIELDS_7001` | Bodyfile line does not have 11 fields |
| E7002 | `ERR_BODYFILE_TIMESTAMP_7002` | Non-numeric timestamp in a bodyfile line |
| E7003 | `ERR_BODYFILE_NUMERIC_7003` | uid, gid or size is not an unsigned integer |
| E8001 | `ERR_TIMESTAMP_RANGE_8001` | Timestamp outside the supported range |
| E8002 | `ERR_FILETIME_INVALID_8002` | FILETIME is zero, negative or before 1601 |
| E9001 | `ERR_CSV_EXPORT_9001` | CSV could not be created or flushed |
| E10001 | `ERR_EVIDENCE_UNRECOGNIZED_10001` | Input is not a recognised evidence type |
| E10002 | `ERR_EVIDENCE_NOTHING_PARSED_10002` | No source could be parsed |

The window (`--ui`) and the tables of a timeline written with no window (`--filter-out`, `--mark`, `--to-agentc00pr` and the rest, [window.md](window.md)) have their own. E11xxx: a timeline that cannot be read. E12xxx: a filter that cannot be read. E13xxx: verdicts and notes. E14xxx: the hand-over with agentc00pr. E15xxx: the window itself. E16xxx: the tables written. These runs end with exit code 0 when done, 1 for a mistake in what was asked, 2 when it could not be done.

| Code | Identifier | Meaning |
|---|---|---|
| E11001 | `ERR_TABLE_NOT_FOUND_11001` | The timeline named with `--ui-timeline` (or opened in the window) does not exist |
| E11002 | `ERR_TABLE_UNREADABLE_11002` | The timeline exists and cannot be opened (permissions, a lock of another program) |
| E11003 | `ERR_TABLE_IS_DIRECTORY_11003` | A folder was given where a timeline CSV goes |
| E11004 | `ERR_TABLE_EMPTY_11004` | The file has no bytes, or no header line |
| E11005 | `ERR_TABLE_NOT_ALLYMACB_11005` | The header has 19 columns and they are not allymacb's: the timeline of another tool |
| E11006 | `ERR_TABLE_COLUMN_COUNT_11006` | The header does not have 19 columns |
| E11007 | `ERR_TABLE_IS_HUNT_TABLE_11007` | The file is a `--hunt-out` findings table, given where a timeline goes (it goes in `--ui-hunt`) |
| E11008 | `ERR_TABLE_ROW_COLUMNS_11008` | Rows without the 19 columns: skipped and counted when some rows are good, an error when none is |
| E11009 | `ERR_TABLE_READ_FAILED_11009` | Reading failed after the file was opened (a disk or network error halfway) |
| E11010 | `ERR_TABLE_CHANGED_ON_DISK_11010` | Another program wrote the timeline while the window had it open |
| E11011 | `ERR_TABLE_TOO_LARGE_11011` | More rows than one table holds (4,294,967,294, or `--ui-max-rows`) |
| E11012 | `ERR_TABLE_BINARY_11012` | The first line is not text (NUL bytes or not UTF-8): not a CSV |
| E11013 | `ERR_TABLE_OLD_LAYOUT_11013` | A timeline written by an earlier allymacb, with other columns: write it again with this version |
| E11014 | `ERR_TABLE_ROW_TIME_11014` | Rows whose `time_created` cannot be read: kept, counted, and left out of any time range |
| E11015 | `ERR_HUNT_TABLE_INVALID_11015` | The file given with `--ui-hunt` is not a `--hunt-out` findings table |
| E11016 | `ERR_TABLE_GIVEN_TWICE_11016` | The same timeline was named twice |
| E11017 | `ERR_TABLE_NONE_GIVEN_11017` | An option that works on timelines was given without `--ui-timeline` |
| E11018 | `ERR_TABLE_LOAD_CANCELLED_11018` | The reading of a timeline was stopped before its end (another one was opened, the window closed) |
| E11019 | `ERR_TABLE_MEMORY_11019` | The timelines would take more memory than is free: they are not read (`ALLYMACB_UI_MEMORY_CHECK=off` reads them whatever the memory) |
| E12001 | `ERR_FILTER_UNKNOWN_COLUMN_12001` | `--ui-filter` names a column the timeline does not have |
| E12002 | `ERR_FILTER_UNTERMINATED_QUOTE_12002` | A quote of the filter is opened and never closed |
| E12003 | `ERR_FILTER_BAD_NUMBER_12003` | A comparison (`size>`, `hunt_score>=`) with something that is not a number |
| E12004 | `ERR_FILTER_EMPTY_VALUE_12004` | A column with nothing after its `:` or `=` |
| E12005 | `ERR_FILTER_BAD_OPERATOR_12005` | `>` or `<` on a column that is not a number (only `size` and `hunt_score` are) |
| E12006 | `ERR_FILTER_BAD_TIME_12006` | `--ui-from` or `--ui-to` is not a UTC time |
| E12007 | `ERR_FILTER_TIME_ORDER_12007` | `--ui-from` is later than `--ui-to` |
| E12008 | `ERR_FILTER_BAD_EVENT_12008` | `--ui-event` (or a line of `--ui-events-file`) names no row: every field empty, or a time that is not one |
| E12009 | `ERR_FILTER_EVENTS_FILE_12009` | The file of `--ui-events-file` cannot be read |
| E12010 | `ERR_FILTER_BAD_MACB_12010` | `macb:` with a letter that is not m, a, c or b |
| E12011 | `ERR_FILTER_BAD_HUNT_12011` | `hunt=` with a word that is not a state of the hunt |
| E12012 | `ERR_FILTER_BAD_VERDICT_12012` | `verdict=` with a word that is not a verdict |
| E12013 | `ERR_FILTER_BAD_DELETED_12013` | `deleted=` with a word that is not yes, no or a way of being deleted |
| E12014 | `ERR_FILTER_TOO_LONG_12014` | A filter of more than 64 terms or 4096 characters |
| E12015 | `ERR_FILTER_TIME_COLUMN_12015` | `time_created` in `--ui-filter`: a time range goes in `--ui-from` and `--ui-to` |
| E13001 | `ERR_MARKS_BAD_VERDICT_13001` | `--mark` with a word that is not confirmed, suspicious, benign or none |
| E13002 | `ERR_MARKS_NOTE_TOO_LONG_13002` | A note of more than 4000 characters |
| E13003 | `ERR_MARKS_NOTE_LINE_BREAK_13003` | A note given with `--note` has a line break: a note is one line of the CSV |
| E13004 | `ERR_MARKS_FILE_CHANGED_13004` | The row to mark is not where it was when the timeline was read: another program wrote the file. Nothing is written |
| E13005 | `ERR_MARKS_SAVE_FAILED_13005` | The marks could not be written (disk full, the file locked); the timeline is as it was |
| E13006 | `ERR_MARKS_READ_ONLY_13006` | The timeline or its folder cannot be written to; the marks stay in the window |
| E13007 | `ERR_MARKS_NO_FILTER_13007` | `--mark` or `--note` with no filter: marking every row needs `--mark-all` |
| E13008 | `ERR_MARKS_NO_ROWS_13008` | No row passes the filters: nothing was marked |
| E13009 | `ERR_MARKS_TOO_MANY_13009` | More rows pass the filters than `--mark-limit` allows in one go |
| E13010 | `ERR_MARKS_NOTHING_ASKED_13010` | `--mark-all` or `--mark-limit` without `--mark` or `--note` |
| E14001 | `ERR_AGENT_NOT_FOUND_14001` | agentc00pr is not where `AGENTC00PR_EXE` says, nor next to allymacb, nor on the PATH |
| E14002 | `ERR_AGENT_START_FAILED_14002` | agentc00pr was found and could not be started |
| E14003 | `ERR_AGENT_REFUSED_14003` | agentc00pr did not take the timeline; its own last line says why |
| E14004 | `ERR_AGENT_CASE_OPEN_ELSEWHERE_14004` | The case is open in a window of agentc00pr, which is the one that saves it |
| E14005 | `ERR_AGENT_TIMELINE_MISSING_14005` | A timeline to take to agentc00pr does not exist |
| E14006 | `ERR_AGENT_CASE_NAME_14006` | A new case needs a name and the folder gives none (`--agentc00pr-name`) |
| E14007 | `ERR_AGENT_TOO_MANY_ROWS_14007` | More than 2000 rows handed to agentc00pr at once |
| E14008 | `ERR_AGENT_EVENTS_WRITE_14008` | The file that names the rows to agentc00pr could not be written in the temporary folder |
| E14009 | `ERR_AGENT_CASES_FAILED_14009` | agentc00pr could not list its cases |
| E14010 | `ERR_AGENT_FOLDER_IS_FILE_14010` | `--to-agentc00pr` names a file: a case is a folder |
| E14011 | `ERR_AGENT_NO_ROWS_14011` | None of the rows named by agentc00pr (`--ui-event`) is in the timelines opened |
| E15001 | `ERR_WINDOW_NOT_BUILT_15001` | This allymacb was built without the window (`--no-default-features`) |
| E15002 | `ERR_WINDOW_PICTURE_NEEDS_SHOT_15002` | `--ui-renderer picture` opens no window: it needs `--ui-shot` |
| E15003 | `ERR_WINDOW_SHOT_WRITE_15003` | The picture of `--ui-shot` could not be written |
| E15004 | `ERR_WINDOW_BAD_RENDERER_15004` | `--ui-renderer` is not glow, software or picture |
| E15005 | `ERR_WINDOW_OPEN_FAILED_15005` | Neither OpenGL nor the CPU renderer could open a window (no display) |
| E15006 | `ERR_WINDOW_BAD_VIEW_15006` | `--ui-view` is not timeline, hunt or folders |
| E15007 | `ERR_WINDOW_BAD_SHOT_SIZE_15007` | `--ui-shot-size` is not WIDTHxHEIGHT between 800x500 and 7680x4320, or `--ui-shot-scale` is not between 1 and 3 |
| E15008 | `ERR_WINDOW_SHOT_TIMEOUT_15008` | The picture was not taken in fifteen minutes: what was opening did not end |
| E15009 | `ERR_WINDOW_BAD_COLUMNS_15009` | `--ui-columns` names a column the timeline does not have |
| E15010 | `ERR_WINDOW_OPTION_NEEDS_UI_15010` | An option of the window was given without `--ui` |
| E15011 | `ERR_WINDOW_ROW_NOT_FOUND_15011` | `--ui-row` names a row the timelines do not have |
| E15012 | `ERR_WINDOW_CONFLICT_15012` | `--ui` together with evidence to parse or with an option that works without the window |
| E15013 | `ERR_WINDOW_FELL_BACK_15013` | OpenGL could not open the window: the same command is started again drawn by the CPU (a warning: the window opens) |
| E15014 | `ERR_WINDOW_SLOW_FRAMES_15014` | Frames came slowly for a while: the effects were turned off so the window answers at once (a warning; `--ui-motion` keeps them on) |
| E15015 | `ERR_WINDOW_START_AGAIN_15015` | OpenGL could not open the window, and allymacb could not be started again drawn by the CPU (`--ui-renderer software` asks for the CPU from the start) |
| E16001 | `ERR_EXPORT_WRITE_16001` | A table (`--filter-out`, `--folders-out`, `--density-out`, `--findings-out`) could not be written |
| E16002 | `ERR_EXPORT_OVER_INPUT_16002` | An output names one of the timelines being read: it would be overwritten while read |
| E16003 | `ERR_EXPORT_BAD_BUCKET_16003` | `--density-bucket` is not a span of time (`auto`, `90s`, `15m`, `1h`, `1d`) |
| E16004 | `ERR_EXPORT_BAD_DEPTH_16004` | `--folders-depth` is not a number from 0 to 32 |
| E17001 | `ERR_STATE_CORRUPT_17001` | The file allymacb keeps of a timeline (`BASE.allymacb`, or the `case.agentc00pr` of its case) is there and is not a JSON object: it is left as it is and never written over |
| E17002 | `ERR_STATE_WRITE_17002` | That file could not be written (a folder without write permission, a full disk): what is remembered stays in the window until it closes |
| E17003 | `ERR_STATE_ADOPT_17003` | A file an older version left (the doubled name, a `NAME.agentc00pr`, a `NAME.hunt.csv`), next to the timeline or given with `--state-adopt`, could not be taken into the one file (it is not there, does not read, or did not read back the same): it is left where it is |
| E17004 | `ERR_STATE_BUSY_17004` | Another program held that file for more than 5 seconds: the change is written at the next one, or when the window closes |
| E17005 | `ERR_STATE_PART_17005` | `--state-part` names a part that is not kept of the timeline |
| E17006 | `ERR_STATE_STALE_17006` | The hunt table kept, or one given with `--state-adopt`, was worked out from another content of the timeline than the one read now: it is not used (a warning) |
| E17007 | `ERR_STATE_OTHER_17007` | The file under the name this timeline would use is the one of another timeline: nothing is written to it |
| E17008 | `ERR_STATE_TABLE_17008` | The hunt table kept cannot be read back (cut, or packed in a way this allymacb does not know): it is not used (a warning) |
| E17009 | `ERR_STATE_NO_LOCK_17009` | The folder gives no file locks (a network share): what is kept is written and read back to check it, but two programs saving in the same instant could lose a change (a warning) |
| E17010 | `ERR_STATE_OPTIONS_17010` | An option of `--state` given without what it goes with or with something it cannot go with, or `--state-out` naming a file that exists |
| E17011 | `ERR_STATE_FILTER_NAME_17011` | The name of a saved filter is empty, longer than 80 characters or has a line break, or `--rename-filter` gives the name of another saved filter |
| E17012 | `ERR_STATE_FILTER_NOT_FOUND_17012` | No filter is saved under that name for the timeline |
| E17013 | `ERR_STATE_FILTER_EMPTY_17013` | `--save-filter` with no filter to save: give `--ui-filter`, `--ui-from` or `--ui-to` with it |
| E17014 | `ERR_STATE_UNREAD_17014` | One part of what is kept of a timeline is not of the kind this allymacb reads (a value of another type, a word a later allymacb added): that part alone is not used, it is left in the file and written back as found with every writing, and the rest is used (a warning) |
| E17015 | `ERR_STATE_ADOPT_KEPT_17015` | `--state-adopt`: the timeline already has that part kept, and a part that is kept is never written over: the file given is left as it is (not a failure) |
| E17016 | `ERR_STATE_ADOPT_EMPTY_17016` | `--state-adopt`: the file given has nothing to take (no bytes, a table with no line, no key besides the ones that name its timeline) (not a failure) |
| E17017 | `ERR_STATE_ADOPT_NOT_MINE_17017` | `--state-adopt`: the file given is not one allymacb keeps things in (another tool's file, the file of a whole case, a `NAME.hunt.csv` that is not a hunt table): it is left as it is (not a failure) |
| E17018 | `ERR_STATE_ADOPT_DOCUMENT_17018` | `--state-adopt`: the file given is a document for people, which allymacb never reads back: where it goes is for whoever copies the timeline to decide (not a failure) |
