//! What allymacb does with a timeline it wrote before, as the command line asks for it:
//! the window (`--ui`), the tables of a timeline with no window (`--filter-out`, `--mark`
//! and the rest) and the hand-over to agentc00pr (`--to-agentc00pr`). None of them reads
//! evidence. What was asked is checked whole before anything is opened or written.

use std::path::PathBuf;

use crate::cli::Cli;
use crate::error::{AllyError, ErrorCode, Result};
use crate::sheet::ops::Ask;

/// What a command line asks for.
#[derive(Debug)]
pub enum Plan {
    /// Evidence to read and a timeline to write: what allymacb always did.
    Evidence,
    /// The window.
    Window(Box<WindowAsk>),
    /// Tables of a timeline, with no window.
    Tables(Box<Ask>),
    /// The timelines, to a case of agentc00pr.
    Agent { folder: PathBuf, name: Option<String>, timelines: Vec<PathBuf> },
    /// What is remembered of a timeline: said, written out, or its saved filters changed.
    State(Box<StateAsk>),
}

/// What was asked of what is remembered of a timeline (`--state`).
#[derive(Debug, Default, Clone)]
pub struct StateAsk {
    pub timeline: PathBuf,
    pub part: Option<String>,
    pub out: Option<PathBuf>,
    pub list_filters: bool,
    pub save_filter: Option<String>,
    pub rename_filter: Option<String>,
    pub delete_filter: Option<String>,
    pub add: Option<String>,
    pub adopt: Vec<PathBuf>,
    pub json: bool,
    pub from: Option<String>,
    pub to: Option<String>,
    pub filters: Vec<String>,
}

/// The options of the window, as given.
#[derive(Debug, Default, Clone)]
pub struct WindowAsk {
    pub timelines: Vec<PathBuf>,
    pub hunt: Option<PathBuf>,
    pub view: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub filters: Vec<String>,
    pub events: Vec<String>,
    pub events_file: Option<PathBuf>,
    pub row: Option<u64>,
    pub columns: Option<String>,
    pub newest_first: bool,
    pub folders_depth: Option<String>,
    pub agent: bool,
    pub keys: bool,
    pub max_rows: Option<u64>,
    pub renderer: Option<String>,
    pub shot: Option<PathBuf>,
    pub shot_after: Option<f64>,
    pub shot_scale: Option<f32>,
    pub shot_size: Option<String>,
    pub motion: bool,
    pub fresh: bool,
    pub use_filter: Option<String>,
}

/// The options given that only the window takes.
fn window_only(cli: &Cli) -> Vec<&'static str> {
    let mut given = Vec::new();
    let mut add = |on: bool, name: &'static str| {
        if on {
            given.push(name);
        }
    };
    add(cli.ui_view.is_some(), "--ui-view");
    add(cli.ui_row.is_some(), "--ui-row");
    add(cli.ui_columns.is_some(), "--ui-columns");
    add(cli.ui_newest_first, "--ui-newest-first");
    add(cli.ui_agentc00pr, "--ui-agentc00pr");
    add(cli.ui_keys, "--ui-keys");
    add(cli.ui_renderer.is_some(), "--ui-renderer");
    add(cli.ui_shot.is_some(), "--ui-shot");
    add(cli.ui_shot_after.is_some(), "--ui-shot-after");
    add(cli.ui_shot_scale.is_some(), "--ui-shot-scale");
    add(cli.ui_shot_size.is_some(), "--ui-shot-size");
    add(cli.ui_motion, "--ui-motion");
    add(cli.ui_fresh, "--ui-fresh");
    given
}

/// The options given that go with `--state`.
fn state_options(cli: &Cli) -> Vec<&'static str> {
    let mut given = Vec::new();
    let mut add = |on: bool, name: &'static str| {
        if on {
            given.push(name);
        }
    };
    add(cli.state_part.is_some(), "--state-part");
    add(cli.state_out.is_some(), "--state-out");
    add(cli.list_filters, "--list-filters");
    add(cli.save_filter.is_some(), "--save-filter");
    add(cli.rename_filter.is_some(), "--rename-filter");
    add(cli.delete_filter.is_some(), "--delete-filter");
    add(cli.state_add.is_some(), "--state-add");
    add(!cli.state_adopt.is_empty(), "--state-adopt");
    add(cli.state_json, "--state-json");
    given
}

