# The window

`allymacb --ui` opens a window on timelines allymacb wrote before. It reads no evidence: write the timeline first, then open it.

```
allymacb -f disk.E01 --investigation-from 2026-11-01 -o timeline.csv
allymacb --ui --ui-timeline timeline.csv
```

A filesystem timeline is millions of rows, and the answer is a few hundred of them in a few minutes of activity. The window is built to get there: a strip of rows over time to see the bursts and drag a time range on them, a table of the 19 columns with fast filters, the records the hunt flagged one a line, and the activity of each folder in the range chosen. Your verdict and note on a row are written into the CSV itself, in its `verdict` and `notes` columns, so the next tool that reads the timeline (agentc00pr, a spreadsheet, `grep`) sees them.

Everything the window does can be done from the command line with no window: see [The same from the command line](#the-same-from-the-command-line).

Contents: [Opening](#opening) · [The strip](#the-strip-rows-over-time) · [Timeline](#timeline) · [Filters](#filters) · [Detail, verdict and note](#detail-verdict-and-note) · [Hunt](#hunt) · [Folders](#folders) · [Keys](#keys) · [agentc00pr](#agentc00pr) · [What is remembered](#what-is-remembered) · [Saved filters](#saved-filters) · [Options](#options) · [The same from the command line](#the-same-from-the-command-line) · [Pictures and hosts with no screen](#pictures-and-hosts-with-no-screen) · [How the window is drawn](#how-the-window-is-drawn) · [Large timelines](#large-timelines) · [When something fails](#when-something-fails)

## Opening

| How | What |
|---|---|
| `allymacb --ui` | The window with no timeline: it says how to open one. |
| `allymacb --ui --ui-timeline a.csv` | One timeline. |
| `allymacb --ui --ui-timeline a.csv --ui-timeline b.csv` | Several: one table, in time order, each row knowing its file. |
| The **Open...** button | A file dialog; several files can be chosen. |
| A CSV dropped on the window | Opens in the place of what was open. |

A timeline is read on its own thread with a progress bar; the window stays free. Only a CSV with allymacb's 19 columns is opened: the timeline of another tool, a `--hunt-out` table given where a timeline goes, a binary file, each is refused with its own error code.

The status line at the bottom says what is open, how many rows are shown out of how many, the filters in force (hover it: the same rows as a command line), how many rows are picked and whether your marks are saved.

## The strip: rows over time

Above every view. Each bar is the rows that pass the filters in a slice of time; its height goes by the square root of the count, so a quiet hour is still seen beside a burst. The part of a bar in pink is rows the hunt flagged.

- **Drag** over it: the time range becomes what was dragged over. The From and to boxes say it.
- **Double click**: the range is taken off.
- **usual span** (the default) draws where nearly all the rows lie: a timeline has a few times far from the rest (1601, 1970, a clock set wrong), and they would squeeze everything else into one bar. Those rows (one in 200 at each end, in timelines of 400 rows or more) are counted at the sides: `◀ 285 earlier`, `267 later ▶`.
- **whole span** draws from the first row to the last.
- **zoom to the range** makes the strip span the range chosen, to drag a narrower one inside it.
- The white line is the row in the detail. Rows whose time could not be read are counted under the strip and never drawn.

## Timeline

Every row, in time order, oldest first. A click on the `time_created` header turns the order.

- The columns are the columns of the CSV, in its order and under its names. The table opens with `time_created, host, action, type, source, size, deleted, file_name, hunt, hunt_score, verdict, notes`; **Columns** chooses among the 19. A column with nothing in any row of this timeline (`host` when the evidence named none, `action` outside the change journal) is left out until asked for.
- **The columns fit the table.** When the window is too narrow for all of them (1280 points wide with the detail open leaves the table about 880), the columns first get narrower, down to the width where each can still be read, and then the ones that say least leave the table: `source` first, then `action`, `hunt_score`, `deleted`, `host`, `notes`, `size`. `time_created`, `file_name`, `type`, `hunt` and `verdict` never leave, and `file_name` keeps at least 320 points. The button says how many gave way (`Columns −3`) and its menu names them; they come back when there is room (a wider window, the detail closed). Nothing is lost: the detail shows every field of the row. **Fit them to the window** in that menu, unticked, keeps every column at its width and lets the table move sideways instead.
- Drag the right edge of a column name to size it; a column sized by hand keeps that width and does not give way. Double click the edge for its usual width. Right click a column name: move it left or right, its usual width, take it out. **The usual** in the Columns menu puts back the usual columns, order and widths.
- `type` shows the four letters each in its colour: **m** modified (green), **a** accessed (blue), **c** changed (amber), **b** born (coral).
- `file_name` shows the folder faintly and the name plainly; what allymacb adds after a path (`($FILE_NAME)`, a stream, `(carved @0x…)`) follows faintly.
- A row the hunt flagged has a bar at its left and a tint: pink for `significant`, yellow for `candidate`.
- The day is said once: a row of the same day as the row above shows it faintly.
- Only the rows in sight are drawn. The wheel, the bar at the right, PgUp/PgDn, Home and End move.

Click a row to pick it. Shift + click picks up to it, Ctrl (or Cmd) + click adds or removes one. Right click: copy the path or the row as the CSV has it, keep or leave out its folder, every row of the same file (same `meta`), a minute, an hour or the day around it, open agentc00pr on it, mark it.

When no row passes the filters, the table says which filters leave none.

## Filters

All of them are asked together (AND).

**The filter box** (key `/`). The text is the same `--ui-filter` takes.

| Typed | Keeps the rows |
|---|---|
| `temp` | whose path contains `temp`, any case |
| `"program files"` | whose path contains the words with their space |
| `host:srv` | whose `host` contains `srv` |
| `source=usn` | whose `source` is exactly `usn` |
| `source!=usn`, `-source=usn` | whose `source` is not |
| `-path:windows` | whose path does not contain `windows` |
| `action:create\|delete` | with either |
| `size>1m`, `size<=512`, `size=0` | by size in bytes (`k`, `m`, `g`) |
| `hunt_score>=50` | by score, 0 to 100 |
| `macb:b`, `macb:mb` | born; modified or born |
| `type=m.c.` | whose `type` is written exactly so |
| `hunt=flagged`, `hunt=significant`, `hunt=candidate`, `hunt=habitual`, `hunt=baseline`, `hunt=not_evaluated`, `hunt=none` | by what the hunt said |
| `deleted=yes`, `deleted=no`, `deleted=unallocated`, `deleted=dtime`, `deleted=usn` | of deleted files, or not |
| `verdict=marked`, `verdict=unmarked`, `verdict=confirmed`, `verdict=suspicious`, `verdict=benign` | by your verdict |
| `note:proxy` | whose note contains `proxy` |
| `meta=9026`, `evidence:E01`, `volume=C:`, `uid=0`, `mode:rwx` | any of the 19 columns, by name |
| `why:"rule b_after_c"` | whose `hunt_why` contains the text |

Columns are the 19 of the CSV; `path`, `name` and `file` are `file_name`, `macb` is `type`, `score` is `hunt_score`, `why` is `hunt_why`, `note` is `notes`, `vol` is `volume`. `=none` asks for an empty cell. A filter that cannot be read says why in red, with its code, and the rows stay as they were.

**The fast filters**, beside the box: the letters **M A C B** (rows with any of the letters lit), **Host**, **Action**, **Source** (the values the timeline has, with their counts), **Deleted** (any, only deleted, not deleted), **Hunt** (flagged, significant, candidate), **Verdict** (marked, not marked, each verdict).

**The time range**: the From and to boxes (a day, or a day and an hour, UTC; the end is included, and a day alone ends at its last second), or a drag over the strip. Rows with no readable time are outside any range.

**Clear every filter** takes them all off.

## Detail, verdict and note

The row picked is shown in full at the right: the path, the moment to the last digit the timeline has, what each letter of `type` means, why the file is deleted, what the hunt said and each of its reasons on its own line, and the rest of the 19 columns. Click a value to copy it.

The detail stays on its row. A filter that leaves the row out does not move the detail to another row: it says "not among the rows shown" and waits until another row is picked. A key pressed then marks nothing, so a verdict never lands on a row that is not on the screen.

**Verdict**: the three buttons, or the keys `1` confirmed, `2` suspicious, `3` benign. The same again takes it off; `0` takes off whatever it has.

**Note**: one line, 4000 characters at most. It is written when the box is left, when another row is picked, when another timeline is opened or this one read again, and when the window closes. What is being typed is never dropped by a change of filter, of time range or of view.

**Several rows picked**: the verdict goes on every one of them, and a note typed in the box for all of them is written on each with its button. When all of them already have the verdict, the key takes it off; when only some do, it gives it to the rest.

Marks are written into the timeline through a temporary file beside it that then takes its place: the timeline is never half written. Every other byte of every row stays as it was. Before a mark is written the row is checked to be the row that was read; if another program rewrote the file, nothing is written and the window says so.

## Hunt

The records the hunt flagged (`hunt` is `significant` or `candidate`), one line a record, the strongest first: rank, how rare it is, the path, why it is unusual, when, and how many of its rows are flagged. A row of the timeline is one timestamp; a finding is one file with all of them.

- **all / significant / candidate** and the **rules** that fired narrow the list.
- Click a finding for its detail at the right; with the hunt's own table (kept with the timeline by the run that wrote it, or given with `--ui-hunt`) it also carries its rank, p, q, signature and evidence there.
- **Enter**, a double click, or **Show its rows in the timeline** goes to the Timeline with the filter set to that record (`meta=… volume=… host=…`): every row of the file, flagged or not.

A timeline written without `--investigation-from` has no findings: the view says how to write one with them. [hunt.md](hunt.md) says what the hunt measures.

## Folders

The rows shown, summed by the folder their file is in: rows, how many of each letter, of deleted files, flagged, and the first and last time. It answers where the activity of the range chosen is: drag ten minutes on the strip and the folders of those ten minutes are listed.

- **summed at** each folder, or 1 to 4 folders under the root (`C:\Users\alice` is depth 2).
- **most** rows, flagged, deleted, born, or touched last, first.
- **Enter** or a double click goes to the Timeline with `path:"<folder>\"` added to the filter.

## Keys

No key is taken while a text is being typed (the filter, a note, a dialog), nor with Ctrl, Cmd or Alt held: Ctrl+1 is not a verdict.

| Key | What |
|---|---|
| `↓` `J` | The row below (in Hunt and Folders, the line below) |
| `↑` `K` | The row above |
| Shift + `↓` `↑` | Pick the rows from the one picked to the one moved to |
| `PgDn` `PgUp` | A screen of rows down, up |
| `Home` `End` | The first row shown, the last |
| `Enter` `Space` | Open or close the detail of the row (in Hunt and Folders: show its rows) |
| `1` | Verdict: confirmed (again takes it off) |
| `2` | Verdict: suspicious |
| `3` | Verdict: benign |
| `0` | Take the verdict off |
| `N` | The next row the hunt flagged; Shift + `N` the one before |
| `/` | Type in the filter |
| `T` `H` `F` | The views: Timeline, Hunt, Folders |
| `?` | This list |
| `Esc` | Close a dialog; leave a text; let go of the rows picked |
| Click | Pick a row. Shift + click: up to it. Ctrl or Cmd + click: it too |
| Right click | What can be done with the row: copy, narrow, mark, agentc00pr |

Esc closes a dialog before it does anything else: with a dialog open, the first Esc closes it and the rows picked stay picked.

## agentc00pr

agentc00pr is the case workbench of the family: the same evidence through every tool, one timeline of them all.

**From here to agentc00pr.** The **agentc00pr** button takes the timeline into a case and opens agentc00pr on it; with rows picked, agentc00pr opens on those rows alone (2000 at most). When this window was opened from agentc00pr, the case is the one it came from; otherwise a dialog lists the cases agentc00pr has, or makes a new one. agentc00pr is found through the variable `AGENTC00PR_EXE`, beside allymacb, or on the `PATH`. With no window: `--to-agentc00pr`.

**From agentc00pr to here.** agentc00pr opens this window on the rows picked there with `--ui --ui-timeline <CSV> --ui-events-file <FILE>`. Each line of the file names one row the way agentc00pr shows it:

```
TIME,UID,VOLUME,HOST,ACTION,FILE_NAME
2026-11-03 09:14:31.482113,0,C:,WS01,,C:\Users\alice\AppData\Local\Temp\a.exe
```

CSV quoting; an empty field asks nothing; the time is compared to the digits given (a time to the second names every row of that second). The rows named are the only ones shown, with a chip above the table to see all the rest. If none of them is in the timeline opened, the window says so (`ERR_AGENT_NO_ROWS_14011`) instead of showing an empty table.

## What is remembered

The window opens a timeline as it was left: the view, the text of the filter box and the fast filters, the time range and the span of the strip, the order, the columns (which, in what order, how wide), whether the detail is open and how wide, the row picked, the saved filters, and the case of agentc00pr the timeline was taken to. Each is written a moment after it changes, on a thread of its own: the window never waits for the disk.

**Where.** One file, and which one depends on where the timeline is:

| The timeline is | What allymacb keeps of it is in |
|---|---|
| in no case of agentc00pr (no folder above it holds a `case.json`) | `BASE.allymacb` next to it: `WS01.csv` → `WS01.allymacb` |
| inside a case (a folder above it holds `case.json`; the nearest one counts) | the `case.agentc00pr` of that case, under `timelines` → the path of the timeline from the case → `allymacb`. Nothing is written next to the timeline. |

`allymacb --state WS01.csv` says which of the two, why, and what is in it:

```
$ allymacb --state WS01.csv
Kept in: WS01.allymacb (the timeline is in no agentc00pr case: no folder above it holds a case.json; allymacb's own file, next to the timeline)
  filters        2 saved filter(s): births in temp, the night
  hunt           the hunt's own table: 1204 record(s) measured (41870 bytes packed)
  timeline       the timeline it is of: WS01.csv
  window         how the window was left: view hunt, filter `path:temp`, 12 column(s), the detail open
Size: 43512 bytes in WS01.allymacb
```

- **The file is made only when there is something to remember.** A timeline opened and closed with nothing changed leaves no file. A window brought back to how a new one opens (no filter, the usual columns) takes its part out of the file.
- **What the command line gives wins.** `--ui-filter`, `--ui-from`, `--ui-to`, `--ui-view`, `--ui-columns`, `--ui-newest-first`, `--ui-row`, `--folders-depth` and rows named by agentc00pr (`--ui-event`) each take the place of the remembered one; the rest is put back. `--ui-fresh` puts nothing back.
- **The file is JSON**, written whole through a temporary file that takes its place, with a lock on it while it is read and written, so two programs (two windows, a window and a command line, allymacb and agentc00pr) do not lose each other's changes. Keys allymacb does not know, at any depth, are written back as they were found. Inside `case.agentc00pr` allymacb reads and writes only its own object of its own timeline; `case.json` is never written.
- **A part that does not read is set aside alone** (`ERR_STATE_UNREAD_17014`). The file is read part by part: `window.span`, `window.widths.size`, `window.quick.hunt`, `filters[2]`, `agentc00pr.case`. A part that is there and is not of the kind this allymacb reads (`"span": "decade"`, `"newest_first": "yes"`, a view or a column a later allymacb added, a saved filter whose `filter` is not text) is not used: the window takes the usual value for it, says once which parts (`--state` names them too), and every later writing puts each of them back exactly as it was found. Everything else is read and written as always, so a file a later allymacb wrote loses nothing by being opened with this one. A setting whose part does not read is not remembered until the part is repaired or taken out of the file; a saved filter that does not read is not listed and cannot be saved over, renamed or deleted.
- **A file that does not read is never written over** (`ERR_STATE_CORRUPT_17001`): the window says so, works, and remembers nothing until the file is repaired or removed. A folder that cannot be written is `ERR_STATE_WRITE_17002`; a file held by another program for more than 5 seconds is `ERR_STATE_BUSY_17004`; a network share that gives no file locks is said once (`ERR_STATE_NO_LOCK_17009`) and written without one.
- **Two timelines that would share a name**: `WS01.csv` and `WS01.allymacb.csv` both ask for `WS01.allymacb`. The file names its timeline in a `"timeline"` key; the second one takes `WS01.allymacb.allymacb`.
- **Pictures write nothing.** `--ui-shot` reads what is remembered and never changes it.

**The hunt's table.** A run with `--investigation-from` and `-o timeline.csv` keeps the hunt's own table (the one `--hunt-out` writes: rank, p, q, signature, evidence of each record tested) with the timeline, so the Hunt view and `--findings-out` have it without naming a second file: outside a case, packed inside `BASE.allymacb`; inside a case, in `cache/allymacb/<path of the timeline>.json` of the case, because megabytes do not belong in the file every tool reads. It is a table that can be worked out again: the same run produces it. It is kept together with the number of rows of the timeline and a hash of the columns it was worked out from (`time_created`, `meta`, `file_name`); when the timeline no longer matches, the table is not used and the window says so (`ERR_STATE_STALE_17006`). Verdicts and notes are not in that hash: marking rows does not make the table stale. `--hunt-out` still writes the CSV where asked. A `NAME.hunt.csv` an older version left beside the timeline is read as before; the first time the window opens that timeline it is copied into the one file, read back to check it, and then removed. The table cannot be worked out from the timeline alone: its rank, p, q, signature and evidence come from the evidence and the baseline of the run, and the 19 columns do not hold them. So when none is kept, or the one kept is stale, nothing is made in its place: the Hunt view and `--findings-out` list the records the rows say the hunt flagged (worked out from the rows, on the thread that reads the timeline, never the one that draws), without the figures only the table has, and a stale table stays where it is until a run over the evidence keeps another.

| To get | Command |
|---|---|
| Where it is kept, why, what it holds | `allymacb --state WS01.csv` |
| One part as JSON (`window`, `filters`, `agentc00pr`, `hunt`, any other key, or `all`) | `allymacb --state WS01.csv --state-part window` |
| The hunt's table as the CSV `--hunt-out` wrote | `allymacb --state WS01.csv --state-part hunt-table --state-out hunt.csv` |

| Take the files an older allymacb left, from any folder | `allymacb --state WS01.csv --state-adopt old/WS01.hunt.csv old/WS01.allymacb` (`--state-json` for a program) |

`--state-out` writes to a file and not to standard output; it does not write over a file that exists. `--state` reads only that file (and the cache of the table): the timeline is not loaded, so it answers at once on a timeline of any size.

### Files of an older allymacb, from another folder: `--state-adopt`

A timeline that is copied somewhere (agentc00pr copies it into a case as `processed/<host>/allymacb/NAME.allymacb.csv`) leaves behind what older versions of allymacb wrote next to the original. `--state <CSV> --state-adopt <FILE>...` takes those files into what is kept for the copy: its `BASE.allymacb`, or the `case.agentc00pr` of its case, with the hunt's table in `cache/allymacb/` of the case. The files can be in any folder and carry the name of another timeline. It is a copy: the files given are only read, never changed, moved or removed.

```
allymacb --state /cases/one/processed/SRV01/allymacb/SRV01.allymacb.csv \
         --state-adopt /results/SRV01.hunt.csv /results/SRV01.allymacb --state-json
```

What a file is is told by the end of its name and checked by its content:

| The file | Kind | What is done |
|---|---|---|
| `NAME.hunt.csv` | `hunt_table` | Goes under `hunt`, packed, when its header is the one of the table `--hunt-out` writes and it speaks of at least one record the rows of this timeline say the hunt flagged. The timeline is read for that check. |
| `NAME.allymacb` | `state` | Each key goes under the same key (`window`, `filters`, `hunt`, any other), but for `timeline` and `agentc00pr`, which name the other timeline and the case it was taken to. A `hunt` table in it is taken only when its row count and content mark are the ones of this timeline. The row picked (`window.row.file`) is named with this timeline's file. |
| a per-timeline `NAME.agentc00pr` | `agentc00pr_state` | The keys of its `allymacb` object, the same way. The objects of other tools in it are theirs. |
| a summary `--resident-report` wrote | `resident_report` | Nothing: it is a document for people. |
| anything else | `other` | Nothing: it is not allymacb's. |

Each file ends in one outcome:

| Outcome | Code | Meaning |
|---|---|---|
| `taken` | none | Written, and read back to check. |
| `kept_existing` | `ERR_STATE_ADOPT_KEPT_17015` | The timeline already has that key. A key that is kept is never written over. |
| `empty` | `ERR_STATE_ADOPT_EMPTY_17016` | No bytes, a table with no line, or no key to take. |
| `unreadable` | `ERR_STATE_ADOPT_17003` | Not there, not text, not JSON, or a table that does not unpack. The other files are still taken. |
| `stale` | `ERR_STATE_STALE_17006` | A hunt table of another timeline, or of another content of this one. |
| `not_mine` | `ERR_STATE_ADOPT_NOT_MINE_17017` | Not a file allymacb keeps things in: another tool's, the `case.agentc00pr` of a whole case, a `NAME.hunt.csv` with another header. |
| `document` | `ERR_STATE_ADOPT_DOCUMENT_17018` | A `--resident-report` summary: allymacb never reads it back, so where it goes is for whoever copies the timeline to decide. |
| `not_written` | the code of why (`ERR_STATE_WRITE_17002`, `ERR_STATE_CORRUPT_17001`, `ERR_STATE_BUSY_17004`, `ERR_STATE_OTHER_17007`) | What is kept for the timeline could not be written. |

The keys go in one writing under the lock of the file, where what is already there is decided, so other programs writing at the same moment lose nothing and no key is taken twice. When nothing is taken nothing is written: a second run leaves every file as it was, byte for byte, with the same `rev`. A file with a part this allymacb does not read is taken as found and the part is named (`unread`, `ERR_STATE_UNREAD_17014`).

The exit code is 0 when every file was taken or left for one of the reasons above, 2 when what is kept could not be written, 1 for a mistake in what was asked (the timeline is not there).

Without `--state-json` the result is lines for a person on standard output. With it, standard output holds one JSON object and nothing else (the lines go to standard error):

```json
{
  "allymacb_adopt": 1,
  "changed": true,
  "error": null,
  "files": [
    {
      "code": null,
      "detail": "read into /cases/one/cache/allymacb/processed/SRV01/allymacb/SRV01.allymacb.csv.json (the cache of the case, where its tables are kept) as `hunt` (it speaks of 2 of the 2 record(s) the hunt flagged in this timeline). The file is as it was",
      "key": "hunt",
      "keys_kept": [],
      "keys_taken": [
        "hunt"
      ],
      "kind": "hunt_table",
      "outcome": "taken",
      "path": "/results/SRV01.hunt.csv",
      "unread": []
    },
    {
      "code": null,
      "detail": "read into /cases/one/case.agentc00pr (timeline \"processed/SRV01/allymacb/SRV01.allymacb.csv\") as `filters`; `hunt` already kept for the timeline, left as kept. The file is as it was",
      "key": null,
      "keys_kept": [
        "hunt"
      ],
      "keys_taken": [
        "filters"
      ],
      "kind": "state",
      "outcome": "taken",
      "path": "/results/SRV01.allymacb",
      "unread": []
    }
  ],
  "kept_in": "/cases/one/case.agentc00pr",
  "rev": 1,
  "slot": "processed/SRV01/allymacb/SRV01.allymacb.csv",
  "timeline": "/cases/one/processed/SRV01/allymacb/SRV01.allymacb.csv"
}
```

| Field | What |
|---|---|
| `allymacb_adopt` | The version of this object: 1. |
| `timeline` | The CSV, as a whole path. |
| `kept_in` | The file what is kept for the timeline is in. |
| `slot` | The key of the timeline in the file of a case; `null` outside a case. |
| `changed` | Whether anything was written: that file or, for a table of a timeline of a case, the cache of the case. |
| `rev` | The count of writings of the file of a case; 0 for `BASE.allymacb`, which keeps no count; `null` when the file is not there. |
| `error` | `null`, or why what is kept could not be written, with its code in front. |
| `files[]` | One object a file given, in the order given: `path` (as given), `kind`, `outcome`, `code` (`null` when taken), `key` (the key a file of one key goes under, `null` for a file of several), `keys_taken`, `keys_kept`, `unread` (the parts this allymacb does not read), `detail` (a sentence). |

The fields of an object are printed in alphabetical order, as above.

## Saved filters

A filter you come back to (the text of the filter box, the fast filters and the time range together) is saved under a name for its timeline, in the same file. **Saved** in the filter bar: *Save this filter as…* asks for a name; each saved filter is listed there with what it asks, and a click applies it in the place of the filters in force; *Rename…* and *Delete* are beside each one.

- A name is one line of up to 80 characters; capital letters do not tell two names apart (`Births` and `births` are the same filter). Saving under a name that exists writes over it.
- The fast filters are saved as text: `macb:b`, `host=WS01`, `deleted:no`. Applied, they are in the filter box, where they can be edited.
- A saved filter with nothing in it is refused (`ERR_STATE_FILTER_EMPTY_17013`): every row passing is not a filter.
- Up to 200 for a timeline.

| In the window | On the command line |
|---|---|
| Saved > Save this filter as… | `allymacb --state WS01.csv --save-filter "births in temp" --ui-filter "temp macb:b" --ui-from "2026-11-03 14:00"` |
| The Saved menu | `allymacb --state WS01.csv --list-filters` (one a line: name, filter, from, to, separated by tabs) |
| A click on a saved filter | `--use-filter "births in temp"` with `--ui` or with any table: `allymacb --ui-timeline WS01.csv --use-filter "births in temp" --filter-out births.csv` |
| Rename… | `allymacb --state WS01.csv --rename-filter "births in temp=temp, 3rd"` |
| Delete | `allymacb --state WS01.csv --delete-filter "temp, 3rd"` |

With `--use-filter`, more `--ui-filter` text narrows further, and a `--ui-from` or `--ui-to` given takes the place of the saved one. A name that is not saved is `ERR_STATE_FILTER_NOT_FOUND_17012`, and the message lists the names there are.

## Options

Window options need `--ui`. The ones marked *both* also narrow the tables written with no window.

| Option | What |
|---|---|
| `--ui` | Open the window. Cannot go with `-f`, `-d`, `-u`, `-o` or any option that reads evidence. |
| `--ui-timeline <CSV>` | A timeline to open; repeat for several. *both* |
| `--ui-hunt <CSV>` | The hunt's own table (`--hunt-out`): rank, p, q and signature of each finding. Without it, the table kept with the first timeline is read (see [What is remembered](#what-is-remembered)), or a `<name>.hunt.csv` an older version left beside it. *both* |
| `--ui-view <VIEW>` | `timeline` (default), `hunt` or `folders`. |
| `--ui-from <TIME>`, `--ui-to <TIME>` | The time range, UTC: `YYYY-MM-DD`, `YYYY-MM-DD HH:MM[:SS]` or RFC 3339. The end is included. *both* |
| `--ui-filter <FILTER>` | The text of the filter box; repeatable. *both* |
| `--ui-event <ROW>` | Only this row, as `TIME,UID,VOLUME,HOST,ACTION,FILE_NAME`; repeatable. *both* |
| `--ui-events-file <FILE>` | Rows as `--ui-event` takes them, one a line; empty lines and lines starting with `#` are skipped. *both* |
| `--ui-row <N>` | Open with the Nth row shown picked (from 1). |
| `--ui-columns <LIST>` | `default`, `all`, or names between commas. |
| `--ui-newest-first` | The newest row at the top. |
| `--ui-agentc00pr` | Open on the dialog that takes the timeline to agentc00pr. |
| `--ui-keys` | Open on the list of keys. |
| `--ui-renderer <NAME>` | `glow` (OpenGL), `software` (the CPU) or `picture` (no window). Chosen by itself when not given. The environment variable `ALLYMACB_UI_RENDERER` says the same when the option is not given. |
| `--ui-motion` | Keep the effects (the fade of a tip, the slide of a menu) when the CPU draws the window. See [How the window is drawn](#how-the-window-is-drawn). |
| `--ui-fresh` | Open as if the timeline had never been opened: nothing remembered is put back. What is remembered stays in its file until something is changed in the window. |
| `--use-filter <NAME>` | Narrow the rows with a filter saved under this name for the first timeline. *both* |
| `--ui-shot <PNG>` | Write a picture of the window once everything has opened, and close. |
| `--ui-shot-after <SECONDS>` | Wait before the picture (0.4). |
| `--ui-shot-scale <N>` | Pixels for each point, 1 to 3. |
| `--ui-shot-size <WxH>` | The size of the window in the picture, 800x500 to 7680x4320 (1500x940). |
| `--ui-max-rows <N>` | Refuse a table of more rows than this. *both* |
| `--folders-depth <N>` | The depth the Folders view opens at. *both* |

## The same from the command line

Each of these works on `--ui-timeline` with the same `--ui-from`, `--ui-to`, `--ui-filter` and `--ui-event`, and opens no window. `-` as the file writes to standard output; what was done is said on standard error (`-q` silences it).

| In the window | On the command line |
|---|---|
| The rows the filters leave | `--filter-out <CSV>`: those rows, byte for byte, under the 19-column header |
| The strip | `--density-out <CSV>` (`--density-bucket 10m`): `bucket_start_utc, bucket_seconds, rows, m, a, c, b, deleted, flagged` |
| Folders | `--folders-out <CSV>` (`--folders-depth 2`) |
| Hunt | `--findings-out <CSV>` (`--ui-hunt` for rank, p, q) |
| A verdict on the rows picked | `--mark confirmed\|suspicious\|benign\|none` on the rows the filters leave |
| A note | `--note "text"` (an empty text takes it off) |
| The agentc00pr button | `--to-agentc00pr <FOLDER>` (`--agentc00pr-name <NAME>` for a new case) |
| A saved filter | `--use-filter <NAME>`; `--state <CSV>` with `--save-filter`, `--list-filters`, `--rename-filter`, `--delete-filter` ([Saved filters](#saved-filters)) |
| What is remembered of the timeline | `--state <CSV>`, `--state-part <NAME>`, `--state-out <FILE>` ([What is remembered](#what-is-remembered)) |
| (no window does this: it is for a timeline copied somewhere) | `--state <CSV> --state-adopt <FILE>...`, `--state-json` ([Files of an older allymacb](#files-of-an-older-allymacb-from-another-folder---state-adopt)) |

```
# the births of the afternoon in Temp, as a CSV
allymacb --ui-timeline t.csv --ui-from "2026-11-03 14:00" --ui-to "2026-11-03 18:00" --ui-filter "temp macb:b" --filter-out births.csv

# what the hunt flagged, marked suspicious with a note
allymacb --ui-timeline t.csv --ui-filter "hunt=significant" --mark suspicious --note "to review"

# where the activity of that hour is
allymacb --ui-timeline t.csv --ui-from "2026-11-03 14:00" --ui-to "2026-11-03 14:59" --folders-out - --folders-depth 3

# into a case of agentc00pr
allymacb --ui-timeline t.csv --to-agentc00pr cases/intrusion --agentc00pr-name intrusion
```

`--mark` and `--note` refuse to write on every row when no filter is given (`--mark-all` allows it) and on more than 100,000 rows at once (`--mark-limit`). An output that is one of the timelines being read is refused.

Exit codes of these runs: 0 done; 1 a mistake in what was asked (an option, a filter); 2 it could not be done (a file that is not there, a write that failed, agentc00pr refusing).

## Pictures and hosts with no screen

`--ui-renderer picture --ui-shot window.png` draws the window in memory with the CPU and writes the picture: no window is opened and no display is needed. It is how the pictures of this page and the tests of the window are made.

```
allymacb --ui --ui-timeline t.csv --ui-view hunt --ui-renderer picture --ui-shot hunt.png --ui-shot-size 1920x1080 --ui-shot-scale 2
```

## How the window is drawn

**OpenGL, or the CPU.** With a screen, the window is drawn with OpenGL. Where there is no graphics card to speak of (a VM without a GPU, a remote desktop session), allymacb draws with the CPU from the start. Where OpenGL was tried and could not open the window, allymacb says so in one line (`ERR_WINDOW_FELL_BACK_15013`), starts the same command again with `ALLYMACB_UI_RENDERER=software` in its environment, waits for it, and ends with its exit code; the command started again does not try a third time. The status line says which of the two draws. `--ui-renderer software` asks for the CPU, `--ui-renderer glow` for OpenGL and nothing else.

**A window left alone draws nothing.** A frame is drawn when something changes: a key, the mouse, rows arriving. With a timeline open and nothing under way, the window asks for no frame at all and uses no processor. While something is under way (a timeline being read, a filter narrowing the rows, marks being written) it draws ten times a second to show the progress; behind another window, twice a second. A window that does not have the focus does not look at the files either: whether another program wrote the timeline is checked when the window is used, not on a timer.

**Effects.** With OpenGL the small effects (a tip fading in, a menu sliding open, a scroll that eases) are on. Drawn by the CPU they are off: each step of an effect is a whole frame worked out by the processor, and a click should be answered by one frame, not by ten. `--ui-motion` keeps them on. Whatever draws, when 24 frames in a row each take more than 80 ms the effects are turned off, once, and a line across the window says so (`ERR_WINDOW_SLOW_FRAMES_15014`, a warning); with `--ui-motion` they stay on.

**The cost of a frame does not depend on the size of the timeline**: only the rows in sight are drawn (about 40), and no frame goes over the others.

**Threads.** Reading and filtering use the processors of the machine less one, which is left to the window so it answers while a timeline of millions of rows is read. `--threads N` asks for a number.

## Large timelines

- A timeline is read once into memory: about 110 bytes a row plus its path. Ten million rows take around two gigabytes.
- **The memory is checked before a large timeline is read.** When the files add up to 64 MB or more, allymacb asks the system how much memory is free and refuses to start when the timelines would need more (1.5 bytes of memory for each byte of CSV): `ERR_TABLE_MEMORY_11019`, with the three figures (`the timelines are 9.3 GB and would take about 14.0 GB of memory; 6.1 GB are free`). Nothing is read, so the machine does not start to swap. Narrow the timeline first (`--filter-out` with a time range writes a smaller one) or close what holds the memory. `ALLYMACB_UI_MEMORY_CHECK=off` in the environment reads whatever the memory; a size (`ALLYMACB_UI_MEMORY_CHECK=8g`) is taken as the free memory in the place of what the system says.
- Reading, filtering, the strip and the folders run on other threads. A frame draws the rows in sight and goes over no others.
- A filter typed is asked for when the typing stops. A change of time range is instant: the rows are in time order, so a range is two searches.
- One table holds 4,294,967,294 rows at most; `--ui-max-rows` sets a lower limit.

## When something fails

Every failure says what happened with a code (`[ERR_…]`), in a line across the window or on standard error, and where there is one, the way out as a button: **Read it again** when another program wrote the timeline, **Save again** when a write of marks failed (the marks are kept in the window meanwhile and the status line counts them as not saved).

The codes of the window, of the tables and of what is remembered are E11001 to E17018, listed with their meaning in [output.md](output.md#error-codes).

A build without the window (`cargo build --no-default-features`) keeps every command-line option of this page; `--ui` says `ERR_WINDOW_NOT_BUILT_15001`.
