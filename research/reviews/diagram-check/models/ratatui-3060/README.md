# Keep the selected list item within padded bounds

[Pull request](https://github.com/ratatui/ratatui/pull/3060) · [Head source](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs) · [Machine input](model.json) · [Results](../../README.md)

One serial test may make successive calls. Selection None exits at 2. The padding iterator tests candidates from 1 through the capped maximum, stopping at the first height above max_height; the failing candidate also calls height. The last passing padding is used, or zero if none pass. The branch at 5 prefers last >= last_visible_index, then first < first_visible_index. Helper entry paths are also allowed for possible callers outside the packet. Calls without probes and effects inside the height sum remain opaque.

A box with a double border opens the named phase below. Each number means the program entered that statement. Follow one branch at each fork.

## Test path

`(apply | padding | height | bounds)*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3(( ))
  start --> n3
  n5[["apply"]]
  n3 --> n5
  n7[["padding"]]
  n3 --> n7
  n9[["height"]]
  n3 --> n9
  n11[["bounds"]]
  n3 --> n11
  n5 -->|repeat| n3
  n7 -->|repeat| n3
  n9 -->|repeat| n3
  n11 -->|repeat| n3
  n5 --> stop
  n7 --> stop
  n9 --> stop
  n11 --> stop
  n3 --> stop
```

## bounds

`13 14 15 16`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["13 · Compute last valid index"]
  start --> n3
  n5["14 · Saturating subtraction for first index"]
  n3 --> n5
  n7["15 · Saturating addition and clamp for last index"]
  n5 --> n7
  n9["16 · Return the bounds"]
  n7 --> n9
  n9 --> stop
```

## height

`11 bounds 12`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["11 · Compute bounds for a candidate padding"]
  start --> n3
  n5[["bounds"]]
  n3 --> n5
  n7["12 · Sum item heights within the bounds"]
  n5 --> n7
  n7 --> stop
```

## padding

`9 10 height*`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["9 · Cap requested padding at the item count"]
  start --> n3
  n5["10 · Enter the padding iterator"]
  n3 --> n5
  n7(( ))
  n5 --> n7
  n9[["height"]]
  n7 --> n9
  n9 -->|repeat| n7
  n9 --> stop
  n7 --> stop
```

## apply

`1 2 (3 padding 4 bounds 5 (6 | 7 | 8))?`

```mermaid
flowchart TD
  start([Start])
  stop([End])
  n3["1 · Compute last valid index with saturating subtraction"]
  start --> n3
  n5["2 · Return None for no selection, otherwise clamp selection"]
  n3 --> n5
  n7(( ))
  n5 --> n7
  n9["3 · Find padding that fits"]
  n7 --> n9
  n11[["padding"]]
  n9 --> n11
  n13["4 · Compute bounds for the chosen padding"]
  n11 --> n13
  n15[["bounds"]]
  n13 --> n15
  n17["5 · Choose the offset using the visible bounds"]
  n15 --> n17
  n19["6 · Return the padded last index when it reaches the last visible index"]
  n17 --> n19
  n21["7 · Return the padded first index when it precedes the first visible index"]
  n17 --> n21
  n23["8 · Return the selected index when neither condition holds"]
  n17 --> n23
  n19 --> stop
  n21 --> stop
  n23 --> stop
  n7 --> stop
```

## Anchors

| ID | Label | Source |
|---:|---|---|
| 1 | Compute last valid index with saturating subtraction | [apply_scroll_padding_to_selected_index · L223](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L223) |
| 2 | Return None for no selection, otherwise clamp selection | [apply_scroll_padding_to_selected_index · L224](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L224) |
| 3 | Find padding that fits | [apply_scroll_padding_to_selected_index · L226](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L226) |
| 4 | Compute bounds for the chosen padding | [apply_scroll_padding_to_selected_index · L227](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L227) |
| 5 | Choose the offset using the visible bounds | [apply_scroll_padding_to_selected_index · L229](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L229) |
| 6 | Return the padded last index when it reaches the last visible index | [apply_scroll_padding_to_selected_index · L230](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L230) |
| 7 | Return the padded first index when it precedes the first visible index | [apply_scroll_padding_to_selected_index · L232](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L232) |
| 8 | Return the selected index when neither condition holds | [apply_scroll_padding_to_selected_index · L234](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L234) |
| 9 | Cap requested padding at the item count | [largest_padding_that_fits · L241](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L241) |
| 10 | Enter the padding iterator | [largest_padding_that_fits · L242](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L242) |
| 11 | Compute bounds for a candidate padding | [padded_height · L250](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L250) |
| 12 | Sum item heights within the bounds | [padded_height · L251](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L251) |
| 13 | Compute last valid index | [padded_bounds · L257](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L257) |
| 14 | Saturating subtraction for first index | [padded_bounds · L258](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L258) |
| 15 | Saturating addition and clamp for last index | [padded_bounds · L259](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L259) |
| 16 | Return the bounds | [padded_bounds · L260](https://github.com/ratatui/ratatui/blob/afac2cdd99ce1025e946af0308c16b23d3a7505d/ratatui-widgets/src/list/rendering.rs#L260) |
