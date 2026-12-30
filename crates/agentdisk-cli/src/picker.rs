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
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

fn render_lines(state: &PickerState, title: &str, items: &[String]) -> Vec<String> {
    let mut lines = Vec::with_capacity(items.len() + 2);
    lines.push(truncate(title, 120));
    for (index, item) in items.iter().enumerate() {
        let cursor = if index == state.cursor() { ">" } else { " " };
        let mark = if state.is_selected(index) { "x" } else { " " };
        lines.push(format!("{cursor} [{mark}] {}", truncate(item, 116)));
    }
    lines.push(format!(
        "Space select, Up/Down move, Enter continue, q stop ({} selected)",
        state.selected_count()
    ));
    lines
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
    const STD_INPUT_HANDLE: u32 = 0xFFFF_FFF6;
    const ENABLE_PROCESSED_INPUT: u32 = 0x0001;
    const ENABLE_LINE_INPUT: u32 = 0x0002;
    const ENABLE_ECHO_INPUT: u32 = 0x0004;
    const ENABLE_VIRTUAL_TERMINAL_INPUT: u32 = 0x0200;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetStdHandle(n_std_handle: u32) -> Handle;
        fn GetConsoleMode(h_console_handle: Handle, lp_mode: *mut u32) -> i32;
        fn SetConsoleMode(h_console_handle: Handle, dw_mode: u32) -> i32;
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
        let lines = render_lines(&state, title, items);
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
        let lines = render_lines(&state, "Plan test", &["a".repeat(200), "second".into()]);
        assert!(lines[1].starts_with("  [x] "));
        assert!(lines[2].starts_with("> [ ] "));
        assert!(lines[1].contains('…'));
        assert!(lines.last().unwrap().contains("1 selected"));
    }
}
