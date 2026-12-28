# Reject missing hosts after credentials

[Pull request](https://github.com/servo/rust-url/pull/1194) · [Head source](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs) · [Machine input](model.json) · [Results](../../README.md)

One serial test may call either instrumented function repeatedly. The last at sign is checked for EOF or /, ?, #, and backslash for special schemes. An initial at sign with a valid host returns at 31. Credential serialization is projected away except for the separator. Host parsing may return an error before 8, and a missing host with serialized authority takes 9. Other unlisted operations are opaque.

A box with a double border opens the named phase below. Each number means the program entered that statement. Follow one branch at each fork.

The last at sign determines the host check, including when userinfo is empty.

A missing host after the last at sign exits before host parsing.

Host parsing can fail before the explicit empty-host check.

## Test path

`call*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5[["call"]]
  n3 --> n5
  n5 -->|repeat| n3
  n5 --> stop
  n3 --> stop
```

## scan

`20 21 (19 21)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["20 · Log first at sign"]
  start --> n3
  n5["21 · Remember last at sign"]
  n3 --> n5
  n7(( ))
  n5 --> n7
  n9["19 · Log another at sign"]
  n7 --> n9
  n11["21 · Remember last at sign"]
  n9 --> n11
  n11 -->|repeat| n7
  n11 --> stop
  n7 --> stop
```

## userinfo

`30 | scan (27 | 28 | 31 | 49? 50)`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["30 · Return unchanged input without at sign"]
  start --> n3
  n5[["scan"]]
  start --> n5
  n7["27 · Reject EOF after at sign"]
  n5 --> n7
  n9["28 · Reject delimiter after at sign"]
  n5 --> n9
  n11["31 · Return remaining input after initial at sign"]
  n5 --> n11
  n13(( ))
  n5 --> n13
  n15["49 · Append credential separator"]
  n13 --> n15
  n17["50 · Return parsed userinfo"]
  n15 --> n17
  n13 --> n17
  n3 --> stop
  n7 --> stop
  n9 --> stop
  n11 --> stop
  n17 --> stop
```

## host

`7 (8 (9 | 11 12))?`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["7 · Parse host and port"]
  start --> n3
  n5(( ))
  n3 --> n5
  n7["8 · Check for missing host with authority"]
  n5 --> n7
  n9["9 · Reject empty host"]
  n7 --> n9
  n11["11 · Parse path start"]
  n7 --> n11
  n13["12 · Parse query and fragment"]
  n11 --> n13
  n9 --> stop
  n13 --> stop
  n5 --> stop
```

## authority

`1 2 4 (30 host | scan (27 | 28 | (31 | 49? 50) host))`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["1 · Append first slash"]
  start --> n3
  n5["2 · Append second slash"]
  n3 --> n5
  n7["4 · Parse userinfo"]
  n5 --> n7
  n9["30 · Return unchanged input without at sign"]
  n7 --> n9
  n11[["host"]]
  n9 --> n11
  n13[["scan"]]
  n7 --> n13
  n15["27 · Reject EOF after at sign"]
  n13 --> n15
  n17["28 · Reject delimiter after at sign"]
  n13 --> n17
  n19["31 · Return remaining input after initial at sign"]
  n13 --> n19
  n21(( ))
  n13 --> n21
  n23["49 · Append credential separator"]
  n21 --> n23
  n25["50 · Return parsed userinfo"]
  n23 --> n25
  n21 --> n25
  n28[["host"]]
  n19 --> n28
  n25 --> n28
  n11 --> stop
  n15 --> stop
  n17 --> stop
  n28 --> stop
```

## call

`userinfo | authority`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3[["userinfo"]]
  start --> n3
  n5[["authority"]]
  start --> n5
  n3 --> stop
  n5 --> stop
```

## Anchors

| ID | Label | Source |
|---:|---|---|
| 1 | Append first slash | [after_double_slash · L839](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L839) |
| 2 | Append second slash | [after_double_slash · L840](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L840) |
| 4 | Parse userinfo | [after_double_slash · L843](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L843) |
| 7 | Parse host and port | [after_double_slash · L847](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L847) |
| 8 | Check for missing host with authority | [after_double_slash · L849](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L849) |
| 9 | Reject empty host | [after_double_slash · L850](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L850) |
| 11 | Parse path start | [after_double_slash · L854](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L854) |
| 12 | Parse query and fragment | [after_double_slash · L855](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L855) |
| 19 | Log another at sign | [parse_userinfo · L881](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L881) |
| 20 | Log first at sign | [parse_userinfo · L883](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L883) |
| 21 | Remember last at sign | [parse_userinfo · L885](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L885) |
| 27 | Reject EOF after at sign | [parse_userinfo · L898](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L898) |
| 28 | Reject delimiter after at sign | [parse_userinfo · L905](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L905) |
| 30 | Return unchanged input without at sign | [parse_userinfo · L911](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L911) |
| 31 | Return remaining input after initial at sign | [parse_userinfo · L913](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L913) |
| 49 | Append credential separator | [parse_userinfo · L946](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L946) |
| 50 | Return parsed userinfo | [parse_userinfo · L948](https://github.com/servo/rust-url/blob/a9efa591bd99ea5d9d057487352a0893cab71470/url/src/parser.rs#L948) |
