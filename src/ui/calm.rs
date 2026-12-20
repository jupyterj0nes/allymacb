//! How the window is drawn without taking the machine: which renderer draws it, what
//! happens when OpenGL cannot open it, when the effects of the window are on, and the guard
//! that turns them off when frames come slowly.
//!
//! The same in every tool but for [`TOOL`]: nothing here knows what the window shows. It
//! uses the standard library and `egui` (for the one function that sets the effects).

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// The name of the tool, as its environment variables start: `ALLYMACB_UI_RENDERER`.
pub const TOOL: &str = "ALLYMACB";

/// The renderer asked for through the environment, when `--ui-renderer` is not given: what
/// the process started again after OpenGL failed reads (see [`on_cpu_again`]).
pub fn renderer_env() -> String {
    format!("{TOOL}_UI_RENDERER")
}

/// Set for the process [`on_cpu_again`] starts: it says why the CPU draws, and that process
/// does not start another.
pub fn fell_back_env() -> String {
    format!("{TOOL}_UI_FELL_BACK")
}

/// What draws the window: what `--ui-renderer` says, else what the environment says, else
/// nothing asked (decided from the machine). Lower case, without blanks.
pub fn renderer_asked(option: Option<&str>, env: Option<&str>) -> String {
    option.or(env).unwrap_or("").trim().to_ascii_lowercase()
}

/// What a renderer asked for is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Renderer {
    /// Nothing asked: the machine decides.
    Auto,
    OpenGl,
    Cpu,
    /// No window: frames drawn in memory for a picture.
    Picture,
}

/// Reads the name of a renderer; `None` for a name that is not one.
pub fn renderer_named(name: &str) -> Option<Renderer> {
    match name {
        "" => Some(Renderer::Auto),
        "glow" | "opengl" => Some(Renderer::OpenGl),
        "software" | "soft" | "cpu" => Some(Renderer::Cpu),
        "picture" => Some(Renderer::Picture),
        _ => None,
    }
}

/// What to do once OpenGL did not open the window.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AfterOpenGl {
    /// Say this line and start the same command again, drawn by the CPU.
    StartAgain(String),
    /// End with this: nothing else is tried.
    GiveUp(String),
}

/// OpenGL did not open the window: what happens next.
///
/// - `asked_for_opengl`: `--ui-renderer glow` was given, so nothing else is tried.
/// - `opened`: the window had been made and ended with an error later (a context lost), so
///   what it held went with it and a second window would open on nothing the analyst left.
/// - `fell_back`: this process is itself the one started again: it does not start another
///   (a loop of processes is never made).
pub fn after_opengl_failed(error: &str, asked_for_opengl: bool, opened: bool, fell_back: bool) -> AfterOpenGl {
    if asked_for_opengl {
        return AfterOpenGl::GiveUp(format!("OpenGL could not open the window ({error}), and --ui-renderer glow asks for OpenGL alone. Leave the option out, or give --ui-renderer software, and the CPU draws the window"));
    }
    if opened {
        return AfterOpenGl::GiveUp(format!("the window drawn by OpenGL ended with an error: {error}. --ui-renderer software draws it with the CPU"));
    }
    if fell_back {
        return AfterOpenGl::GiveUp(format!("OpenGL could not open the window ({error}) in the process that was started to draw it with the CPU: it is not started a second time. --ui-renderer software asks for the CPU by name"));
    }
    AfterOpenGl::StartAgain(format!("OpenGL could not open the window ({error}): drawn by the CPU instead (--ui-renderer software asks for it from the start)"))
}

/// The same command once more, drawn by the CPU. A process has one window-system loop for
/// its whole life (winit refuses to make a second one), and the attempt with OpenGL made
/// it: the CPU's window cannot open in this process after that. It opens in a new process
/// of the same command, told the renderer through the environment; that one does not fall
/// back again.
pub fn on_cpu_again(exe: &Path, args: &[OsString]) -> Command {
    let mut c = Command::new(exe);
    c.args(args).env(renderer_env(), "software").env(fell_back_env(), "1");
    c
}

