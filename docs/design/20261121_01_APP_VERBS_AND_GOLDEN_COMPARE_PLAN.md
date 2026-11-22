---
title: App verbs in scripts, and screenshot comparison against golden images
date: 2026-11-21
status: Implemented
covers:
  - "`MorphApp::on_script(ctx, verb, rest) -> ScriptReply`, a defaulted hook that receives every script line whose verb is not a built-in command, with the rest of the line verbatim"
  - "`Command::Custom { verb, rest }`, `ScriptReply` and `ScriptError::App`, in batch runs"
  - "`screenshot <name> compare <golden.png>`: the percentage of decoded RGBA bytes that match, reported in `run.json`, never failing a run"
sources:
  - "Request from highbay-nx's `bglui-host` (through the owner, 2026-11-21): drive a libcontrols UI through morphscript. libmorph stays ignorant of that consumer; the hook is generic."
  - "Owner's decisions of 2026-11-21: the hook and its batch semantics; the comparison as a percentage of bytes, reported and never failing. The owner then narrowed the request: a live `--morph-socket` mode and a public `capture_rgb` were dropped (see 'Dropped'), because a script with app verbs is a self-contained test."
  - "src/script.rs (`Command`, `Script::parse`, `Planner`, the `camera-qr` verbatim-rest precedent), src/runner/script.rs (`play`, `read_rgb`), src/screenshot.rs (`decode_png_rgba`, `Manifest`)"
related:
  - docs/design/20261014_04_SCRIPTED_RUNS_AND_PNG_CAPTURE_PLAN.md (Implemented; its section 9 reserved live input and pixel comparison; this plan builds the comparison and leaves live input reserved)
---

# App verbs in scripts, and screenshot comparison against golden images

## 1. Aim

A script can already drive libmorph's own events. An app that has its own
state (a UI toolkit, a game) needs verbs of its own in the same file, run in
order with the frames, touches and screenshots, and a way to check what it
drew against a stored image. Both are generic: libmorph passes text to the app
and compares bytes; it knows nothing about what the app is.

## 2. App verbs

### 2.1 The hook

```rust
pub trait MorphApp {
    /// A script line whose first word is not a built-in command.
    fn on_script(&mut self, ctx: &mut MorphContext, verb: &str, rest: &str) -> ScriptReply {
        let _ = (ctx, verb, rest);
        ScriptReply::Unknown
    }
}

#[non_exhaustive]
pub enum ScriptReply {
    /// Handled.
    Ok,
    /// Handled, with a line of text (logged at `info`).
    Text(String),
    /// Not a verb this app has.
    Unknown,
    /// A verb of this app that failed; the text names why.
    Error(String),
}
```

`ScriptReply` is in `libmorph::script` and re-exported at the crate root. The
default returns `Unknown`, so an app that does not implement the hook
behaves as before for every script that used only built-in verbs.

The hook runs in order with the other actions, also while suspended (the app
decides, as with `on_open_url`, whether it needs a device: `ctx.gpu()` is an
`Option`). After it returns, the runner does what it does after every
action: camera, media and disk events, then the app's exit request.

### 2.2 Parsing: `Command::Custom { verb, rest }`

Decision: `Command` gets a variant `Custom { verb: String, rest: String }`.
Reasons: (a) `Script` stays one checked list of commands, so `Script::parse`,
`from_commands`, line numbers and the planner serve app verbs without a
second path; (b) a program that builds a script with `from_commands` can name
an app verb; (c) the alternative, keeping unknown lines outside `Command`,
would need a parallel structure for ordering. `Command` is already
`#[non_exhaustive]`, so the variant is additive.

Rules, in `Script::parse`:

1. The first whitespace-separated word of the line is the *verb*. If it is a
   built-in verb (the list `BUILTIN_VERBS`, which a test keeps equal to what
   `parse_command` accepts), the line is parsed as today.
2. Otherwise, a line whose first non-blank character is `#` is a comment, as
   today.
3. Otherwise, if the verb matches `[A-Za-z0-9][A-Za-z0-9_.:-]*`, the line is
   `Custom { verb, rest }` where `rest` is the text after the verb with
   leading and trailing whitespace trimmed and nothing else changed: `#`,
   quotes, braces and runs of spaces inside it survive. There is no comment
   syntax on such a line, as on `camera-qr` and `open`.
4. Otherwise the line is a parse error, `unknown command`, as today.

The planner rejects a `Custom` whose verb is built-in (only reachable through
`from_commands`) or fails the pattern, and otherwise emits one `Action::App`.

### 2.3 When verbs are checked

Whether an app has a verb cannot be known when the script is parsed, so it is
known when the line runs: in a batch run an `Unknown` reply is a run error
`script line <n>: unknown command '<verb>' (the app does not handle it)`, and
`Error(text)` is `script line <n>: <text>`. Both are the new
`ScriptError::App { line, message }`, returned by `script::run`; nothing
after that line runs, the app is shut down as for any run error, and no
`run.json` is written (as for other run errors).

Consequence, stated because it is a change: `Script::parse` used to reject a
misspelt built-in (`framse 3`); it now accepts it as an app verb, and the
error appears when the run reaches the line. A script is no longer fully
checked before GPU work.

## 3. Comparing a screenshot with a golden image

### 3.1 Syntax

