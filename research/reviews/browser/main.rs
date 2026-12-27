use std::time::{Duration, Instant};

const CURSOR_BLINK_INTERVAL_MILLIS: u128 = 500;

mod cursor {
    #[derive(Clone, Copy)]
    pub enum State {
        Index(usize),
        Selection { start: usize, end: usize },
    }
}

struct Cursor(cursor::State);
impl Cursor {
    fn state(&self, _: &()) -> cursor::State {
        self.0
    }
}

struct Focus {
    updated_at: Instant,
    now: Instant,
    is_window_focused: bool,
}

struct State {
    is_focused: Option<Focus>,
    cursor: Cursor,
}

struct Shell {
    redraw: bool,
    ime_caret: Option<usize>,
}

impl Shell {
    fn request_redraw_at(&mut self, _: Instant) {
        self.redraw = true;
    }
    fn request_input_method(&mut self, caret: &usize) {
        self.ime_caret = Some(*caret);
    }
}

struct TextInput {
    value: (),
}

impl TextInput {
    fn input_method(&self, state: &State, _: (), value: &()) -> usize {
        let caret_index = match state.cursor.state(value) {
            cursor::State::Index(position) => position,
            cursor::State::Selection { start, end } => start.min(end),
        };
        caret_index
    }
}

mod review {
    use super::*;
    pub struct TextInput { pub value: () }
    impl TextInput { fn input_method(&self, s: &State, l: (), v: &()) -> usize { super::TextInput { value: () }.input_method(s,l,v) } }
    include!("review.rs");
}

mod fixed {
    use super::*;
    include!("fixed.rs");
}

fn main() {
    let input = TextInput { value: () };
    let now = Instant::now();
    println!("focus\tcursor\treview_ime\treview_redraw\tfixed_ime\tfixed_redraw");
    let cases = [
        ("none", "index", None, cursor::State::Index(2)),
        ("window-unfocused", "selection", Some(false), cursor::State::Selection { start: 1, end: 4 }),
        ("window-focused", "index", Some(true), cursor::State::Index(2)),
        ("window-focused", "selection", Some(true), cursor::State::Selection { start: 1, end: 4 }),
        ("window-focused", "reverse-selection", Some(true), cursor::State::Selection { start: 4, end: 1 }),
    ];
    for (focus, cursor, focused, position) in cases {
        let run = |fixed: bool| {
            let mut state = State {
                is_focused: focused.map(|is_window_focused| Focus {
                    updated_at: now - Duration::from_millis(100), now, is_window_focused,
                }),
                cursor: Cursor(position),
            };
            let mut shell = Shell { redraw: false, ime_caret: None };
            if fixed {
                TextInput::redraw(&input, &mut state, (), &mut shell, &now);
            } else {
                review::TextInput::redraw(&review::TextInput { value: () }, &mut state, (), &mut shell, &now);
            }
            (shell.ime_caret.map_or_else(|| "none".into(), |x| x.to_string()), shell.redraw)
        };
        let (review_ime, review_redraw) = run(false);
        let (fixed_ime, fixed_redraw) = run(true);
        println!("{focus}\t{cursor}\t{review_ime}\t{review_redraw}\t{fixed_ime}\t{fixed_redraw}");
    }
}