/// How the command started again ended, as this command ends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ended {
    /// It ended well.
    Well,
    /// It ended with this exit code, which is the one of this command too.
    Code(i32),
    /// It was ended by a signal, or could not be started: what to say.
    Failed(String),
}

/// Starts the command again drawn by the CPU, waits for it, and says how it ended.
pub fn start_again(exe: std::io::Result<std::path::PathBuf>, args: &[OsString]) -> Ended {
    let exe = match exe {
        Ok(e) => e,
        Err(e) => return Ended::Failed(format!("OpenGL could not open the window, and the program could not find itself to start again drawn by the CPU: {e}")),
    };
    match on_cpu_again(&exe, args).status() {
        Err(e) => Ended::Failed(format!("OpenGL could not open the window, and {} could not be started again drawn by the CPU: {e}", exe.display())),
        Ok(status) => ended(status.code(), &status.to_string()),
    }
}

/// [`start_again`]'s answer from the exit code of the process (`None`: ended by a signal).
pub fn ended(code: Option<i32>, said: &str) -> Ended {
    match code {
        Some(0) => Ended::Well,
        Some(code) => Ended::Code(code),
        None => Ended::Failed(format!("OpenGL could not open the window, and the window drawn by the CPU was ended by a signal ({said})")),
    }
}

/// Whether the effects of the window are on (the fade of a tip, the slide of a menu, the
/// glide of a scroll): always with OpenGL; drawn by the CPU only when asked for by name
/// (`--ui-motion`), because each frame of an effect is a frame the processor draws whole.
pub fn effects_on(on_cpu: bool, asked_for_motion: bool) -> bool {
    !on_cpu || asked_for_motion
}

/// Sets the effects of a window on or off. Off, nothing moves by itself: what a click
/// changes is drawn in one frame, and the window asks for no frame after it.
pub fn set_effects(ctx: &egui::Context, on: bool) {
    ctx.all_styles_mut(|style| {
        style.animation_time = if on { 1.0 / 12.0 } else { 0.0 };
        style.scroll_animation = if on { egui::style::ScrollAnimation::default() } else { egui::style::ScrollAnimation::none() };
    });
}

/// A frame that takes this long to draw is a slow one, and this many of them in a row
/// turn the effects off.
pub const SLOW_FRAME: f64 = 0.080;
pub const SLOW_FRAMES: u32 = 24;

/// Watches how long frames take while the effects are on. After [`SLOW_FRAMES`] frames in
/// a row that each took more than [`SLOW_FRAME`], it says once that the effects are to be
/// turned off. A very long one (the machine slept, the window was dragged) is not a slow
/// frame and starts the count again; so does a frame that came in time.
#[derive(Debug, Default, Clone, Copy)]
pub struct FrameGuard {
    slow: u32,
    /// The longest of the frames counted, in seconds: what the message says.
    pub worst: f64,
    pub fired: bool,
}

impl FrameGuard {
    /// One frame that took `cost` seconds. True the one time the effects are to go off.
    pub fn frame(&mut self, cost: f64) -> bool {
        if self.fired {
            return false;
        }
        if !(SLOW_FRAME..2.0).contains(&cost) {
            self.rest();
            return false;
        }
        self.slow += 1;
        self.worst = self.worst.max(cost);
        if self.slow >= SLOW_FRAMES {
            self.fired = true;
            return true;
        }
        false
    }

    /// The count starts again: nothing was being measured.
    pub fn rest(&mut self) {
        self.slow = 0;
        self.worst = 0.0;
    }

    /// What is said the one time it fires.
    pub fn said(&self) -> String {
        format!("the last {} frames took {} ms or more each to draw: the effects of the window are turned off so it answers at once. --ui-motion keeps them on whatever the frames take", SLOW_FRAMES, (self.worst * 1000.0).round() as u64)
    }
}

/// When the window wants its next frame with nothing happening in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Next {
    /// Never: the next frame is the one an input brings.
    Sleep,
    /// After this many seconds.
    After(f64),
}

