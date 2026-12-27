use std::io::{self, BufRead};
use std::marker::PhantomData;
use std::sync::{Mutex, atomic::{AtomicU8, Ordering}};

#[derive(Debug)]
enum IOError { Overrun, Underrun, UnderrunNack, Terminated, InvalidStart, SdrParity, HdrParity, HdrDdrCrc, TE0TE1, Overread, Overwrite, Other }
enum SdmactrlDmatb { NotUsed }
enum SctrlEvent { NormalMode }
struct Info(Mutex<State>);
struct State { fifo: usize, warn: u32, flushes: usize, stops: usize, normal: bool }
struct Reg<'a>(&'a Info, u8);
struct W(u32, bool, bool);
impl W {
    fn set_dmatb(&mut self, _: SdmactrlDmatb) {}
    fn set_event(&mut self, _: SctrlEvent) { self.2 = true; }
    fn set_flushtb(&mut self, b: bool) { self.1 = b; }
    fn set_errwarn(&mut self, _: bool) {}
    fn set_stop(&mut self, _: bool) {}
    fn errwarn(&self) -> bool { self.0 != 0 }
    fn orun(&self) -> bool { self.0 & 1 != 0 }
    fn urun(&self) -> bool { self.0 & 2 != 0 }
    fn urunnack(&self) -> bool { self.0 & 4 != 0 }
    fn term(&self) -> bool { self.0 & 8 != 0 }
    fn invstart(&self) -> bool { self.0 & 16 != 0 }
    fn spar(&self) -> bool { false }
    fn hpar(&self) -> bool { false }
    fn hcrc(&self) -> bool { false }
    fn s0s1(&self) -> bool { false }
    fn oread(&self) -> bool { self.0 & 32 != 0 }
    fn owrite(&self) -> bool { false }
}
impl Info {
    fn regs(&self) -> &Self { self }
    fn sdmactrl(&self) -> Reg<'_> { Reg(self, 0) }
    fn sctrl(&self) -> Reg<'_> { Reg(self, 1) }
    fn sdatactrl(&self) -> Reg<'_> { Reg(self, 2) }
    fn sstatus(&self) -> Reg<'_> { Reg(self, 3) }
    fn serrwarn(&self) -> Reg<'_> { Reg(self, 4) }
    fn sintset(&self) -> Reg<'_> { Reg(self, 5) }
}
impl Reg<'_> {
    fn read(&self) -> W { W(self.0.0.lock().unwrap().warn, false, false) }
    fn modify(&self, f: impl FnOnce(&mut W)) { self.write(f); }
    fn write(&self, f: impl FnOnce(&mut W)) {
        let mut w = W(0, false, false);
        f(&mut w);
        let mut s = self.0.0.lock().unwrap();
        if self.1 == 2 && w.1 { s.fifo = 0; s.flushes += 1; }
        if self.1 == 1 && w.2 { s.normal = true; }
        if self.1 == 4 { s.warn &= !w.0; }
    }
}
struct DmaChannel<'a>(&'a Info, PhantomData<&'a ()>);
impl DmaChannel<'_> {
    fn stop(&mut self) { self.0.0.lock().unwrap().stops += 1; }
}
struct BbqState { stop_seq: AtomicU8 }
struct I3c { info: &'static Info }
impl I3c {
    @@PREFLUSH@@
}

@@GUARD@@

@@CHECK@@

fn wait_ready(info: &'static Info, bbq_state: &BbqState, stop_seq_pre: u8) -> bool {
    @@WAIT@@
}

fn finish(mut guard: TxDmaGuard<'_>, info: &'static Info, force: bool) -> Result<(), IOError> {
    if force {
        drop(guard);
        return match check_status(info) {
            Ok(()) | Err(IOError::Terminated) => Ok(()),
            Err(e) => Err(e),
        };
    }
    @@FINISH@@
}

fn main() {
    for line in io::stdin().lock().lines() {
        let line = line.unwrap();
        let a: Vec<_> = line.split_whitespace().collect();
        let warn = match a[0] {
            "ok" => 0, "term" => 8, "fatal" => 2, "both" => 10,
            "term_invalid" => 24, "term_overread" => 40, _ => panic!()
        };
        let fifo: usize = a[1].parse().unwrap();
        let seq: u8 = a[2].parse().unwrap();
        let pre: u8 = a[3].parse().unwrap();
        let mode: u8 = a[4].parse().unwrap();
        let info: &'static Info = Box::leak(Box::new(Info(Mutex::new(State { fifo, warn, flushes: 0, stops: 0, normal: false }))));
        let ready = wait_ready(info, &BbqState { stop_seq: AtomicU8::new(seq) }, pre);
        if mode == 3 { I3c { info }.flush_tx_fifo(); }
        let mut guard = TxDmaGuard::new(DmaChannel(info, PhantomData), info);
        let result = if mode == 2 {
            drop(guard);
            Err(IOError::Other)
        } else {
            guard.complete_dma();
            finish(guard, info, mode == 1)
        };
        let s = info.0.lock().unwrap();
        println!("{}\t{}\t{}\t{}\t{}\t{}", ready, result.is_ok(), s.fifo, s.flushes, s.stops, s.normal);
    }
}