/// The options given that ask for a table of a timeline, or go with one.
fn table_options(cli: &Cli) -> Vec<&'static str> {
    let mut given = Vec::new();
    let mut add = |on: bool, name: &'static str| {
        if on {
            given.push(name);
        }
    };
    add(cli.filter_out.is_some(), "--filter-out");
    add(cli.density_out.is_some(), "--density-out");
    add(cli.density_bucket.is_some(), "--density-bucket");
    add(cli.folders_out.is_some(), "--folders-out");
    add(cli.findings_out.is_some(), "--findings-out");
    add(cli.mark.is_some(), "--mark");
    add(cli.note.is_some(), "--note");
    add(cli.mark_all, "--mark-all");
    add(cli.mark_limit.is_some(), "--mark-limit");
    given
}

/// The options given that say which rows of a timeline: for the window and the tables.
fn row_options(cli: &Cli) -> Vec<&'static str> {
    let mut given = Vec::new();
    let mut add = |on: bool, name: &'static str| {
        if on {
            given.push(name);
        }
    };
    add(!cli.ui_timeline.is_empty(), "--ui-timeline");
    add(cli.ui_hunt.is_some(), "--ui-hunt");
    add(cli.ui_from.is_some(), "--ui-from");
    add(cli.ui_to.is_some(), "--ui-to");
    add(!cli.ui_filter.is_empty(), "--ui-filter");
    add(!cli.ui_event.is_empty(), "--ui-event");
    add(cli.ui_events_file.is_some(), "--ui-events-file");
    add(cli.ui_max_rows.is_some(), "--ui-max-rows");
    add(cli.folders_depth.is_some(), "--folders-depth");
    add(cli.use_filter.is_some(), "--use-filter");
    given
}

/// The options given that read evidence or say how a timeline is written.
fn evidence_options(cli: &Cli) -> Vec<&'static str> {
    let mut given = Vec::new();
    let mut add = |on: bool, name: &'static str| {
        if on {
            given.push(name);
        }
    };
    add(!cli.files.is_empty(), "-f");
    add(!cli.directories.is_empty(), "-d");
    add(cli.usn.is_some(), "-u");
    add(cli.output.is_some(), "-o");
    add(cli.resident.is_some(), "--resident");
    add(cli.resident_report.is_some(), "--resident-report");
    add(cli.carve, "--carve");
    add(cli.include_file_name, "-n");
    add(cli.investigation_from.is_some(), "--investigation-from");
    add(cli.hunt_out.is_some(), "--hunt-out");
    given
}

fn conflict(what: &str, with: &[&str], why: &str) -> AllyError {
    AllyError::window(ErrorCode::WindowConflict, format!("{what} cannot go with {}: {why}", with.join(", ")))
}