/// When an idle window draws again. `working`: something is being read or written, so the
/// window looks at it every `tick` seconds. `watching`: seconds until a look at something
/// outside the window is due (a file another program may write), when there is one.
/// `focused`: the window has the keyboard; one behind another window, or minimised, asks
/// for nothing but the end of the work it has under way: nobody is looking at it, and
/// coming back to it brings a frame by itself.
pub fn next_frame(working: bool, tick: f64, watching: Option<f64>, focused: bool) -> Next {
    if working {
        // (work under way is shown at its own pace, and slower in a window nobody sees)
        return Next::After(if focused { tick } else { tick * 5.0 });
    }
    match watching {
        Some(due) if focused => Next::After(due.max(0.0)),
        _ => Next::Sleep,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_option_wins_over_the_environment_and_names_are_read() {
        assert_eq!(renderer_asked(None, None), "");
        assert_eq!(renderer_asked(Some(" GLOW "), Some("software")), "glow");
        assert_eq!(renderer_asked(None, Some("Software")), "software");
        assert_eq!(renderer_named(""), Some(Renderer::Auto));
        for (name, r) in [("glow", Renderer::OpenGl), ("opengl", Renderer::OpenGl), ("software", Renderer::Cpu), ("cpu", Renderer::Cpu), ("soft", Renderer::Cpu), ("picture", Renderer::Picture)] {
            assert_eq!(renderer_named(name), Some(r), "{name}");
        }
        assert_eq!(renderer_named("vulkan"), None);
        assert_eq!(renderer_env(), format!("{TOOL}_UI_RENDERER"));
        assert_ne!(renderer_env(), fell_back_env());
    }

    #[test]
    fn opengl_that_cannot_open_the_window_starts_the_command_again_once() {
        // nothing asked, the window never made: again, on the CPU
        let next = after_opengl_failed("no GL context", false, false, false);
        assert!(matches!(&next, AfterOpenGl::StartAgain(line) if line.contains("no GL context") && line.contains("drawn by the CPU instead")), "{next:?}");
        // OpenGL asked for by name: nothing else is tried
        assert!(matches!(after_opengl_failed("x", true, false, false), AfterOpenGl::GiveUp(t) if t.contains("--ui-renderer glow asks for OpenGL alone")));
        // the window had opened and died later: what it held is gone, no second window
        assert!(matches!(after_opengl_failed("context lost", false, true, false), AfterOpenGl::GiveUp(t) if t.contains("ended with an error: context lost")));
        // the process started again never starts another
        assert!(matches!(after_opengl_failed("x", false, false, true), AfterOpenGl::GiveUp(t) if t.contains("not started a second time")));
        assert!(matches!(after_opengl_failed("x", true, true, true), AfterOpenGl::GiveUp(_)));
    }

    #[test]
    fn the_command_started_again_is_the_same_one_told_to_draw_on_the_cpu() {
        let args: Vec<OsString> = ["--ui", "--ui-timeline", "WS01 with spaces.csv", "--ui-filter", "temp .exe"].iter().map(OsString::from).collect();
        let c = on_cpu_again(Path::new("/opt/tool/bin/tool"), &args);
        assert_eq!(c.get_program(), "/opt/tool/bin/tool");
        assert_eq!(c.get_args().map(|a| a.to_os_string()).collect::<Vec<_>>(), args, "every argument, in order, none split");
        let env: Vec<(String, String)> = c.get_envs().filter_map(|(k, v)| Some((k.to_string_lossy().to_string(), v?.to_string_lossy().to_string()))).collect();
        assert!(env.contains(&(renderer_env(), "software".to_string())), "{env:?}");
        assert!(env.contains(&(fell_back_env(), "1".to_string())), "{env:?}");
        assert_eq!(env.len(), 2, "nothing else is changed in its environment");
    }

    #[test]
    fn this_command_ends_as_the_one_started_again_did() {
        assert_eq!(ended(Some(0), "exit status: 0"), Ended::Well);
        assert_eq!(ended(Some(2), "exit status: 2"), Ended::Code(2));
        assert_eq!(ended(Some(101), ""), Ended::Code(101));
        assert!(matches!(ended(None, "signal: 9"), Ended::Failed(t) if t.contains("signal: 9")));
        // a program that cannot be found or started says so
        assert!(matches!(start_again(Err(std::io::Error::other("gone")), &[]), Ended::Failed(t) if t.contains("could not find itself") && t.contains("gone")));
        let nowhere = std::env::temp_dir().join("no_such_program_at_all_for_this_test");
        assert!(matches!(start_again(Ok(nowhere), &[]), Ended::Failed(t) if t.contains("could not be started again")));
    }

    #[cfg(unix)]
    #[test]
    fn the_exit_code_of_a_real_process_started_again_comes_back() {
        // `sh -c "exit 7"` stands for the program: its code is the one that comes back, and
        // it sees the two variables
        let script = format!("test \"${}\" = software && test \"${}\" = 1 && exit 7; exit 3", renderer_env(), fell_back_env());
        let args: Vec<OsString> = ["-c", &script].iter().map(OsString::from).collect();
        assert_eq!(start_again(Ok(std::path::PathBuf::from("/bin/sh")), &args), Ended::Code(7));
        let args: Vec<OsString> = ["-c", "exit 0"].iter().map(OsString::from).collect();
        assert_eq!(start_again(Ok(std::path::PathBuf::from("/bin/sh")), &args), Ended::Well);
    }

    #[test]
    fn the_effects_are_off_when_the_cpu_draws_unless_asked_for() {
        assert!(effects_on(false, false), "OpenGL: on");
        assert!(effects_on(false, true));
        assert!(!effects_on(true, false), "the CPU: off");
        assert!(effects_on(true, true), "--ui-motion keeps them");
        let ctx = egui::Context::default();
        set_effects(&ctx, false);
        assert_eq!(ctx.global_style().animation_time, 0.0);
        assert_eq!(ctx.global_style().scroll_animation, egui::style::ScrollAnimation::none());
        set_effects(&ctx, true);
        assert!(ctx.global_style().animation_time > 0.0);
    }

    #[test]
    fn slow_frames_in_a_row_fire_the_guard_once() {
        let mut g = FrameGuard::default();
        for _ in 0..SLOW_FRAMES - 1 {
            assert!(!g.frame(0.120));
        }
        assert!(g.frame(0.200), "the {SLOW_FRAMES}th slow frame in a row");
        assert!(g.fired && g.said().contains("200 ms") && g.said().contains("--ui-motion"), "{}", g.said());
        for _ in 0..100 {
            assert!(!g.frame(0.300), "never a second time");
        }
        // a frame in time starts the count again
        let mut g = FrameGuard::default();
        for _ in 0..SLOW_FRAMES - 1 {
            g.frame(0.100);
        }
        assert!(!g.frame(0.016));
        for _ in 0..SLOW_FRAMES - 1 {
            assert!(!g.frame(0.100));
        }
        assert!(g.frame(0.100));
        // a very long one is the machine asleep, not a slow renderer
        let mut g = FrameGuard::default();
        for _ in 0..SLOW_FRAMES * 3 {
            assert!(!g.frame(5.0));
        }
        // right at the edges
        let mut g = FrameGuard::default();
        for _ in 0..SLOW_FRAMES * 2 {
            assert!(!g.frame(SLOW_FRAME - 0.001));
        }
        g.frame(0.1);
        g.rest();
        assert_eq!(g.worst, 0.0);
    }

    #[test]
    fn an_idle_window_sleeps_and_one_out_of_sight_asks_for_less() {
        assert_eq!(next_frame(false, 0.1, None, true), Next::Sleep, "nothing open, nothing to do: no frame");
        assert_eq!(next_frame(false, 0.1, None, false), Next::Sleep);
        assert_eq!(next_frame(false, 0.1, Some(2.0), true), Next::After(2.0), "a look at the files, when it is due");
        assert_eq!(next_frame(false, 0.1, Some(-1.0), true), Next::After(0.0));
        assert_eq!(next_frame(false, 0.1, Some(2.0), false), Next::Sleep, "behind another window: not even that");
        assert_eq!(next_frame(true, 0.1, Some(2.0), true), Next::After(0.1), "work under way is shown as it goes");
        assert_eq!(next_frame(true, 0.1, None, false), Next::After(0.5), "and five times slower where nobody sees it");
    }
}
