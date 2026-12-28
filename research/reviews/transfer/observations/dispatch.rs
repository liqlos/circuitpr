#![allow(dead_code)]

#[inline(never)]
fn __circuit_hit_1() {
    std::hint::black_box(1);
}
#[inline(never)]
fn __circuit_hit_2() {
    std::hint::black_box(2);
}
#[inline(never)]
fn __circuit_hit_3() {
    std::hint::black_box(3);
}
#[inline(never)]
fn __circuit_hit_4() {
    std::hint::black_box(4);
}
#[inline(never)]
fn __circuit_hit_5() {
    std::hint::black_box(5);
}

trait Select {
    fn pick(&self) -> bool;
}

pub struct Red;
pub struct Blue;

impl Select for Red {
    fn pick(&self) -> bool {
        __circuit_hit_2();
        true
    }
}

impl Select for Blue {
    fn pick(&self) -> bool {
        __circuit_hit_3();
        false
    }
}

fn via<T: Select>(item: T) -> bool {
    item.pick()
}

pub fn palette() -> bool {
    __circuit_hit_1();
    let first = via(Red);
    let second = via(Blue);
    first && !second
}

#[inline(never)]
fn remembered() {
    __circuit_hit_5();
}

#[inline(never)]
fn make() -> fn() {
    remembered
}

unsafe extern "C" {
    fn consume(receive: fn());
}

pub fn enqueue() {
    __circuit_hit_4();
    let callback = make();
    unsafe { consume(callback) }
}