`screenshot <name> compare <golden.png>`, a new variant
`Command::ScreenshotCompare { name: String, golden: PathBuf }`.
Decision: a suffix of `screenshot`, not a separate `compare` command. It
compares the capture that is written, in the same step, so there is one
capture, one file, one `run.json` entry and one frame number to name it; a
separate command would have to name an earlier screenshot or capture again.
A name is required (`compare` could otherwise be read as one). The path is
relative to the script's file (to the working directory for a script that is
not from a file), has no whitespace and no `#`, as for `camera-frame`.
`screenshot <name>` and `screenshot` are unchanged.

### 3.2 What is compared

1. The capture is the same RGB rows that become the PNG (`read_rgb`), width
   `w`, height `h`; it has no alpha channel. It is taken as RGBA with every
   alpha byte `255`.
2. The golden file is decoded to 8-bit RGBA by `decode_png_rgba` (any colour
   type and depth, alpha `255` where the file has none). The PNG file's own
   bytes, its compression, chunks and colour type, are never compared.
3. If the sizes differ, the result is `size_mismatch`, 0 percent, with both
   sizes.
4. Otherwise `total = 4 * w * h` and `matching` is the number of byte
   positions in the two RGBA buffers that are equal; the result is
   `100 * matching / total`. Every byte counts equally, alpha included, so a
   fully opaque pair gets a quarter of its bytes matching for free; and one
   pixel that differs in all of R, G and B is 3 bytes.
5. A golden that cannot be read or decoded is recorded as an `error` string.
   The comparison is a report: nothing in it fails a run.

### 3.3 Output

`run.json`'s entry for the screenshot gains a `compare` object after
`pixels_crc32`, written in a fixed key order; entries without a compare are
byte-identical to today's.

```json
{ "file": "a.png", "frame": 2, "line": 3, "pixels_crc32": "...", "compare": { "golden": "g.png", "match_percent": 99.9512, "matching_bytes": 32764, "total_bytes": 32768 } }
{ ..., "compare": { "golden": "g.png", "match_percent": 0.0000, "size": [64, 128], "golden_size": [32, 32] } }
{ ..., "compare": { "golden": "g.png", "error": "..." } }
```

`match_percent` has four decimals. `golden` is the path as written in the
script. The public `Report` and `Screenshot` are unchanged (adding a field to
an exhaustive struct would be breaking); the manifest is where a comparison is
read, and the result is also logged at `info`.

## 4. Dropped, and still reserved

The first request also asked for a live mode (`--morph-socket <path>`, one
line in and one reply line out over a Unix socket) and a public
`capture_rgb`. The owner dropped both: scripts with app verbs are
self-contained tests, and the comparison runs inside the runner on the
private `read_rgb`. Live input stays reserved, as section 9 of the
scripted-runs plan already says. Nothing here forecloses it: the per-line
parse (`Script::parse`'s line step) is the part a live mode would reuse.

## 5. Version

Additions: a defaulted trait method, `Command::Custom` and
`Command::ScreenshotCompare` (`Command` is `#[non_exhaustive]`),
`ScriptReply` (`#[non_exhaustive]`) and `ScriptError::App`
(`#[non_exhaustive]`). But under Rule 5.4 a release is also not strictly
additive when "behaviour a caller can observe changing", and section 2.3
changes it: `Script::parse` accepts input it rejected. So the release bumps
the minor version, `0.10.1` to `0.11.0`, tag `v0.11.0`, with that change
marked **Breaking** in `VERSIONS.md`.

## 6. Steps

Each step is one commit of the `libmorph` package, passing the gates of
AGENTS.md (`cargo fmt -p libmorph -- --check`, `cargo clippy -p libmorph
--all-targets` and with `--features script`, `cargo test -p libmorph` and with
`--features script`). The first sets `status: In implementation`.

1. **App verbs.** `ScriptReply`, `MorphApp::on_script`, `Command::Custom`,
   the parse rules of 2.2, `Action::App`, `ScriptError::App`, the runner
   calling the hook; the module and `MorphApp` docs; the existing
   unknown-command rejections updated.
   **Done when:** unit tests cover the verb pattern, `#` and JSON surviving in
   `rest`, comments, built-in verbs never becoming `Custom`, and
   `BUILTIN_VERBS` equal to `parse_command`'s names; and a headless test runs
   a script whose app handles two verbs in order with frames between them,
   receiving `rest` verbatim, and another where an `Unknown` reply and an
   `Error` reply each fail the run naming the line.
2. **Compare.** `Command::ScreenshotCompare`, the parse and planner checks,
   the comparison function, the `run.json` object, the example script.
   **Done when:** tests cover identical (100 percent), one changed pixel (the
   exact percentage), a size mismatch (0 with both sizes), an unreadable
   golden, and a run that continues and succeeds after each of the last three.
3. **Version.** `libmorph` 0.11.0, `VERSIONS.md`, `Cargo.lock`, tag
   `v0.11.0`, in one commit (Rule 5.3).
   **Done when:** `cargo test -p libmorph --features script` passes at the tag.

## Amendment — 2026-11-21 22:36 EST: Implementation started

Step 1 was committed in `a984ed8` (the code and its tests) a moment before
this amendment, which was missed from that commit by a slip; they are
adjacent. The status is `In implementation`, and this document is now
immutable (Rule 1.5).

## Amendment — 2026-11-21 22:38 EST: Implemented

Every step is done and its **Done when:** holds (the headless tests ran on
the Mac's GPU, not skipped). The commits:

| Step | Commit |
|---|---|
| 1. App verbs | `a984ed8` (status and amendment: `2092b1d`, `bbf1f74`) |
| 2. Compare | `3d49a19` (no example script; see CHANGES.md) |
| 3. Version 0.11.0 | `652a670`, tag `v0.11.0` |
