//! Single-key terminal picker used by `agentdisk apply --pick`.

use std::io::{self, IsTerminal, Read, Write};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Toggle,
    Confirm,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecoderState {
    Normal,
    Escape,
    Sequence,
    WindowsPrefix,
}

/// Turns bytes from a raw terminal into keys, including arrow sequences.
pub struct KeyDecoder {
    state: DecoderState,
}

impl KeyDecoder {
    pub fn new() -> Self {
        Self {
            state: DecoderState::Normal,
        }
    }

    pub fn feed(&mut self, byte: u8) -> Option<Key> {
        match self.state {
            DecoderState::Normal => match byte {
                b' ' => Some(Key::Toggle),
                b'\r' | b'\n' => Some(Key::Confirm),
                b'q' | b'Q' | 0x03 => Some(Key::Cancel),
                b'k' => Some(Key::Up),
                b'j' => Some(Key::Down),
                0x1b => {
                    self.state = DecoderState::Escape;
                    None
                }
                0x00 | 0xe0 => {
                    self.state = DecoderState::WindowsPrefix;
                    None
                }
                _ => None,
            },
            DecoderState::Escape => {
                if byte == b'[' || byte == b'O' {
                    self.state = DecoderState::Sequence;
                    None
                } else {
                    self.state = DecoderState::Normal;
                    None
                }
            }
            DecoderState::Sequence => {
                self.state = DecoderState::Normal;
                match byte {
                    b'A' => Some(Key::Up),
                    b'B' => Some(Key::Down),
                    _ => None,
                }
            }
            DecoderState::WindowsPrefix => {
                self.state = DecoderState::Normal;
                match byte {
                    0x48 => Some(Key::Up),
                    0x50 => Some(Key::Down),
                    _ => None,
                }
            }
        }
    }
}

impl Default for KeyDecoder {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickAction {
    Continue,
    Confirm,
    Cancel,
}

/// Selection state without any terminal I/O, so it can be tested directly.
pub struct PickerState {
    cursor: usize,
    selected: Vec<bool>,
}

impl PickerState {
    pub fn new(count: usize) -> Self {
        Self {
            cursor: 0,
            selected: vec![false; count],
        }
    }

    pub fn cursor(&self) -> usize {
        self.cursor
    }

    pub fn is_selected(&self, index: usize) -> bool {
        self.selected.get(index).copied().unwrap_or(false)
    }

    pub fn selected_numbers(&self) -> Vec<usize> {
        self.selected
            .iter()
            .enumerate()
            .filter_map(|(index, on)| on.then_some(index + 1))
            .collect()
    }

    pub fn selected_count(&self) -> usize {
        self.selected.iter().filter(|on| **on).count()
    }

    fn move_up(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.cursor = if self.cursor == 0 {
            self.selected.len() - 1
        } else {
            self.cursor - 1
        };
    }

    fn move_down(&mut self) {
        if self.selected.is_empty() {
            return;
        }
        self.cursor = (self.cursor + 1) % self.selected.len();
    }

    fn toggle(&mut self) {
        if let Some(slot) = self.selected.get_mut(self.cursor) {
            *slot = !*slot;
        }
    }

