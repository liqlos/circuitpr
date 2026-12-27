use ratatui_core::{
    backend::{Backend, TestBackend},
    layout::{Position, Rect},
    terminal::{Terminal, TerminalOptions, Viewport},
};
use std::io::{self, BufRead, Write};

fn observe(actions: &str) -> String {
    let mut backend = TestBackend::new(10, 10);
    backend.set_cursor_position(Position::new(0, 4)).unwrap();
    let mut terminal = Terminal::with_options(
        backend,
        TerminalOptions {
            viewport: Viewport::Inline(4),
        },
    )
    .unwrap();
    let mut tracked = Position::new(0, 4);
    terminal.set_cursor_position(Position::new(0, 5)).unwrap();
    tracked.y = 5;
    terminal
        .backend_mut()
        .set_cursor_position(Position::new(0, 6))
        .unwrap();
    for action in actions.split(',').filter(|s| !s.is_empty()) {
        match action {
            "r8" => terminal.resize(Rect::new(0, 0, 10, 8)).unwrap(),
            "r10" => terminal.resize(Rect::new(0, 0, 10, 10)).unwrap(),
            "r12" => terminal.resize(Rect::new(0, 0, 10, 12)).unwrap(),
            "r14" => terminal.resize(Rect::new(0, 0, 10, 14)).unwrap(),
            "e4" => terminal
                .backend_mut()
                .set_cursor_position(Position::new(0, 4))
                .unwrap(),
            "e6" => terminal
                .backend_mut()
                .set_cursor_position(Position::new(0, 6))
                .unwrap(),
            "t4" | "t6" => {
                tracked.y = if action == "t4" { 4 } else { 6 };
                terminal.set_cursor_position(tracked).unwrap();
            }
            _ => panic!("unknown action"),
        }
    }
    let area = terminal.get_frame().area();
    let cursor = terminal.backend().cursor_position();
    let viewport = format!("[{},{},{},{}]", area.x, area.y, area.width, area.height);
    let key = format!(
        "[{},{},{},{},{},{},{},{}]",
        area.x, area.y, area.width, area.height, cursor.x, cursor.y, tracked.x, tracked.y
    );
    format!("{{\"key\":{key},\"observation\":{viewport}}}")
}

fn main() -> io::Result<()> {
    let stdin = io::stdin();
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in stdin.lock().lines() {
        writeln!(out, "{}", observe(&line?))?;
        out.flush()?;
    }
    Ok(())
}