/// Reads what a command line asks for, and refuses what does not go together.
pub fn plan(cli: &Cli) -> Result<Plan> {
    let (window, tables, rows, evidence) = (window_only(cli), table_options(cli), row_options(cli), evidence_options(cli));
    let agent = cli.to_agentc00pr.is_some();
    let state = state_options(cli);
    let options = |why: String| AllyError::state(ErrorCode::StateOptions, why);
    if let Some(timeline) = &cli.state {
        let mut others: Vec<&str> = Vec::new();
        if cli.ui {
            others.push("--ui");
        }
        if agent {
            others.push("--to-agentc00pr");
        }
        others.extend(window.iter().chain(tables.iter()).chain(evidence.iter()).copied());
        // the filter options say what --save-filter saves; the rest ask for rows, and no row is read
        others.extend(rows.iter().copied().filter(|o| !(cli.save_filter.is_some() && ["--ui-filter", "--ui-from", "--ui-to"].contains(o))));
        if !others.is_empty() {
            return Err(options(format!("--state cannot go with {}: it says what is remembered of one timeline (--state <CSV>) and reads neither rows nor evidence{}", others.join(", "), if cli.save_filter.is_none() && others.iter().any(|o| o.starts_with("--ui-f") || *o == "--ui-to") { ". --ui-filter, --ui-from and --ui-to go with it only to say what --save-filter saves" } else { "" })));
        }
        let actions: Vec<&str> = state.iter().copied().filter(|o| *o != "--state-out" && *o != "--state-json").collect();
        if actions.len() > 1 {
            return Err(options(format!("{} were given together: one of them at a time", actions.join(", "))));
        }
        if cli.state_out.is_some() && cli.state_part.is_none() {
            return Err(options("--state-out says where --state-part is written: it needs --state-part <NAME>".to_string()));
        }
        if cli.state_json && cli.state_adopt.is_empty() {
            return Err(options("--state-json says how --state-adopt prints what it did: it needs --state-adopt <FILE>... (--state-part <NAME> already writes a part as JSON)".to_string()));
        }
        return Ok(Plan::State(Box::new(StateAsk {
            timeline: timeline.clone(),
            part: cli.state_part.clone(),
            out: cli.state_out.clone(),
            list_filters: cli.list_filters,
            save_filter: cli.save_filter.clone(),
            rename_filter: cli.rename_filter.clone(),
            delete_filter: cli.delete_filter.clone(),
            add: cli.state_add.clone(),
            adopt: cli.state_adopt.clone(),
            json: cli.state_json,
            from: cli.ui_from.clone(),
            to: cli.ui_to.clone(),
            filters: cli.ui_filter.clone(),
        })));
    }
    if !state.is_empty() {
        return Err(options(format!("{} works on what is remembered of a timeline: it needs --state <CSV>, the timeline", state.join(", "))));
    }
    if !cli.ui && !agent && tables.is_empty() {
        if !window.is_empty() {
            return Err(AllyError::window(ErrorCode::WindowOptionNeedsUi, format!("{} is an option of the window: it needs --ui", window.join(", "))));
        }
        if cli.agentc00pr_name.is_some() {
            return Err(AllyError::window(ErrorCode::WindowOptionNeedsUi, "--agentc00pr-name names the case --to-agentc00pr makes: it needs --to-agentc00pr <FOLDER>"));
        }
        if !rows.is_empty() {
            return Err(AllyError::window(ErrorCode::WindowOptionNeedsUi, format!("{} says which rows of a timeline, and nothing was asked of them: open the window (--ui), write a table (--filter-out, --density-out, --folders-out, --findings-out), mark them (--mark, --note) or take the timeline to agentc00pr (--to-agentc00pr)", rows.join(", "))));
        }
        return Ok(Plan::Evidence);
    }
    let what = if cli.ui {
        "--ui"
    } else if agent {
        "--to-agentc00pr"
    } else {
        tables[0]
    };
    if !evidence.is_empty() {
        return Err(conflict(what, &evidence, "it works on a timeline written before (--ui-timeline) and reads no evidence. Write the timeline first, then open it"));
    }
    if cli.ui {
        if agent {
            return Err(conflict("--ui", &["--to-agentc00pr"], "--to-agentc00pr opens no window of allymacb. In the window, the agentc00pr button (or --ui-agentc00pr) does the same"));
        }
        if !tables.is_empty() {
            return Err(conflict("--ui", &tables, "the tables are written with no window. Run them without --ui"));
        }
        if cli.agentc00pr_name.is_some() {
            return Err(conflict("--ui", &["--agentc00pr-name"], "the name of a new case is typed in the dialog of the window"));
        }
        return Ok(Plan::Window(Box::new(WindowAsk {
            timelines: cli.ui_timeline.clone(),
            hunt: cli.ui_hunt.clone(),
            view: cli.ui_view.clone(),
            from: cli.ui_from.clone(),
            to: cli.ui_to.clone(),
            filters: cli.ui_filter.clone(),
            events: cli.ui_event.clone(),
            events_file: cli.ui_events_file.clone(),
            row: cli.ui_row,
            columns: cli.ui_columns.clone(),
            newest_first: cli.ui_newest_first,
            folders_depth: cli.folders_depth.clone(),
            agent: cli.ui_agentc00pr,
            keys: cli.ui_keys,
            max_rows: cli.ui_max_rows,
            renderer: cli.ui_renderer.clone(),
            shot: cli.ui_shot.clone(),
            shot_after: cli.ui_shot_after,
            shot_scale: cli.ui_shot_scale,
            shot_size: cli.ui_shot_size.clone(),
            motion: cli.ui_motion,
            fresh: cli.ui_fresh,
            use_filter: cli.use_filter.clone(),
        })));
    }
    if !window.is_empty() {
        return Err(AllyError::window(ErrorCode::WindowOptionNeedsUi, format!("{} is an option of the window: it needs --ui", window.join(", "))));
    }
    if agent {
        if !tables.is_empty() {
            return Err(conflict("--to-agentc00pr", &tables, "it takes the timeline whole. Write the tables in a run of their own"));
        }
        let narrowing: Vec<&str> = rows.iter().copied().filter(|o| *o != "--ui-timeline").collect();
        if !narrowing.is_empty() {
            return Err(conflict("--to-agentc00pr", &narrowing, "it takes the timeline whole, every row of it. To open agentc00pr on some rows, pick them in the window (--ui)"));
        }
        return Ok(Plan::Agent { folder: cli.to_agentc00pr.clone().unwrap_or_default(), name: cli.agentc00pr_name.clone(), timelines: cli.ui_timeline.clone() });
    }
    if cli.agentc00pr_name.is_some() {
        return Err(AllyError::window(ErrorCode::WindowOptionNeedsUi, "--agentc00pr-name names the case --to-agentc00pr makes: it needs --to-agentc00pr <FOLDER>"));
    }
    Ok(Plan::Tables(Box::new(Ask {
        timelines: cli.ui_timeline.clone(),
        hunt: cli.ui_hunt.clone(),
        from: cli.ui_from.clone(),
        to: cli.ui_to.clone(),
        filters: cli.ui_filter.clone(),
        events: cli.ui_event.clone(),
        events_file: cli.ui_events_file.clone(),
        filter_out: cli.filter_out.clone(),
        density_out: cli.density_out.clone(),
        density_bucket: cli.density_bucket.clone(),
        folders_out: cli.folders_out.clone(),
        folders_depth: cli.folders_depth.clone(),
        findings_out: cli.findings_out.clone(),
        mark: cli.mark.clone(),
        note: cli.note.clone(),
        mark_all: cli.mark_all,
        mark_limit: cli.mark_limit,
        max_rows: cli.ui_max_rows,
        use_filter: cli.use_filter.clone(),
    })))
}

