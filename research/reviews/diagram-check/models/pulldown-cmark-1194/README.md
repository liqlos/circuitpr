# Recognize table delimiter rows

[Pull request](https://github.com/pulldown-cmark/pulldown-cmark/pull/1194) · [Head source](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs) · [Machine input](model.json) · [Results](../../README.md)

Serial probes across any number of calls. Token conversion can fail at 10 before 11. State and token determine finish and feed branches. A pipe resets the cell before finishing the old one. A successful trailing cell appends without probe 35, which belongs only to the pipe branch. The loop may exhaust without a line ending. Found-pipe and column guards determine valid end branches. Standalone helper paths cover other callers.

A box with a double border opens the named phase below. Each number means the program entered that statement. Follow one branch at each fork.

## Test path

`(scan | finish | feed)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5[["scan"]]
  n3 --> n5
  n7[["finish"]]
  n3 --> n7
  n9[["feed"]]
  n3 --> n9
  n5 -->|repeat| n3
  n7 -->|repeat| n3
  n9 -->|repeat| n3
  n5 --> stop
  n7 --> stop
  n9 --> stop
  n3 --> stop
```

## finish

`1 (2 | 3 | 4 | 5 | 6 | 7 | 8 | 9)`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["1 · Inspect cell state at finish"]
  start --> n3
  n5["2 · Return empty cell"]
  n3 --> n5
  n7["3 · Return left alignment"]
  n3 --> n7
  n9["4 · Return left alignment after whitespace"]
  n3 --> n9
  n11["5 · Return right alignment"]
  n3 --> n11
  n13["6 · Return center alignment"]
  n3 --> n13
  n15["7 · Return unaligned cell"]
  n3 --> n15
  n17["8 · Return unaligned cell after whitespace"]
  n3 --> n17
  n19["9 · Reject colon without hyphen"]
  n3 --> n19
  n5 --> stop
  n7 --> stop
  n9 --> stop
  n11 --> stop
  n13 --> stop
  n15 --> stop
  n17 --> stop
  n19 --> stop
```

## accepted

`10 11 15 16`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["10 · Convert byte to delimiter token"]
  start --> n3
  n5["11 · Inspect token and cell state"]
  n3 --> n5
  n7["15 · Store next cell state"]
  n5 --> n7
  n9["16 · Return successful byte feed"]
  n7 --> n9
  n9 --> stop
```

## rejected

`10 (11 (12 | 13 | 14))?`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["10 · Convert byte to delimiter token"]
  start --> n3
  n5(( ))
  n3 --> n5
  n7["11 · Inspect token and cell state"]
  n5 --> n7
  n9["12 · Reject whitespace after bare colon"]
  n7 --> n9
  n11["13 · Reject misplaced hyphen"]
  n7 --> n11
  n13["14 · Reject misplaced colon"]
  n7 --> n13
  n9 --> stop
  n11 --> stop
  n13 --> stop
  n5 --> stop
```

## feed

`accepted | rejected`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3[["accepted"]]
  start --> n3
  n5[["rejected"]]
  start --> n5
  n3 --> stop
  n5 --> stop
```

## next

`27 30 (31 32 33 34 finish 35 36 37 | 40 accepted 42)`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["27 · Check for line ending"]
  start --> n3
  n5["30 · Check for pipe"]
  n3 --> n5
  n7["31 · Record pipe"]
  n5 --> n7
  n9["32 · Create next cell"]
  n7 --> n9
  n11["33 · Replace current cell"]
  n9 --> n11
  n13["34 · Finish cell at pipe"]
  n11 --> n13
  n15[["finish"]]
  n13 --> n15
  n17["35 · Append alignment at pipe"]
  n15 --> n17
  n19["36 · Advance past pipe"]
  n17 --> n19
  n21["37 · Continue byte loop"]
  n19 --> n21
  n23["40 · Feed byte and check for error"]
  n5 --> n23
  n25[["accepted"]]
  n23 --> n25
  n27["42 · Advance past byte"]
  n25 --> n27
  n21 --> stop
  n27 --> stop
```

## stop

`27 28 29`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["27 · Check for line ending"]
  start --> n3
  n5["28 · Advance past line ending"]
  n3 --> n5
  n7["29 · Leave loop at line ending"]
  n5 --> n7
  n7 --> stop
```

## fail

`27 30 (31 32 33 34 finish (38 | 39) | 40 rejected 41)`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["27 · Check for line ending"]
  start --> n3
  n5["30 · Check for pipe"]
  n3 --> n5
  n7["31 · Record pipe"]
  n5 --> n7
  n9["32 · Create next cell"]
  n7 --> n9
  n11["33 · Replace current cell"]
  n9 --> n11
  n13["34 · Finish cell at pipe"]
  n11 --> n13
  n15[["finish"]]
  n13 --> n15
  n17["38 · Reject empty cell at pipe"]
  n15 --> n17
  n19["39 · Reject invalid cell at pipe"]
  n15 --> n19
  n21["40 · Feed byte and check for error"]
  n5 --> n21
  n23[["rejected"]]
  n21 --> n23
  n25["41 · Reject invalid byte or transition"]
  n23 --> n25
  n17 --> stop
  n19 --> stop
  n25 --> stop
```

## end

`43 (44 | 45 finish (49 | 46 (47 | 49) | 48))`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["43 · Check whether any pipe was found"]
  start --> n3
  n5["44 · Reject row without pipe"]
  n3 --> n5
  n7["45 · Finish trailing cell"]
  n3 --> n7
  n9[["finish"]]
  n7 --> n9
  n11["49 · Return consumed length and columns"]
  n9 --> n11
  n13["46 · Check whether columns are empty"]
  n9 --> n13
  n15["47 · Reject row without columns"]
  n13 --> n15
  n17["49 · Return consumed length and columns"]
  n13 --> n17
  n19["48 · Reject invalid trailing cell"]
  n9 --> n19
  n5 --> stop
  n11 --> stop
  n15 --> stop
  n17 --> stop
  n19 --> stop
```

## scan

`17 18 (19 | 20 21 22 (23 24)? 25 26 next* (fail | stop end | end))`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["17 · Calculate indentation"]
  start --> n3
  n5["18 · Check indentation and input length"]
  n3 --> n5
  n7["19 · Reject invalid start"]
  n5 --> n7
  n9["20 · Initialize columns"]
  n5 --> n9
  n11["21 · Initialize pipe flag"]
  n9 --> n11
  n13["22 · Check for leading pipe"]
  n11 --> n13
  n15(( ))
  n13 --> n15
  n17["23 · Advance past leading pipe"]
  n15 --> n17
  n19["24 · Record leading pipe"]
  n17 --> n19
  n21["25 · Initialize delimiter cell"]
  n19 --> n21
  n15 --> n21
  n24["26 · Enter byte loop"]
  n21 --> n24
  n26(( ))
  n24 --> n26
  n28[["next"]]
  n26 --> n28
  n28 -->|repeat| n26
  n31[["fail"]]
  n28 --> n31
  n26 --> n31
  n34[["stop"]]
  n28 --> n34
  n26 --> n34
  n37[["end"]]
  n34 --> n37
  n39[["end"]]
  n28 --> n39
  n26 --> n39
  n7 --> stop
  n31 --> stop
  n37 --> stop
  n39 --> stop
```

## Anchors

| ID | Label | Source |
|---:|---|---|
| 1 | Inspect cell state at finish | [finish · L785](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L785) |
| 2 | Return empty cell | [finish · L786](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L786) |
| 3 | Return left alignment | [finish · L787](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L787) |
| 4 | Return left alignment after whitespace | [finish · L788](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L788) |
| 5 | Return right alignment | [finish · L789](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L789) |
| 6 | Return center alignment | [finish · L790](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L790) |
| 7 | Return unaligned cell | [finish · L791](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L791) |
| 8 | Return unaligned cell after whitespace | [finish · L792](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L792) |
| 9 | Reject colon without hyphen | [finish · L793](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L793) |
| 10 | Convert byte to delimiter token | [feed_byte · L809](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L809) |
| 11 | Inspect token and cell state | [feed_byte · L810](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L810) |
| 12 | Reject whitespace after bare colon | [feed_byte · L820](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L820) |
| 13 | Reject misplaced hyphen | [feed_byte · L833](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L833) |
| 14 | Reject misplaced colon | [feed_byte · L849](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L849) |
| 15 | Store next cell state | [feed_byte · L853](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L853) |
| 16 | Return successful byte feed | [feed_byte · L854](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L854) |
| 17 | Calculate indentation | [scan_table_head · L861](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L861) |
| 18 | Check indentation and input length | [scan_table_head · L862](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L862) |
| 19 | Reject invalid start | [scan_table_head · L863](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L863) |
| 20 | Initialize columns | [scan_table_head · L866](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L866) |
| 21 | Initialize pipe flag | [scan_table_head · L867](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L867) |
| 22 | Check for leading pipe | [scan_table_head · L869](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L869) |
| 23 | Advance past leading pipe | [scan_table_head · L870](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L870) |
| 24 | Record leading pipe | [scan_table_head · L871](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L871) |
| 25 | Initialize delimiter cell | [scan_table_head · L874](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L874) |
| 26 | Enter byte loop | [scan_table_head · L876](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L876) |
| 27 | Check for line ending | [scan_table_head · L877](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L877) |
| 28 | Advance past line ending | [scan_table_head · L878](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L878) |
| 29 | Leave loop at line ending | [scan_table_head · L879](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L879) |
| 30 | Check for pipe | [scan_table_head · L882](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L882) |
| 31 | Record pipe | [scan_table_head · L883](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L883) |
| 32 | Create next cell | [scan_table_head · L884](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L884) |
| 33 | Replace current cell | [scan_table_head · L885](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L885) |
| 34 | Finish cell at pipe | [scan_table_head · L886](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L886) |
| 35 | Append alignment at pipe | [scan_table_head · L888](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L888) |
| 36 | Advance past pipe | [scan_table_head · L889](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L889) |
| 37 | Continue byte loop | [scan_table_head · L890](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L890) |
| 38 | Reject empty cell at pipe | [scan_table_head · L894](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L894) |
| 39 | Reject invalid cell at pipe | [scan_table_head · L896](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L896) |
| 40 | Feed byte and check for error | [scan_table_head · L900](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L900) |
| 41 | Reject invalid byte or transition | [scan_table_head · L902](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L902) |
| 42 | Advance past byte | [scan_table_head · L905](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L905) |
| 43 | Check whether any pipe was found | [scan_table_head · L908](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L908) |
| 44 | Reject row without pipe | [scan_table_head · L910](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L910) |
| 45 | Finish trailing cell | [scan_table_head · L914](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L914) |
| 46 | Check whether columns are empty | [scan_table_head · L917](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L917) |
| 47 | Reject row without columns | [scan_table_head · L919](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L919) |
| 48 | Reject invalid trailing cell | [scan_table_head · L922](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L922) |
| 49 | Return consumed length and columns | [scan_table_head · L925](https://github.com/pulldown-cmark/pulldown-cmark/blob/91a024f1fb35a57c838dbb18b89f4b96300bd6b6/pulldown-cmark/src/scanners.rs#L925) |
