# The window

`allymacb --ui` opens a window on timelines allymacb wrote before. It reads no evidence: write the timeline first, then open it.

```
allymacb -f disk.E01 --investigation-from 2026-11-01 -o timeline.csv --hunt-out timeline.hunt.csv
allymacb --ui --ui-timeline timeline.csv
```

A filesystem timeline is millions of rows, and the answer is a few hundred of them in a few minutes of activity. The window is built to get there: a strip of rows over time to see the bursts and drag a time range on them, a table of the 19 columns with fast filters, the records the hunt flagged one a line, and the activity of each folder in the range chosen. Your verdict and note on a row are written into the CSV itself, in its `verdict` and `notes` columns, so the next tool that reads the timeline (agentc00pr, a spreadsheet, `grep`) sees them.

Everything the window does can be done from the command line with no window: see [The same from the command line](#the-same-from-the-command-line).

Contents: [Opening](#opening) · [The strip](#the-strip-rows-over-time) · [Timeline](#timeline) · [Filters](#filters) · [Detail, verdict and note](#detail-verdict-and-note) · [Hunt](#hunt) · [Folders](#folders) · [Keys](#keys) · [agentc00pr](#agentc00pr) · [Options](#options) · [The same from the command line](#the-same-from-the-command-line) · [Pictures and hosts with no screen](#pictures-and-hosts-with-no-screen) · [Large timelines](#large-timelines) · [When something fails](#when-something-fails)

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
- Click a finding for its detail at the right; with the hunt's own table (`--ui-hunt`, or `<name>.hunt.csv` beside the timeline) it also carries its rank, p, q, signature and evidence there.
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

## Options

Window options need `--ui`. The ones marked *both* also narrow the tables written with no window.

| Option | What |
|---|---|
| `--ui` | Open the window. Cannot go with `-f`, `-d`, `-u`, `-o` or any option that reads evidence. |
| `--ui-timeline <CSV>` | A timeline to open; repeat for several. *both* |
| `--ui-hunt <CSV>` | The hunt's own table (`--hunt-out`): rank, p, q and signature of each finding. Without it, `<name>.hunt.csv` beside the first timeline is read when it is there. *both* |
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
| `--ui-renderer <NAME>` | `glow` (OpenGL), `software` (the CPU) or `picture` (no window). Chosen by itself when not given. |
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

With a screen, the window is drawn with OpenGL; where OpenGL cannot open one (a VM without a GPU, some remote desktops) the CPU draws it instead, and the status line says which. `--ui-renderer software` asks for the CPU.

## Large timelines

- A timeline is read once into memory: about 110 bytes a row plus its path. Ten million rows take around two gigabytes.
- Reading, filtering, the strip and the folders run on other threads. A frame draws the rows in sight and goes over no others.
- A filter typed is asked for when the typing stops. A change of time range is instant: the rows are in time order, so a range is two searches.
- One table holds 4,294,967,294 rows at most; `--ui-max-rows` sets a lower limit.

## When something fails

Every failure says what happened with a code (`[ERR_…]`), in a line across the window or on standard error, and where there is one, the way out as a button: **Read it again** when another program wrote the timeline, **Save again** when a write of marks failed (the marks are kept in the window meanwhile and the status line counts them as not saved).

The codes of the window and of the tables are E11001 to E16004, listed with their meaning in [output.md](output.md#error-codes).

A build without the window (`cargo build --no-default-features`) keeps every command-line option of this page; `--ui` says `ERR_WINDOW_NOT_BUILT_15001`.