/// The options of the window, read: every one checked before the window is opened.
#[cfg(feature = "ui")]
pub fn start_options(ask: &WindowAsk) -> Result<crate::ui::StartOptions> {
    use crate::sheet::{agentlink, filter, ops, table};
    use crate::ui;
    let view = ask.view.as_deref().map(ui::View::parse).transpose()?.unwrap_or_default();
    let columns = ask.columns.as_deref().map(ui::parse_columns).transpose()?;
    let shot_size = ask.shot_size.as_deref().map(ui::parse_shot_size).transpose()?;
    let folders_depth = ask.folders_depth.as_deref().map(ops::parse_depth).transpose()?.unwrap_or(0);
    let events = agentlink::named(&ask.events, ask.events_file.as_deref())?;
    // the filter is read here so that a mistake in it is said on the command line, with
    // its code, and not in a window that opens on nothing
    filter::Filter::from_args(ask.from.as_deref(), ask.to.as_deref(), &ask.filters, Vec::new())?;
    // a saved filter asked for by name is read now, so that a name that is not saved is
    // said here and not in a window that opens on every row
    let (mut from, mut to, mut filters) = (ask.from.clone(), ask.to.clone(), ask.filters.clone());
    if let Some(name) = &ask.use_filter {
        let saved = ops::saved_filter(&ask.timelines, name)?;
        ops::add_saved(&saved, &mut from, &mut to, &mut filters);
        filter::Filter::from_args(from.as_deref(), to.as_deref(), &filters, Vec::new())?;
    }
    let shot_given = ask.shot_after.is_some() || ask.shot_scale.is_some() || ask.shot_size.is_some();
    if shot_given && ask.shot.is_none() {
        return Err(AllyError::window(ErrorCode::WindowOptionNeedsUi, "--ui-shot-after, --ui-shot-scale and --ui-shot-size say how the picture is taken: they need --ui-shot <PNG>"));
    }
    if let Some(after) = ask.shot_after
        && !(0.0..=600.0).contains(&after)
    {
        return Err(AllyError::window(ErrorCode::WindowBadShotSize, format!("--ui-shot-after {after}: seconds to wait before the picture, from 0 to 600")));
    }
    let start = ui::StartOptions {
        timelines: ask.timelines.clone(),
        hunt: ask.hunt.clone(),
        view,
        from,
        to,
        filters,
        events,
        row: ask.row,
        columns,
        newest_first: ask.newest_first,
        folders_depth,
        agent: ask.agent,
        keys: ask.keys,
        max_rows: ask.max_rows,
        renderer: ask.renderer.clone(),
        shot: ask.shot.clone(),
        shot_after: ask.shot_after,
        shot_scale: ask.shot_scale.unwrap_or(1.0),
        shot_size,
        motion: ask.motion,
        fresh: ask.fresh,
        on_cpu: false,
        // an option given on the command line is what the window opens with, whatever
        // was remembered of that part
        given: ui::Given { view: ask.view.is_some(), filter: !ask.filters.is_empty() || ask.use_filter.is_some() || !ask.events.is_empty() || ask.events_file.is_some(), range: ask.from.is_some() || ask.to.is_some() || ask.use_filter.is_some(), columns: ask.columns.is_some(), order: ask.newest_first, row: ask.row.is_some(), folders_depth: ask.folders_depth.is_some() },
    };
    ui::check(&start)?;
    if ask.row == Some(0) {
        return Err(AllyError::window(ErrorCode::WindowRowNotFound, "--ui-row 0: rows are counted from 1"));
    }
    // a timeline that cannot be opened is said here: the window would open empty
    let mut seen: Vec<PathBuf> = Vec::new();
    for t in &ask.timelines {
        table::check_file(t)?;
        let whole = std::fs::canonicalize(t).unwrap_or_else(|_| t.clone());
        if seen.contains(&whole) {
            return Err(AllyError::table(ErrorCode::TableGivenTwice, t, "given twice: its rows would be in the table twice"));
        }
        seen.push(whole);
    }
    if let Some(h) = &ask.hunt
        && !h.is_file()
    {
        return Err(AllyError::table(ErrorCode::HuntTableInvalid, h, "--ui-hunt: no such file. It is the table --hunt-out wrote"));
    }
    if ask.timelines.is_empty() && (ask.hunt.is_some() || ask.row.is_some() || ask.from.is_some() || ask.to.is_some() || !ask.filters.is_empty() || !ask.events.is_empty() || ask.events_file.is_some() || ask.use_filter.is_some()) {
        return Err(AllyError::table(ErrorCode::TableNoneGiven, std::path::Path::new(""), "the options given say which rows of a timeline to show, and no timeline was given: add --ui-timeline <CSV>"));
    }
    // a picture needs a folder to be written in: said before the window is drawn
    if let Some(shot) = &ask.shot {
        let dir = shot.parent().filter(|d| !d.as_os_str().is_empty()).map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
        if !dir.is_dir() || shot.is_dir() {
            return Err(AllyError::window(ErrorCode::WindowShotWrite, format!("--ui-shot {}: {}", shot.display(), if shot.is_dir() { "is a folder; name a PNG file" } else { "its folder does not exist" })));
        }
    }
    Ok(start)
}

