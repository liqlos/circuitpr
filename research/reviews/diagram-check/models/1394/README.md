# Reuse a regex parser

[Pull request](https://github.com/rust-lang/regex/pull/1394) · [Head source](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs) · [Machine input](model.json) · [Results](../../README.md)

Serial invocations. Reset may also be reached from other callers. The public entry calls the internal parse. At each iteration the end check breaks only at EOF; otherwise character dispatch may select a probed arm or an unprobed arm. A bracketed class is appended only after successful parsing. Fallible operations may return early, including unprobed arms; finishing the group and checking nesting can also fail. Calls without probes and their effects remain opaque.

A box with a double border opens the named phase below. Each number means the program entered that statement. Follow one branch at each fork.

## Test path

`(reset | call)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5[["reset"]]
  n3 --> n5
  n7[["call"]]
  n3 --> n7
  n5 -->|repeat| n3
  n7 -->|repeat| n3
  n5 --> stop
  n7 --> stop
  n3 --> stop
```

## reset

`2 3 4 5 6 7 8 9`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["2 · Reset position to the start"]
  start --> n3
  n5["3 · Reset capture index"]
  n3 --> n5
  n7["4 · Restore initial whitespace setting"]
  n5 --> n7
  n9["5 · Clear comments"]
  n7 --> n9
  n11["6 · Clear group stack"]
  n9 --> n11
  n13["7 · Clear class stack"]
  n11 --> n13
  n15["8 · Clear capture names"]
  n13 --> n15
  n17["9 · Clear scratch buffer"]
  n15 --> n17
  n17 --> stop
```

## step

`13 14 16`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["13 · Skip whitespace"]
  start --> n3
  n5["14 · Check end of input"]
  n3 --> n5
  n7["16 · Dispatch on current character"]
  n5 --> n7
  n7 --> stop
```

## arm

`(17 18 | 19 | 20 | 21 | 22)?`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5["17 · Parse bracketed class"]
  n3 --> n5
  n7["18 · Append parsed class"]
  n5 --> n7
  n9["19 · Parse zero-or-one repetition"]
  n3 --> n9
  n11["20 · Parse zero-or-more repetition"]
  n3 --> n11
  n13["21 · Parse one-or-more repetition"]
  n3 --> n13
  n15["22 · Parse counted repetition"]
  n3 --> n15
  n7 --> stop
  n9 --> stop
  n11 --> stop
  n13 --> stop
  n15 --> stop
  n3 --> stop
```

## scan

`(step arm)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5[["step"]]
  n3 --> n5
  n7[["arm"]]
  n5 --> n7
  n7 -->|repeat| n3
  n7 --> stop
  n3 --> stop
```

## failure

`step (17 | 19 | 20 | 21 | 22)?`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3[["step"]]
  start --> n3
  n5(( ))
  n3 --> n5
  n7["17 · Parse bracketed class"]
  n5 --> n7
  n9["19 · Parse zero-or-one repetition"]
  n5 --> n9
  n11["20 · Parse zero-or-more repetition"]
  n5 --> n11
  n13["21 · Parse one-or-more repetition"]
  n5 --> n13
  n15["22 · Parse counted repetition"]
  n5 --> n15
  n7 --> stop
  n9 --> stop
  n11 --> stop
  n13 --> stop
  n15 --> stop
  n5 --> stop
```

## finish

`13 14 15 23 (24 25?)?`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["13 · Skip whitespace"]
  start --> n3
  n5["14 · Check end of input"]
  n3 --> n5
  n7["15 · Break at end of input"]
  n5 --> n7
  n9["23 · Finish outstanding group"]
  n7 --> n9
  n11(( ))
  n9 --> n11
  n13["24 · Check nesting limit"]
  n11 --> n13
  n15(( ))
  n13 --> n15
  n17["25 · Construct result and take comments"]
  n15 --> n17
  n17 --> stop
  n15 --> stop
  n11 --> stop
```

## parse

`10 reset 11 12 scan (failure | finish)`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["10 · Reset before parsing"]
  start --> n3
  n5[["reset"]]
  n3 --> n5
  n7["11 · Initialize concatenation"]
  n5 --> n7
  n9["12 · Enter parse loop"]
  n7 --> n9
  n11[["scan"]]
  n9 --> n11
  n13[["failure"]]
  n11 --> n13
  n15[["finish"]]
  n11 --> n15
  n13 --> stop
  n15 --> stop
```

## call

`1? parse`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5["1 · Enter public parse with comments"]
  n3 --> n5
  n7[["parse"]]
  n5 --> n7
  n3 --> n7
  n7 --> stop
```

## Anchors

| ID | Label | Source |
|---:|---|---|
| 1 | Enter public parse with comments | [parse_with_comments · L372](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L372) |
| 2 | Reset position to the start | [reset · L383](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L383) |
| 3 | Reset capture index | [reset · L384](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L384) |
| 4 | Restore initial whitespace setting | [reset · L385](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L385) |
| 5 | Clear comments | [reset · L386](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L386) |
| 6 | Clear group stack | [reset · L387](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L387) |
| 7 | Clear class stack | [reset · L388](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L388) |
| 8 | Clear capture names | [reset · L389](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L389) |
| 9 | Clear scratch buffer | [reset · L390](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L390) |
| 10 | Reset before parsing | [parse_with_comments · L987](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L987) |
| 11 | Initialize concatenation | [parse_with_comments · L988](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L988) |
| 12 | Enter parse loop | [parse_with_comments · L989](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L989) |
| 13 | Skip whitespace | [parse_with_comments · L990](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L990) |
| 14 | Check end of input | [parse_with_comments · L991](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L991) |
| 15 | Break at end of input | [parse_with_comments · L992](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L992) |
| 16 | Dispatch on current character | [parse_with_comments · L994](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L994) |
| 17 | Parse bracketed class | [parse_with_comments · L999](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L999) |
| 18 | Append parsed class | [parse_with_comments · L1000](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1000) |
| 19 | Parse zero-or-one repetition | [parse_with_comments · L1003](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1003) |
| 20 | Parse zero-or-more repetition | [parse_with_comments · L1009](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1009) |
| 21 | Parse one-or-more repetition | [parse_with_comments · L1015](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1015) |
| 22 | Parse counted repetition | [parse_with_comments · L1021](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1021) |
| 23 | Finish outstanding group | [parse_with_comments · L1026](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1026) |
| 24 | Check nesting limit | [parse_with_comments · L1027](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1027) |
| 25 | Construct result and take comments | [parse_with_comments · L1028](https://github.com/rust-lang/regex/blob/af91fe136bc59cc5eec826980b467a43ff143e0c/regex-syntax/src/ast/parse.rs#L1028) |