    pub fn handle(&mut self, key: Key) -> PickAction {
        match key {
            Key::Up => {
                self.move_up();
                PickAction::Continue
            }
            Key::Down => {
                self.move_down();
                PickAction::Continue
            }
            Key::Toggle => {
                self.toggle();
                PickAction::Continue
            }
            Key::Confirm => PickAction::Confirm,
            Key::Cancel => PickAction::Cancel,
        }
    }
}

/// Refuse before any file is loaded when there is no terminal to draw on.
pub fn require_terminal() -> Result<(), String> {
    if io::stdin().is_terminal() && io::stderr().is_terminal() {
        Ok(())
    } else {
        Err("--pick needs an interactive terminal (stdin and stderr). Run it in a terminal, or choose items with --only/--skip.".into())
    }
}

fn truncate(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Keep terminal escapes and other control characters in paths out of the screen.
fn sanitize(text: &str) -> String {
    text.chars().filter(|c| !c.is_control()).collect()
}

/// The slice of items to show so the cursor is always on screen.
fn visible_range(cursor: usize, total: usize, rows: usize) -> (usize, usize) {
    if total == 0 || rows == 0 {
        return (0, 0);
    }
    let rows = rows.min(total);
    let last = cursor.min(total - 1);
    let half = rows / 2;
    let start = if last <= half {
        0
    } else if last + (rows - half) >= total {
        total - rows
    } else {
        last - half
    };
    (start, start + rows)
}

fn render_lines(
    state: &PickerState,
    title: &str,
    items: &[String],
    width: usize,
    height: usize,
) -> Vec<String> {
    let width = width.max(1);
    // Leave one row free below the block so a trailing newline never scrolls
    // the terminal and invalidates the redraw cursor math.
    let max_lines = height.saturating_sub(1).max(1);
    let item_rows = max_lines.saturating_sub(2).max(1);
    let (start, end) = visible_range(state.cursor(), items.len(), item_rows);
    let mut lines = Vec::with_capacity(end.saturating_sub(start) + 2);
    lines.push(truncate(&sanitize(title), width));
    for (index, item) in items.iter().enumerate().take(end).skip(start) {
        let cursor = if index == state.cursor() { ">" } else { " " };
        let mark = if state.is_selected(index) { "x" } else { " " };
        let item = sanitize(item);
        lines.push(truncate(&format!("{cursor} [{mark}] {item}"), width));
    }
    let footer = format!(
        "Space select, Up/Down move, Enter continue, q stop ({} selected)",
        state.selected_count()
    );
    lines.push(truncate(&footer, width));
    lines
}

/// Terminal size as (columns, rows), falling back to 80x24.
#[cfg(unix)]
fn terminal_size() -> (usize, usize) {
    let Ok(output) = std::process::Command::new("stty")
        .arg("size")
        .stdin(std::process::Stdio::inherit())
        .output()
    else {
        return (80, 24);
    };
    if !output.status.success() {
        return (80, 24);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut parts = text.split_whitespace();
    let rows = parts.next().and_then(|v| v.parse::<usize>().ok());
    let cols = parts.next().and_then(|v| v.parse::<usize>().ok());
    match (cols, rows) {
        (Some(c), Some(r)) if c > 0 && r > 0 => (c, r),
        _ => (80, 24),
    }
}

#[cfg(windows)]
fn terminal_size() -> (usize, usize) {
    win::terminal_size().unwrap_or((80, 24))
}

#[cfg(not(any(unix, windows)))]
fn terminal_size() -> (usize, usize) {
    (80, 24)
}

fn draw(out: &mut impl Write, lines: &[String], drawn: &mut usize) -> io::Result<()> {
    if *drawn > 0 {
        write!(out, "\x1b[{}A", *drawn)?;
    }
    for line in lines {
        write!(out, "\r\x1b[2K{line}\r\n")?;
    }
    *drawn = lines.len();
    out.flush()
}

fn clear(out: &mut impl Write, drawn: usize) -> io::Result<()> {
    if drawn > 0 {
        write!(out, "\x1b[{drawn}A\x1b[J")?;
    }
    out.flush()
}

#[cfg(unix)]
struct RawTerminal {
    saved: String,
}

#[cfg(unix)]
impl RawTerminal {
    fn enable() -> Result<Self, String> {
        let saved = stty(&["-g"])?;
        let saved = saved.trim().to_string();
        if saved.is_empty() {
            return Err("could not read terminal settings".into());
        }
        stty(&["raw", "-echo"])?;
        Ok(Self { saved })
    }
}

#[cfg(unix)]
impl Drop for RawTerminal {
    fn drop(&mut self) {
        let _ = stty(&[&self.saved]);
    }
}

#[cfg(unix)]
fn stty(args: &[&str]) -> Result<String, String> {
    use std::process::{Command, Stdio};
    let output = Command::new("stty")
        .args(args)
        .stdin(Stdio::inherit())
        .output()
        .map_err(|e| format!("could not run stty: {e}"))?;
    if !output.status.success() {
        return Err(format!(
            "stty {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    type Handle = *mut c_void;
    const STD_ERROR_HANDLE: u32 = 0xFFFF_FFF5;
    const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6;
    const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
    const ENABLE_LINE_INPUT: u32 = 0x0002;
    const ENABLE_ECHO_INPUT: u32 = 0x0004;
    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

    #[repr(C)]
    struct Coord {
        x: i16,
        y: i16,
    }

    #[repr(C)]
    struct SmallRect {
        left: i16,
        top: i16,
        right: i16,
        bottom: i16,
    }

    #[repr(C)]
    struct ConsoleScreenBufferInfo {
        size: Coord,
        cursor_position: Coord,
        attributes: u16,
        window: SmallRect,
        maximum_window_size: Coord,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> Handle;
        fn GetConsoleMode(h_console_handle: Handle, lp_mode: *mut u32) -> i32;
        fn SetConsoleMode(h_console_handle: Handle, dw_mode: u32) -> i32;
        fn GetConsoleScreenBufferInfo(
            h_console_output: Handle,
            lp_console_screen_buffer_info: *mut ConsoleScreenBufferInfo,
        ) -> i32;
    }

    pub fn terminal_size() -> Option<(usize, usize)> {
        unsafe {
            let handle = GetStdHandle(STD_ERROR_HANDLE);
            if handle.is_null() || handle as isize == -1 {
                return None;
            }
            let mut info = std::mem::zeroed::<ConsoleScreenBufferInfo>();
            if GetConsoleScreenBufferInfo(handle, &mut info) == 0 {
                return None;
            }
            let cols = i32::from(info.window.right) - i32::from(info.window.left) + 1;
            let rows = i32::from(info.window.bottom) - i32::from(info.window.top) + 1;
            (cols > 0 && rows > 0).then_some((cols as usize, rows as usize))
        }
    }

    pub struct RawTerminal {
        handle: Handle,
        original: u32,
    }

    impl RawTerminal {
        pub fn enable() -> Result<Self, String> {
            unsafe {
                let handle = GetStdHandle(STD_INPUT_HANDLE);
                if handle.is_null() || handle as isize == -1 {
                    return Err("stdin is not a console".into());
                }
                let mut original = 0u32;
                if GetConsoleMode(handle, &mut original) == 0 {
                    return Err("could not read console mode".into());
                }
                let plain =
                    original & !(ENABLE_PROCESSED_INPUT | ENABLE_LINE_INPUT | ENABLE_ECHO_INPUT);
                let with_vt = plain | ENABLE_VIRTUAL_TERMINAL_INPUT;
                if SetConsoleMode(handle, with_vt) == 0 && SetConsoleMode(handle, plain) == 0 {
                    return Err("could not set console mode".into());
                }
                Ok(Self { handle, original })
            }
        }
    }

    impl Drop for RawTerminal {
        fn drop(&mut self) {
            unsafe {
                SetConsoleMode(self.handle, self.original);
            }
        }
    }
}

#[cfg(windows)]
use win::RawTerminal;

#[cfg(not(any(unix, windows)))]
struct RawTerminal;

#[cfg(not(any(unix, windows)))]
impl RawTerminal {
    fn enable() -> Result<Self, String> {
        Err("--pick is not supported on this platform".into())
    }
}

/// Show the picker and return the one-based numbers selected, or `None` when
/// the user cancelled. The terminal is restored before returning.
pub fn pick(title: &str, items: &[String]) -> Result<Option<Vec<usize>>, String> {
    require_terminal()?;
    if items.is_empty() {
        return Ok(Some(Vec::new()));
    }
    let raw = RawTerminal::enable()?;
    let mut state = PickerState::new(items.len());
    let mut decoder = KeyDecoder::new();
    let mut err = io::stderr();
    let mut drawn = 0usize;
    let _ = err.write_all(b"\x1b[?25l");
    let outcome: Result<Option<Vec<usize>>, String> = loop {
        let (width, height) = terminal_size();
        let lines = render_lines(&state, title, items, width, height);
        if let Err(e) = draw(&mut err, &lines, &mut drawn) {
            break Err(e.to_string());
        }
        let mut byte = [0u8; 1];
        match io::stdin().read(&mut byte) {
            Ok(0) => break Ok(None),
            Ok(_) => {
                if let Some(key) = decoder.feed(byte[0]) {
                    match state.handle(key) {
                        PickAction::Continue => {}
                        PickAction::Confirm => break Ok(Some(state.selected_numbers())),
                        PickAction::Cancel => break Ok(None),
                    }
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(e) => break Err(e.to_string()),
        }
    };
    let _ = clear(&mut err, drawn);
    let _ = err.write_all(b"\x1b[?25h");
    let _ = err.flush();
    drop(raw);
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed_all(bytes: &[u8]) -> Vec<Key> {
        let mut decoder = KeyDecoder::new();
        bytes
            .iter()
            .filter_map(|byte| decoder.feed(*byte))
            .collect()
    }

    #[test]
    fn decoder_reads_keys_and_arrows() {
        assert_eq!(
            feed_all(b" \rq"),
            vec![Key::Toggle, Key::Confirm, Key::Cancel]
        );
        assert_eq!(feed_all(b"\x1b[A"), vec![Key::Up]);
        assert_eq!(feed_all(b"\x1b[B"), vec![Key::Down]);
        assert_eq!(feed_all(b"\x1bOA"), vec![Key::Up]);
        assert_eq!(feed_all(b"\x1bOB"), vec![Key::Down]);
        assert_eq!(feed_all(&[0x00, 0x48]), vec![Key::Up]);
        assert_eq!(feed_all(&[0xe0, 0x50]), vec![Key::Down]);
        assert_eq!(feed_all(&[0x03]), vec![Key::Cancel]);
        assert_eq!(feed_all(b"jk"), vec![Key::Down, Key::Up]);
    }

    #[test]
    fn selection_moves_wraps_and_toggles() {
        let mut state = PickerState::new(3);
        assert_eq!(state.cursor(), 0);
        assert!(state.selected_numbers().is_empty());
        assert_eq!(state.handle(Key::Up), PickAction::Continue);
        assert_eq!(state.cursor(), 2);
        assert_eq!(state.handle(Key::Down), PickAction::Continue);
        assert_eq!(state.cursor(), 0);
        assert_eq!(state.handle(Key::Toggle), PickAction::Continue);
        assert!(state.is_selected(0));
        assert_eq!(state.selected_numbers(), vec![1]);
        assert_eq!(state.handle(Key::Down), PickAction::Continue);
        assert_eq!(state.handle(Key::Toggle), PickAction::Continue);
        assert_eq!(state.selected_numbers(), vec![1, 2]);
        assert_eq!(state.selected_count(), 2);
        assert_eq!(state.handle(Key::Toggle), PickAction::Continue);
        assert_eq!(state.selected_numbers(), vec![1]);
        assert_eq!(state.handle(Key::Confirm), PickAction::Confirm);
        assert_eq!(state.handle(Key::Cancel), PickAction::Cancel);
        assert_eq!(state.selected_numbers(), vec![1]);
    }

    #[test]
    fn empty_state_does_not_panic() {
        let mut state = PickerState::new(0);
        assert_eq!(state.handle(Key::Up), PickAction::Continue);
        assert_eq!(state.handle(Key::Down), PickAction::Continue);
        assert_eq!(state.handle(Key::Toggle), PickAction::Continue);
        assert_eq!(state.handle(Key::Confirm), PickAction::Confirm);
        assert!(state.selected_numbers().is_empty());
    }

    #[test]
    fn rendering_shows_cursor_marks_and_truncates() {
        let mut state = PickerState::new(2);
        state.handle(Key::Toggle);
        state.handle(Key::Down);
        let lines = render_lines(
            &state,
            "Plan test",
            &["a".repeat(200), "second".into()],
            120,
            24,
        );
        assert!(lines[1].starts_with("  [x] "));
        assert!(lines[2].starts_with("> [ ] "));
        assert!(lines[1].contains('…'));
        assert!(lines.last().unwrap().contains("1 selected"));
    }

    #[test]
    fn rendering_strips_control_characters_from_items() {
        let state = PickerState::new(1);
        let lines = render_lines(
            &state,
            "Plan\x1b[2J",
            &["bad\x1b[31mpath\r\nname\x07".into()],
            80,
            24,
        );
        assert!(!lines[0].contains('\x1b'));
        assert!(!lines[1].contains('\x1b'));
        assert!(!lines[1].contains('\r'));
        assert!(!lines[1].contains('\n'));
        assert!(!lines[1].contains('\x07'));
        assert!(lines[1].contains("bad[31mpathname"));
    }

    #[test]
    fn rendering_windows_a_long_list_around_the_cursor() {
        let items: Vec<String> = (0..60).map(|n| format!("item {n}")).collect();
        let mut state = PickerState::new(items.len());
        for _ in 0..40 {
            state.handle(Key::Down);
        }
        let lines = render_lines(&state, "Plan", &items, 80, 10);
        // Height 10 leaves 9 lines: title, 7 items, footer.
        assert_eq!(lines.len(), 9);
        assert!(lines.iter().any(|l| l.starts_with("> [ ] item 40")));
        assert!(!lines[1].contains("item 0"));
        assert!(lines.last().unwrap().contains("selected"));
        // Every line fits the real terminal width.
        assert!(lines.iter().all(|l| l.chars().count() <= 80));
    }

    #[test]
    fn rendering_keeps_a_short_list_whole_and_follows_the_edges() {
        let items: Vec<String> = (0..60).map(|n| format!("item {n}")).collect();
        let state = PickerState::new(items.len());
        let (start, end) = visible_range(0, items.len(), 7);
        assert_eq!((start, end), (0, 7));
        let (start, end) = visible_range(59, items.len(), 7);
        assert_eq!((start, end), (53, 60));
        let (start, end) = visible_range(30, items.len(), 7);
        assert_eq!((start, end), (27, 34));
        let lines = render_lines(&state, "A very long title", &["short".into()], 12, 24);
        assert!(lines.iter().all(|l| l.chars().count() <= 12));
    }
}
