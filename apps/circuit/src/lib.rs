pub mod cli;
pub mod project;
pub mod web;

mod inspection {
    pub(crate) mod arithmetic;
    pub mod auto;
    pub mod coverage;
    pub mod flow;
    pub mod focus;
    pub mod predicates;
    pub mod reading;
    pub mod review;
    pub mod trace;
}

mod editing {
    pub(crate) mod align;
    pub mod edits;
    pub mod generate;
    pub mod intent;
    pub mod projection;
    pub mod sync;
}

mod verification {
    pub mod native;
    pub mod play;
    pub mod verify;
}

pub use editing::*;
pub use inspection::*;
pub use verification::*;
