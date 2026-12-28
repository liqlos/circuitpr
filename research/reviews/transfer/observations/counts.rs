extern crate std;
use self::std::{cell::RefCell, collections::BTreeMap, vec::Vec};

#[derive(Default)]
struct Frame {
    entry: usize,
    ordinal: usize,
    children: BTreeMap<usize, usize>,
}

std::thread_local! {
    static STATE: RefCell<(BTreeMap<usize,usize>, Vec<Frame>)> = RefCell::default();
}

pub(crate) fn enter(id: usize) {
    STATE.with(|state| {
        let (seen, stack) = &mut *state.borrow_mut();
        if let Some(parent) = stack.last_mut() {
            *parent.children.entry(id).or_default() += 1;
        }
        let ordinal = seen.entry(id).or_default();
        stack.push(Frame {
            entry: id,
            ordinal: *ordinal,
            children: BTreeMap::new(),
        });
        *ordinal += 1;
    });
}

pub(crate) fn leave(id: usize) {
    STATE.with(|state| {
        let frame = state.borrow_mut().1.pop().unwrap();
        assert_eq!(frame.entry, id);
        std::eprintln!("COUNT:{}:{}:{:?}", id, frame.ordinal, frame.children);
    });
}