/// Opens the window.
#[cfg(feature = "ui")]
fn window(ask: &WindowAsk) -> Result<()> {
    crate::ui::run(start_options(ask)?)
}

#[cfg(not(feature = "ui"))]
fn window(_ask: &WindowAsk) -> Result<()> {
    Err(AllyError::window(ErrorCode::WindowNotBuilt, "this allymacb was built without the window (cargo build --no-default-features). Everything the window does is on the command line: --filter-out, --density-out, --folders-out, --findings-out, --mark, --note, --to-agentc00pr"))
}

/// Standard output, for a table written to `-`. A reader that has what it wanted and
/// closed its end (`| head`) is no failure: what is written after that goes nowhere.
struct Piped<W: std::io::Write> {
    to: W,
    closed: bool,
}

impl<W: std::io::Write> std::io::Write for Piped<W> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if self.closed {
            return Ok(buf.len());
        }
        match self.to.write(buf) {
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                self.closed = true;
                Ok(buf.len())
            }
            other => other,
        }
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if self.closed {
            return Ok(());
        }
        match self.to.flush() {
            Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {
                self.closed = true;
                Ok(())
            }
            other => other,
        }
    }
}

/// Whether this build has the window.
pub fn has_window() -> bool {
    cfg!(feature = "ui")
}

