# Throughput and review in public Rust projects

How did PR volume and review activity change over comparable windows? The [main results](#main-sample-results) cover public Rust projects. Later sections follow revisions through to the last recorded review.

## Method before data collection

The sample covers public PRs created October 1–14 UTC in 2024, 2025 and 2026 in eight Rust projects. Projects were selected for variety. Equal-length windows reduce seasonal effects.

Count PRs and distinct visible authors using GitHub Search, separating bots. Split searches above 1,000 results by day and check counts against totalCount. For size and reviews, select up to 30 PRs evenly by creation order, including endpoints. Break ties by PR number. Size is additions plus deletions at collection, often after revisions.

Formal reviews exclude issue comments and chat. Time to first review runs from creation to the first submitted review by another visible human. Exclude bots, flag unknown accounts and possible truncation after 50 reviews. Alternating review and commit dates approximate rereview rounds. Commit dates may differ from push times. Open-at-window-end counts cover new PRs only. Reopening and hidden events may distort them.

Data were collected in December 2026. Window-end review shares allow unequal waiting times. Samples are small and project policies and releases affect activity. Code style cannot establish AI authorship. Published data omit user names.

A second comparison measures first human review within 24 hours and seven days of creation. Missing reviews may reflect drafts, withdrawal or quick closure.

## Additional check of rereviews

Select up to 12 PRs per repository and year evenly by creation order. Request the first 50 formal reviews, review SHAs and headRefOid. Compare consecutive submitted reviews by other visible humans within seven days, including consecutive reviews by the same person. Exclude incomplete or truncated histories from the denominator and count them separately. Store SHAs as ordinal labels per PR.

This measures formal GitHub actions. Rereading without review is invisible, and different SHAs may reflect rebase, merge or automation. Even the same reviewer may submit a review without rereading. A review commit does not guarantee the exact state of every inspected file.

## Main sample results

Each cell lists 2024 / 2025 / 2026. Size in lines is additions plus deletions. p90 uses nearest rank. In the last column the numerator is PRs with another human’s review within seven days and the denominator is sample size.

| Repository | New PRs | Visible human authors | Median lines | p90 lines | Review within 7 days |
|---|---:|---:|---:|---:|---:|
| [tokio-rs/tokio](https://github.com/tokio-rs/tokio) | 15 / 19 / 90 | 11 / 8 / 25 | 28 / 34 / 59.0 | 644 / 680 / 354 | 9/15 / 18/19 / 26/30 |
| [apache/datafusion](https://github.com/apache/datafusion) | 143 / 146 / 266 | 45 / 48 / 106 | 127.0 / 84.0 / 134.0 | 1726 / 1290 / 890 | 27/30 / 27/30 / 17/30 |
| [rust-lang/cargo](https://github.com/rust-lang/cargo) | 38 / 50 / 33 | 17 / 13 / 16 | 30.5 / 32.0 / 68.5 | 422 / 213 / 246 | 15/30 / 25/30 / 24/30 |
| [astral-sh/ruff](https://github.com/astral-sh/ruff) | 89 / 146 / 284 | 21 / 36 / 51 | 33.0 / 84.5 / 130.0 | 333 / 994 / 473 | 19/30 / 20/30 / 12/30 |
| [ratatui/ratatui](https://github.com/ratatui/ratatui) | 14 / 18 / 28 | 6 / 6 / 6 | 38.0 / 16.0 / 36.0 | 323 / 1823 / 302 | 9/14 / 13/18 / 16/28 |
| [cberner/redb](https://github.com/cberner/redb) | 2 / 1 / 8 | 1 / 1 / 1 | 244.0 / 79 / 102.5 | 418 / 79 / 390 | 0/2 / 0/1 / 0/8 |
| [embassy-rs/embassy](https://github.com/embassy-rs/embassy) | 19 / 26 / 113 | 14 / 19 / 53 | 26 / 108.5 / 113.0 | 453 / 373 / 997 | 10/19 / 10/26 / 8/30 |
| [apache/arrow-rs](https://github.com/apache/arrow-rs) | 39 / 66 / 197 | 21 / 28 / 53 | 34.5 / 122.0 / 57.0 | 195 / 962 / 347 | 26/30 / 28/30 / 24/30 |

The total was 359 / 472 / 1019 new PRs. Human accounts created 328 / 414 / 942 and bots 31 / 58 / 77. Seven of eight repositories grew between 2024 and 2026, while Cargo fell from 38 to 33. The total is sensitive to large projects and the chosen window. Account classification does not establish who or what wrote the code.

Among samples of 170 / 184 / 216 PRs, 101 / 119 / 89 received another human’s review within 24 hours and 115 / 141 / 127 within seven days. This mixes repositories without weighting by incoming volume and caps each window at 30 PRs. It cannot estimate review probability for all PRs. Absence of formal review does not establish absence of human work.

Sizes do not grow uniformly. Ruff medians were 33 / 84.5 / 130 lines, DataFusion 127 / 84 / 134, Arrow 34.5 / 122 / 57. These numbers do not establish causes or review effort.

Approximately 35 / 48 / 67 sampled PRs were open at their window end. This covers new PRs in the selected windows, omitting older open PRs and lacking reliable reopening history. The full backlog is unmeasured. Bot reviews appeared on 0 / 3 / 10 sampled PRs, which does not measure AI use.

Source rows with URLs, dates and aggregates are in [sample-prs.jsonl](sample-prs.jsonl), the summary in [sample-summary.json](sample-summary.json), and repository metadata in [sample-repos.json](sample-repos.json). REST size and first-human-review data were independently checked for eight PRs. Original account names are absent.

Repeat collection from the root with `gh auth` configured and a new output directory.

~~~sh
mkdir -p .tools
run=$(mktemp -d .tools/workflow-XXXXXX)
python3 -B research/workflow/sample.py --out-dir "$run/sample"
python3 -B research/workflow/rereview.py --input-dir "$run/sample" --out-dir "$run/rereview"
~~~

`--resume` uses the local cache in `.tools/pr-lab/workflow/` and does not refresh already collected PR details. GitHub may correct or hide history, and sizes change over time. To publish new results, review and explicitly copy the selected files into this directory.

## Rereview check results

| Year | Selected | Complete PRs | Different SHAs in formal reviews | Same reviewer, different SHAs |
|---|---:|---:|---:|---:|
| 2024 | 86 | 85 | 16/85 | 16/85 |
| 2025 | 85 | 83 | 11/83 | 10/83 |
| 2026 | 92 | 92 | 15/92 | 13/92 |

In 2024 one PR was excluded for a missing commit. In 2025 one lacked a commit and one had truncated review history. No exclusions occurred in 2026. Comparisons cover reviews in the first seven days after creation. The numerator counts PRs, not repetitions. Two reviews must have strictly different dates. For the same-reviewer metric compare consecutive actions by that person within the PR. SHA changes may reflect rebase or merge without substantive behavior changes. The small sample is balanced across repositories, so these shares do not describe the entire flow or establish growth in repeated work.

Links, dates and anonymized sequences are in [rereview-prs.jsonl](rereview-prs.jsonl), aggregates in [rereview-summary.json](rereview-summary.json). Reviewer IDs and SHAs are replaced by ordinal labels within each PR. Matching the current head refers to collection time and does not prove rereading. Four positive cases were checked through REST, including [Embassy #4752](https://github.com/embassy-rs/embassy/pull/4752) and [Arrow #11503](https://github.com/apache/arrow-rs/pull/11503). Collection required 45 GraphQL requests with total cost 45, plus eight REST requests for these four checks.

## Local pairs for review stress testing

For each repository select two distinct 2026 PRs nearest the median and p90 size among reviewed PRs. Break ties by creation time, then PR number. Use other PRs if necessary and flag the exception. Selection does not depend on Rust presence. Pairs contain only GitHub-listed changed files, with paths before and after renames. Code is not executed.

Sixteen pairs were prepared in `.tools/pr-lab/workflow/pairs/`. [pairs.json](pairs.json) contains PR URLs, original base, merge base and head SHAs, local commit SHAs and relative paths, and a map of source blob SHAs and modes for both sides. Both redb pairs are fallbacks because no PR had another human’s formal review. Original merge base came from GitHub compare for base and head, and files were checked against the GitHub list and Git tree. Local commits are synthetic, contain only changed files and have their own SHAs. Use `local.base` and `local.head` from the map because original SHAs are absent locally. History and the rest of the project are intentionally absent.

Text blobs are checked against Git SHA-1 without a per-blob threshold. The total text cache limit is 64 MiB. Binary files, links and submodules receive markers with source SHAs. None occurred in the final 16 pairs. Thirty omitted text blobs (12,326,492 bytes) were fetched via REST and checked for size, SHA and UTF-8. Six pairs were rebuilt under `.tools/pr-lab/workflow/pairs-full/`; ten retained their previous repositories.

Embassy #7248 has 1,668 files in the GitHub list, including 151 renames. Without rename detection the local diff shows 1,819 paths. Modes and SHAs of all 3,133 paths in both local versions were checked against the map. Git is created through fast-import without checkout or code execution. GitHub GraphQL text with mismatched SHA is rechecked through REST blobs. `--complete-from` fills an old manifest with size placeholders by creating new trees and reusing old objects without traversing the GitHub tree again.

For an independent repeat, use new paths to preserve the sample. From the project root with `gh auth` configured, run `python3 -B research/workflow/pairs.py --output .tools/pr-lab/workflow/pairs-rebuilt --manifest .tools/pr-lab/workflow/pairs-rebuilt.json`. Collection depends on availability of original GitHub objects. Existing paths are not overwritten without explicit `--reuse` for the same manifest.

## History check protocol for 16 PRs

Using the saved base, head, merge base and file list in pairs.json, compare the base with the first submitted human review by someone other than the author. Diff from the resulting merge base. Flag unavailable SHAs. For closed unmerged PRs, also compare the current target branch with head. Save dates and links without names or review text.

For comparison count files and distribution by top-level directory, assigning renames to the new path. GitHub compare returns at most 300 files. Flag incompleteness at that limit and avoid treating partial counts as complete. The official list in pairs.json remains complete. These are descriptive historical slices. Differences alone do not establish human effort, author intent or the reason for a base change. The sample is small and purposive.

## History check results

[history.json](history.json) stores SHAs, links to PRs, reviews and comparisons, dates and top-level path distributions. Intersections use final rename paths. Run `python3 -B research/workflow/history.py --out-dir .tools/history-replay` to collect into a new directory. It uses the saved sample and pairs by default. The current target branch may change between runs.

Of 16 PRs, 13 have complete comparisons with the first human review. Two redb PRs lack such review. One comparison hit GitHub’s 300-file limit. In 11 of 13 complete comparisons the path set matched the official list, although the merge base differed in some cases. Six of 13 had a different merge base. Official comparisons matched the saved merge base in all 16 cases. Embassy #7248 has 1,668 official files, while first review shows one of those paths. Comparison with the current target branch also shows one file. Tokio #8587 has five official files, while first-review comparison lists 300 paths, two in the official list. The full size is unknown. Arrow #11334 has eight first-review paths versus four official paths, with three shared. Current-branch comparisons were made for three closed unmerged PRs. Two matched the official path sets.

Review commit and head represent different historical moments. These comparisons cannot isolate base changes from changes in the PR or estimate reviewer effort. The current branch was not used for merged PRs because it may already contain the result.

An additional slice of the 2026 main sample shows nine closed unmerged PRs out of 22 at or above the p90 size of 620 lines and 22 out of 194 below the threshold. Sizes and statuses come from the saved sample. Closure without merge does not establish a base change or reason for closure.

## Last review and head comparison protocol

The subset intersects rereview-prs.jsonl and sample-prs.jsonl for 2024–2026. Compare PRs merged within 30 days, counting the rest separately. Compare PR head with the last submitted human review by another person before merge. Separately count the latest review currently marked APPROVED. Flag missing reviews, SHAs or incomplete pagination.

For differing SHAs, distinguish descent, divergence and being behind. Compare trees for diverged histories if metadata is complete. Count changed paths, Rust and overlap with final PR paths. Base updates can change other paths. Overlap cannot establish missed work or causality.

## Last review and head comparison results

[last-review.json](last-review.json) contains dates, review and PR links, SHAs, commit relationships, tree checks and intersections. Run `python3 -B research/workflow/last_review.py --out-dir .tools/last-review-replay` to collect into a new directory using the saved sample and rereviews. The subset contains 263 PRs. Of these, 209 merged within 30 days, 47 did not merge and seven merged later. All 209 observed heads matched the last commit in the PR list.

| Year | Within 30 days | Same SHA | Different SHA | No human review | No SHA | Descendant / diverged | Textual Rust patch in final PR for descendant |
|---|---:|---:|---:|---:|---:|---:|---:|
| 2024 | 66 | 36 | 13 | 16 | 1 | 9 / 4 | 7 |
| 2025 | 69 | 52 | 12 | 4 | 1 | 8 / 4 | 5 |
| 2026 | 74 | 49 | 9 | 16 | 0 | 7 / 2 | 6 |

Of 171 PRs with a comparable last human review, 34 have a different SHA. Complete tree differences were obtained for all 34. Head descended from review SHA in 24 cases and histories diverged in ten. Of 24, 18 had a textual Rust patch on a path in the final PR list. Counting checks for lines in the GitHub patch and excludes pure renames. Divergent histories were compared using metadata for both trees. Divergence alone does not prove rebase.

For the last APPROVED review, 139 SHAs matched, 27 differed, 41 had no such approval and two lacked SHA. Of the 27 histories, 20 were descendants and seven diverged. A textual Rust patch on a final path was found for 14 of 20 descendants. APPROVED is the currently available review state and may change after dismissal.

Examples with verified textual Rust patches for comparison with `--since`
- [tokio-rs/tokio #8600](https://github.com/tokio-rs/tokio/pull/8600) · [review](https://github.com/tokio-rs/tokio/pull/8600#pullrequestreview-5469759950) · [SHA review → head](https://github.com/tokio-rs/tokio/compare/30e37dd2538d8dabf0ecddbac598cdd81530030c...79e9204ce768d201c8b636d67948dca8f14cb72c)
- [apache/datafusion #12729](https://github.com/apache/datafusion/pull/12729) · [review](https://github.com/apache/datafusion/pull/12729#pullrequestreview-2346030493) · [SHA review → head](https://github.com/apache/datafusion/compare/0a18ba483a48e3e120b3f82fc41913375e132ca1...d1ffc74ed88f3412b9da6d5a0acc5a057f55efe1)
- [astral-sh/ruff #20855](https://github.com/astral-sh/ruff/pull/20855) · [review](https://github.com/astral-sh/ruff/pull/20855#pullrequestreview-3404503787) · [SHA review → head](https://github.com/astral-sh/ruff/compare/4b04457a1bf060f9aadbc6a4a756da4e2edec85a...e479b503b0ff3b012424b557a974e0c9fa3d8025)
- [embassy-rs/embassy #7270](https://github.com/embassy-rs/embassy/pull/7270) · [review](https://github.com/embassy-rs/embassy/pull/7270#pullrequestreview-5527023503) · [SHA review → head](https://github.com/embassy-rs/embassy/compare/7694a9d1e82bcd09a87ca490caed3dc67b136027...9ec8b339b597611cd3425a8cc28418317ccf807e)
- [apache/arrow-rs #8541](https://github.com/apache/arrow-rs/pull/8541) · [review](https://github.com/apache/arrow-rs/pull/8541#pullrequestreview-3296694573) · [SHA review → head](https://github.com/apache/arrow-rs/compare/64abb2a202720979a0dd6af4bc377f6ed23c2c70...715f1dc3657e2c0061510fda8f6d04598fea258c)

This purposive subset of the main sample is capped at 12 PRs per repository and year. The counts do not estimate all-PR frequency or establish growth. Path changes may include base updates. Even a textual patch on a final path does not establish a human omission, required effort or the cause of the change. Review records reflect currently available GitHub data.
