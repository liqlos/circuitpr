# Remove overrides and start an argument

[Pull request](https://github.com/clap-rs/clap/pull/6575) · [Head source](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs) · [Machine input](model.json) · [Results](../../README.md)

Each loop entry fires once, including for an empty loop. At 7, collection occurs only when the argument overrides the current ID and is present in the matcher. The command-line branch calls remove before starting the argument. Groups are processed only for explicit sources. The helper may also have callers outside this packet. Debug statements and other low-level details are omitted.

A box with a double border opens the named phase below. Each number means the program entered that statement. Follow one branch at each fork.

## Test path

`(remove | start)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5[["remove"]]
  n3 --> n5
  n7[["start"]]
  n3 --> n7
  n5 -->|repeat| n3
  n7 -->|repeat| n3
  n5 --> stop
  n7 --> stop
  n3 --> stop
```

## remove

`2 (4)* 5 6 (7 8?)* 9 (11)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["2 · Enter loop over declared overrides"]
  start --> n3
  n5(( ))
  n3 --> n5
  n7["4 · Remove declared override from matcher"]
  n5 --> n7
  n7 -->|repeat| n5
  n10["5 · Create list of matched overriders"]
  n7 --> n10
  n5 --> n10
  n13["6 · Enter loop over command arguments"]
  n10 --> n13
  n15(( ))
  n13 --> n15
  n17["7 · Check whether argument overrides this argument and is matched"]
  n15 --> n17
  n19(( ))
  n17 --> n19
  n21["8 · Collect qualifying overrider"]
  n19 --> n21
  n21 -->|repeat| n15
  n19 -->|repeat| n15
  n25["9 · Enter loop over collected overriders"]
  n21 --> n25
  n19 --> n25
  n15 --> n25
  n29(( ))
  n25 --> n29
  n31["11 · Remove collected overrider from matcher"]
  n29 --> n31
  n31 -->|repeat| n29
  n31 --> stop
  n29 --> stop
```

## groups

`16 (17 18)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["16 · Enter loop over argument groups"]
  start --> n3
  n5(( ))
  n3 --> n5
  n7["17 · Start custom group in matcher"]
  n5 --> n7
  n9["18 · Add argument ID as group value"]
  n7 --> n9
  n9 -->|repeat| n5
  n9 --> stop
  n5 --> stop
```

## start

`12 (13 remove)? 14 15 groups?`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["12 · Check whether source is command line"]
  start --> n3
  n5(( ))
  n3 --> n5
  n7["13 · Remove overrides for command-line occurrence"]
  n5 --> n7
  n9[["remove"]]
  n7 --> n9
  n11["14 · Start custom argument in matcher"]
  n9 --> n11
  n5 --> n11
  n14["15 · Check whether source is explicit"]
  n11 --> n14
  n16(( ))
  n14 --> n16
  n18[["groups"]]
  n16 --> n18
  n18 --> stop
  n16 --> stop
```

## Anchors

| ID | Label | Source |
|---:|---|---|
| 2 | Enter loop over declared overrides | [remove_overrides · L1392](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1392) |
| 4 | Remove declared override from matcher | [remove_overrides · L1394](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1394) |
| 5 | Create list of matched overriders | [remove_overrides · L1398](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1398) |
| 6 | Enter loop over command arguments | [remove_overrides · L1399](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1399) |
| 7 | Check whether argument overrides this argument and is matched | [remove_overrides · L1400](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1400) |
| 8 | Collect qualifying overrider | [remove_overrides · L1401](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1401) |
| 9 | Enter loop over collected overriders | [remove_overrides · L1404](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1404) |
| 11 | Remove collected overrider from matcher | [remove_overrides · L1406](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1406) |
| 12 | Check whether source is command line | [start_custom_arg · L1531](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1531) |
| 13 | Remove overrides for command-line occurrence | [start_custom_arg · L1533](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1533) |
| 14 | Start custom argument in matcher | [start_custom_arg · L1535](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1535) |
| 15 | Check whether source is explicit | [start_custom_arg · L1536](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1536) |
| 16 | Enter loop over argument groups | [start_custom_arg · L1537](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1537) |
| 17 | Start custom group in matcher | [start_custom_arg · L1538](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1538) |
| 18 | Add argument ID as group value | [start_custom_arg · L1539](https://github.com/clap-rs/clap/blob/034ed9f513f34044bb8bac3f310fccbdb232166b/clap_builder/src/parser/parser.rs#L1539) |
