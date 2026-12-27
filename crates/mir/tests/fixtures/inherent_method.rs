pub struct RxDroppedCount {
    pub fifo: u32,
    pub software: u32,
}

impl RxDroppedCount {
    pub fn total(&self) -> u32 { self.fifo + self.software }
    pub fn doubled(x: u32) -> u32 { x + x }
}

pub struct Other {
    pub count: u32,
}

impl Other {
    pub fn total(&self) -> u32 { self.count }
}

pub struct Pair(pub u16, pub u32);
impl Pair {
    pub fn second(&self) -> u32 { self.1 }
}

pub mod flexcan {
    pub mod classic {
        pub mod asynchronous {
            #[cfg_attr(any(), derive(Debug))]
            pub struct RxDroppedCount {
                pub hardware: u32,
                pub software: u32,
            }
            impl RxDroppedCount {
                pub fn total(&self) -> u32 { self.hardware + self.software }
            }
        }
    }
}
