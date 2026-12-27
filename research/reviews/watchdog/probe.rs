use std::hint::black_box;
use std::panic::catch_unwind;

macro_rules! fixture {
    ($name:ident, $frequency:literal) => {
        mod $name {
            use super::*;
            const LSI_FREQ: (u32,) = ($frequency,);
            mod before {
                use super::LSI_FREQ;
                /* BEFORE */
                pub fn cap(p: u16) -> u32 { get_timeout_us(p, MAX_RL) }
                pub fn compute(p: u16, t: u32) -> u16 { reload_value(p, t) }
            }
            mod after {
                use super::LSI_FREQ;
                /* AFTER */
                pub fn cap(p: u16) -> u32 { get_timeout_us(p, MAX_RL) }
                pub fn compute(p: u16, t: u32) -> u16 { reload_value(p, t) }
            }

            pub fn run() {
                let mut start = 0;
                let mut differences = 0;
                let mut before_zero = String::new();
                for power in 2..=8 {
                    let p = 2u16.pow(power);
                    let end = before::cap(p);
                    assert_eq!(end, after::cap(p));
                    for t in start..=end {
                        let before = catch_unwind(|| before::compute(p, black_box(t))).ok();
                        let after = after::compute(p, black_box(t));
                        let ticks = u64::from(t / u32::from(p)) * $frequency / 1_000_000;
                        assert_eq!(u64::from(after), ticks.saturating_sub(1));
                        if ticks == 0 {
                            assert_eq!(t, differences);
                            assert_eq!(p, 4);
                            assert_eq!(before, if cfg!(checks="yes") { None } else { Some(u16::MAX) });
                            before_zero = before.map_or_else(|| "Паника".into(), |x| x.to_string());
                            differences += 1;
                        } else {
                            assert_eq!(before, Some(after));
                        }
                    }
                    start = end + 1;
                }
                println!("{} {} {} {} 0", $frequency, start - 1, differences, before_zero);
            }
        }
    }
}

fixture!(standard, 32_000);
fixture!(other, 40_000);

fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for x in 0..=u16::MAX {
        let before = catch_unwind(|| black_box(x) - 1).ok();
        let after = black_box(x).saturating_sub(1);
        assert_eq!(before != Some(after), x == 0);
        if x == 0 {
            assert_eq!(before, if cfg!(checks="yes") { None } else { Some(u16::MAX) });
            assert_eq!(after, 0);
        }
    }
    standard::run();
    other::run();
}