/// Does what the command line asks for when it is not reading evidence. `None`: evidence
/// is to be read, as always. `Some(code)`: done, with this exit code (0 done, 1 a mistake
/// in what was asked, 2 it could not be done). Errors go to standard error, each with its
/// code; what was done is said there too, unless `quiet`.
pub fn run(cli: &Cli) -> Option<u8> {
    let fail = |e: AllyError| {
        eprintln!("[!] {e}");
        Some(if e.is_usage() { 1 } else { 2 })
    };
    let plan = match plan(cli) {
        Ok(Plan::Evidence) => return None,
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    match plan {
        Plan::Evidence => None,
        Plan::Window(ask) => match window(&ask) {
            Ok(()) => Some(0),
            Err(e) => fail(e),
        },
        Plan::Tables(ask) => {
            let stdout = std::io::stdout();
            let mut out = Piped { to: std::io::BufWriter::new(stdout.lock()), closed: false };
            match crate::sheet::ops::run(&ask, &mut out) {
                Ok(done) => {
                    for w in &done.warnings {
                        eprintln!("[!] {w}");
                    }
                    for w in &done.warnings_said {
                        eprintln!("[!] {w}");
                    }
                    if !cli.quiet {
                        for line in &done.said {
                            eprintln!("[+] {line}");
                        }
                    }
                    Some(0)
                }
                Err(e) => fail(e),
            }
        }
        Plan::State(ask) => {
            let stdout = std::io::stdout();
            let mut out = Piped { to: std::io::BufWriter::new(stdout.lock()), closed: false };
            match state(&ask, &mut out) {
                Ok(said) => {
                    use std::io::Write;
                    let _ = out.flush();
                    if !cli.quiet {
                        for line in &said {
                            eprintln!("[+] {line}");
                        }
                    }
                    Some(0)
                }
                Err(e) => fail(e),
            }
        }
        Plan::Agent { folder, name, timelines } => match crate::sheet::agentlink::take(&folder.to_string_lossy(), name.as_deref(), &timelines) {
            Ok(said) => {
                // the case the timelines were taken to is remembered with each of them
                for t in &timelines {
                    crate::sheet::ops::remember_case(t, &folder.to_string_lossy());
                }
                if !cli.quiet {
                    eprintln!("[+] {said}");
                }
                Some(0)
            }
            Err(e) => fail(e),
        },
    }
}

/// Does what `--state` asks. What it answers goes to `out` (standard output); what it did
/// comes back, to be said on standard error.
pub fn state(ask: &StateAsk, out: &mut dyn std::io::Write) -> Result<Vec<String>> {
    use crate::sheet::remember::{self, Saved};
    use crate::sheet::{filter, hunttable, statefile};
    let t = ask.timeline.as_path();
    let written = |e: std::io::Error| AllyError::export(ErrorCode::ExportWriteFailed, std::path::Path::new("-"), format!("standard output could not be written ({e})"));
    let problem = |p: remember::Problem| {
        let code = match &p {
            remember::Problem::Name(_) => ErrorCode::SavedFilterName,
            remember::Problem::NotFound(_) => ErrorCode::SavedFilterNotFound,
            remember::Problem::Empty(_) => ErrorCode::SavedFilterEmpty,
            remember::Problem::Unread(_) => ErrorCode::StateUnread,
        };
        AllyError::state(code, p.text().to_string())
    };
    // one change of the saved filters, made on the list as the file has it at that moment
    let change_filters = |with: &dyn Fn(&mut serde_json::Value) -> std::result::Result<String, remember::Problem>| -> Result<String> {
        let said: std::cell::RefCell<Option<std::result::Result<String, remember::Problem>>> = std::cell::RefCell::new(None);
        statefile::change(t, &|m| {
            let mut v = m.remove(remember::FILTERS).unwrap_or(serde_json::Value::Null);
            let before = v.clone();
            let done = with(&mut v);
            // (a change that was refused leaves the list as it was)
            let keep = if done.is_ok() { v } else { before };
            if !keep.is_null() {
                m.insert(remember::FILTERS.to_string(), keep);
            }
            *said.borrow_mut() = Some(done);
        })?;
        match said.into_inner() {
            Some(done) => done.map_err(problem),
            None => Err(AllyError::state(ErrorCode::StateWrite, "the saved filters were not changed")),
        }
    };
    if !ask.adopt.is_empty() {
        if !t.is_file() {
            return Err(AllyError::state(ErrorCode::StateOptions, format!("--state-adopt takes files for a timeline that is there, and {} is not a file: name the timeline CSV with --state", t.display())));
        }
        let files: Vec<String> = ask.adopt.iter().map(|f| f.to_string_lossy().to_string()).collect();
        let report = crate::sheet::adopt::adopt(t, &files);
        if ask.json {
            // the object alone on standard output; the lines for a person on standard error
            let mut text = serde_json::to_string_pretty(&report.json()).unwrap_or_default();
            text.push('\n');
            out.write_all(text.as_bytes()).map_err(written)?;
            for line in report.lines() {
                eprintln!("{line}");
            }
        } else {
            for line in report.lines() {
                writeln!(out, "{line}").map_err(written)?;
            }
        }
        let _ = out.flush();
        // what is kept could not be written: the exit code says it (2)
        return match report.error {
            Some(e) => Err(e.into()),
            None => Ok(Vec::new()),
        };
    }
    if let Some(spec) = &ask.add {
        let parts: Vec<&str> = spec.split(':').collect();
        let times = parts.get(2).and_then(|n| n.parse::<u64>().ok());
        let (Some(tool), Some(key), Some(times)) = (parts.first().filter(|s| !s.is_empty()), parts.get(1).filter(|s| !s.is_empty()), times.filter(|_| parts.len() == 3)) else {
            return Err(AllyError::state(ErrorCode::StateOptions, format!("--state-add '{spec}': TOOL:KEY:TIMES, as in allymacb:n:200")));
        };
        for _ in 0..times {
            statefile::add_one(t, tool, key)?;
        }
        return Ok(vec![format!("{times} addition(s) to {key} of {tool} in {}", statefile::home_of(t))]);
    }
    if let Some(name) = &ask.save_filter {
        let f = filter::Filter::from_args(ask.from.as_deref(), ask.to.as_deref(), &ask.filters, Vec::new())?;
        let saved = Saved { name: name.clone(), filter: f.expr(), from: ask.from.clone().unwrap_or_default(), to: ask.to.clone().unwrap_or_default() };
        let said = change_filters(&|v| remember::save(v, &saved).map(|over| format!("filter `{}` {}: {}", saved.name.trim(), if over { "written over" } else { "saved" }, saved.said())))?;
        return Ok(vec![said, format!("kept in {}", statefile::home_of(t))]);
    }
    if let Some(spec) = &ask.rename_filter {
        let Some((old, new)) = spec.split_once('=') else {
            return Err(AllyError::state(ErrorCode::StateOptions, format!("--rename-filter '{spec}': OLD=NEW, the name it has and the name to give it")));
        };
        return Ok(vec![change_filters(&|v| remember::rename(v, old, new).map(|_| format!("filter `{}` is now `{}`", old.trim(), new.trim())))?]);
    }
    if let Some(name) = &ask.delete_filter {
        return Ok(vec![change_filters(&|v| remember::delete(v, name).map(|_| format!("filter `{}` deleted", name.trim())))?]);
    }
    if ask.list_filters {
        let all = remember::list(statefile::read_all(t)?.as_ref().and_then(|m| m.get(remember::FILTERS)));
        for f in &all {
            let cell = |s: &str| s.replace(['\t', '\n', '\r'], " ");
            writeln!(out, "{}\t{}\t{}\t{}", cell(&f.name), cell(&f.filter), cell(&f.from), cell(&f.to)).map_err(written)?;
        }
        return Ok(vec![format!("{} saved filter(s) of {}", all.len(), t.display())]);
    }
    if let Some(part) = &ask.part {
        let text = if part == "hunt-table" {
            hunttable::text(t)?
        } else {
            let v = statefile::part(t, part)?;
            let mut text = serde_json::to_string_pretty(&v).unwrap_or_default();
            text.push('\n');
            text
        };
        return match &ask.out {
            None => {
                out.write_all(text.as_bytes()).map_err(written)?;
                Ok(Vec::new())
            }
            Some(file) => {
                use std::io::Write;
                let failed = |e: std::io::Error| AllyError::state(ErrorCode::StateOptions, format!("--state-out {}: {}", file.display(), if e.kind() == std::io::ErrorKind::AlreadyExists { "the file exists and is not written over: name a new one".to_string() } else { format!("cannot be written ({e})") }));
                let mut f = std::fs::OpenOptions::new().write(true).create_new(true).open(file).map_err(failed)?;
                f.write_all(text.as_bytes()).map_err(failed)?;
                Ok(vec![format!("`{}` of {} written to {} ({} bytes)", part, t.display(), file.display(), text.len())])
            }
        };
    }
    let lines = statefile::describe(t);
    for line in &lines {
        writeln!(out, "{line}").map_err(written)?;
    }
    if statefile::describes_an_error(&lines) {
        // the line that says it is on standard output with the rest; the exit code says it too
        let line = lines.iter().find(|l| l.starts_with('[')).cloned().unwrap_or_default();
        let _ = out.flush();
        return Err(AllyError::state(if line.contains(ErrorCode::StateOther.as_str()) { ErrorCode::StateOther } else { ErrorCode::StateCorrupt }, line.split_once("] ").map(|(_, t)| t.to_string()).unwrap_or(line)));
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::Parser;

    fn cli(args: &[&str]) -> Cli {
        Cli::parse_from(std::iter::once("allymacb").chain(args.iter().copied()))
    }

    fn code(args: &[&str]) -> ErrorCode {
        plan(&cli(args)).expect_err("refused").code()
    }

    #[test]
    fn evidence_alone_is_what_it_always_was() {
        assert!(matches!(plan(&cli(&["-f", "disk.E01", "-o", "t.csv"])).unwrap(), Plan::Evidence));
        assert!(matches!(plan(&cli(&[])).unwrap(), Plan::Evidence));
    }

    #[test]
    fn the_window_takes_its_options() {
        let Plan::Window(w) = plan(&cli(&["--ui", "--ui-timeline", "a.csv", "--ui-timeline", "b.csv", "--ui-view", "hunt", "--ui-filter", "temp", "--ui-row", "3", "--folders-depth", "2"])).unwrap() else { panic!("the window") };
        assert_eq!(w.timelines.len(), 2);
        assert_eq!(w.view.as_deref(), Some("hunt"));
        assert_eq!(w.filters, vec!["temp"]);
        assert_eq!(w.row, Some(3));
        assert_eq!(w.folders_depth.as_deref(), Some("2"));
        assert!(matches!(plan(&cli(&["--ui"])).unwrap(), Plan::Window(_)));
    }

    #[test]
    fn the_tables_take_theirs() {
        let Plan::Tables(a) = plan(&cli(&["--ui-timeline", "a.csv", "--ui-from", "2026-11-03", "--filter-out", "-", "--mark", "benign", "--note", "seen", "--mark-limit", "5"])).unwrap() else { panic!("tables") };
        assert_eq!(a.from.as_deref(), Some("2026-11-03"));
        assert_eq!(a.filter_out.as_deref(), Some(std::path::Path::new("-")));
        assert_eq!((a.mark.as_deref(), a.note.as_deref(), a.mark_limit), (Some("benign"), Some("seen"), Some(5)));
    }

    #[test]
    fn the_hand_over_takes_the_timeline_and_a_name() {
        let Plan::Agent { folder, name, timelines } = plan(&cli(&["--to-agentc00pr", "cases/one", "--agentc00pr-name", "one", "--ui-timeline", "a.csv"])).unwrap() else { panic!("the hand-over") };
        assert_eq!((folder, name.as_deref(), timelines.len()), (PathBuf::from("cases/one"), Some("one"), 1));
    }

    #[test]
    fn an_option_of_the_window_without_the_window_is_refused() {
        for args in [vec!["--ui-view", "hunt"], vec!["--ui-row", "2"], vec!["--ui-columns", "all"], vec!["--ui-newest-first"], vec!["--ui-agentc00pr"], vec!["--ui-keys"], vec!["--ui-renderer", "glow"], vec!["--ui-shot", "x.png"], vec!["--ui-shot-after", "1"], vec!["--ui-shot-scale", "2"], vec!["--ui-shot-size", "1280x720"]] {
            assert_eq!(code(&args), ErrorCode::WindowOptionNeedsUi, "{args:?}");
            // with a table asked for too: still the window's
            let mut with: Vec<&str> = vec!["--ui-timeline", "a.csv", "--filter-out", "-"];
            with.extend(&args);
            assert_eq!(code(&with), ErrorCode::WindowOptionNeedsUi, "{with:?}");
        }
        assert_eq!(code(&["--ui-timeline", "a.csv"]), ErrorCode::WindowOptionNeedsUi);
        assert_eq!(code(&["--ui-filter", "temp"]), ErrorCode::WindowOptionNeedsUi);
        assert_eq!(code(&["--agentc00pr-name", "x"]), ErrorCode::WindowOptionNeedsUi);
        assert_eq!(code(&["--agentc00pr-name", "x", "--ui-timeline", "a.csv", "--filter-out", "-"]), ErrorCode::WindowOptionNeedsUi);
        let e = plan(&cli(&["--ui-view", "hunt", "--ui-keys"])).unwrap_err();
        assert!(e.to_string().contains("--ui-view, --ui-keys") && e.to_string().starts_with("[ERR_WINDOW_OPTION_NEEDS_UI_15010]"), "{e}");
        assert!(e.is_usage());
    }

    #[test]
    fn what_does_not_go_together_is_refused() {
        for args in [
            vec!["--ui", "-f", "disk.E01"],
            vec!["--ui", "-d", "triage"],
            vec!["--ui", "-u", "j"],
            vec!["--ui", "-o", "t.csv"],
            vec!["--ui", "--carve"],
            vec!["--ui", "--investigation-from", "2026-11-01"],
            vec!["--ui", "--to-agentc00pr", "c"],
            vec!["--ui", "--ui-timeline", "a.csv", "--filter-out", "-"],
            vec!["--ui", "--ui-timeline", "a.csv", "--mark", "benign"],
            vec!["--ui", "--agentc00pr-name", "x"],
            vec!["--ui-timeline", "a.csv", "--filter-out", "-", "-f", "disk.E01"],
            vec!["--to-agentc00pr", "c", "--ui-timeline", "a.csv", "-f", "disk.E01"],
            vec!["--to-agentc00pr", "c", "--ui-timeline", "a.csv", "--filter-out", "-"],
            vec!["--to-agentc00pr", "c", "--ui-timeline", "a.csv", "--ui-filter", "temp"],
        ] {
            assert_eq!(code(&args), ErrorCode::WindowConflict, "{args:?}");
        }
        let e = plan(&cli(&["--ui", "-f", "disk.E01", "-o", "t.csv"])).unwrap_err();
        assert!(e.to_string().contains("--ui cannot go with -f, -o"), "{e}");
        assert!(e.is_usage());
    }

    #[test]
    fn a_reader_that_closed_its_end_is_no_failure() {
        use std::io::Write;
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Err(std::io::ErrorKind::BrokenPipe.into())
            }
        }
        let mut p = Piped { to: Closed, closed: false };
        assert!(p.write_all(b"rows").is_ok() && p.flush().is_ok() && p.closed);
        // any other failure is still one
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> std::io::Result<()> {
                Ok(())
            }
        }
        assert!(Piped { to: Full, closed: false }.write_all(b"rows").is_err());
    }

    #[cfg(not(feature = "ui"))]
    #[test]
    fn a_build_without_the_window_says_so() {
        let e = window(&WindowAsk::default()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::WindowNotBuilt);
        assert!(!has_window());
    }
}
