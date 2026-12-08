---
title: Pausing capture, the microphone released while an app doesn't want it
date: 2026-12-07
status: Implemented
covers:
  - "`Audio::pause_capture()` and `Audio::resume_capture()`: the capture stream closed, releasing the microphone, and opened again, keeping its format, mode and sinks"
  - "`Audio::capture_paused()`, and `AudioState::Released` from `capture_state` while paused"
  - "The app's own suspend and resume, and stream recovery, leaving a paused capture closed"
sources:
  - "The owner, 2026-12-07: \"yes, add them to libmorph with a plan, which will also need a corresponding feature in libmobile\", answering the proposal of `pause_capture()` and `resume_capture()` on `Audio`"
  - "libmorph 0.13.2, `src/audio.rs`: `AudioSetup::capture` opens capture when the app starts (on Android once `RECORD_AUDIO` is granted, followed by `on_capture_ready`); `Audio::pause` and `resume` stop and start both streams with the app; `reopen_capture` (Android: libmobile's `set_preset` with the mode last asked; desktop: a new cpal input stream sharing the capture state); `Recovery`; `set_capture_mode`. No public call closes capture."
  - "On a Galaxy S23, 2026-12-07: an app with its sink removed but capture left open is listed by `dumpsys audio` as actively recording (VOICE_RECOGNITION), and the microphone indicator stays on."
related:
  - "libmobile docs/design/20261207_01_CAPTURE_RELEASE_PLAN.md (`CaptureStream::release`, which this uses on Android)"
  - "docs/design/20261029_02_AUDIO_STREAM_RECOVERY_PLAN.md (the recovery this must not undo)"
  - "flankr docs/design/20261207_02_VOICE_SETTING_AND_SHARED_MODELS_PLAN.md (the first app: its *Voice* setting, step 3)"
depends_on:
  - "libmobile 0.5.9 (`CaptureStream::release`, `is_open`)"
living_sections: []
---

# Pausing capture

## 1. What it is

An app that asks for capture in `audio_setup` holds the microphone for
as long as it runs. An app can let the user turn voice off, but it can't
give the microphone back: removing its sinks only stops the blocks from
reaching it, and Android still shows the app as recording.

This plan adds a pause for the capture stream alone. The stream is
closed, so the microphone is released and its indicator goes out. It is
opened again on resume, with everything the app set up kept: the format,
the capture mode and the sinks.

### Not in this plan

- Opening capture later than start. An app that starts with capture
  paused still opens it at start, as `audio_setup` asks, and pauses it
  in `on_capture_ready`: the microphone is held for the moment between
  the two. A setup that leaves capture closed until asked is a later
  plan.
- The output stream. It holds no privacy indicator, and the app's own
  pause covers it.

## 2. Decisions

1. **`pub fn pause_capture(&self)`**, on `Audio`:
   - closes the capture stream:
     - on Android, with libmobile's `CaptureStream::release`;
     - on the desktop, by dropping the cpal input stream, which on macOS
       also clears the microphone's orange dot;
   - keeps the format, the mode last asked for, the sinks, and sinks
     added while paused, which stay in the capture state and get blocks
     once capture resumes;
   - sets the capture's recovery to paused, so a loss isn't reported
     and no reopen is tried;
   - does nothing without capture (not asked for, not yet open, the stub
     or a scripted run) and when already paused.
2. **`pub fn resume_capture(&self)`**:
   - opens the stream again, as `reopen_capture` does today:
     - on Android, `set_preset` with the mode last asked, then `start`
       unless the app itself is paused;
     - on the desktop, a new cpal input stream on the default input
       device, sharing the capture state, played unless the app is
       paused;
   - a failure is a loss, as a failed start on the app's resume is: it
     is logged, its recovery reopens as it does for any loss, and
     `on_audio` reports it;
   - does nothing when not paused.
3. **`pub fn capture_paused(&self) -> bool`**: whether `pause_capture` is
   in force. It's `false` in the stub.
4. **`AudioState::Released`**, a new variant of the non-exhaustive
   `AudioState`: "Closed by `pause_capture`; opened again by
   `resume_capture`." `capture_state` gives it while paused.
5. **The app's suspend and resume.**
   - `Audio::pause` (the app going to the background) leaves a paused
     capture closed.
   - `Audio::resume` leaves it closed too, and doesn't count it as a
     loss.
   - `resume_capture` while the app is suspended opens the stream
     stopped; the app's next resume starts it.
6. **`set_capture_mode` while paused** records the mode and opens
   nothing; `resume_capture` opens with it. `capture_mode` gives the
   mode asked for while paused.
7. **`restart`** (after every attempt failed) doesn't reopen a paused
   capture.

## 3. Versions

libmorph 0.13.2 to **0.13.3**:
- three methods and an `AudioState` variant, which is non-exhaustive,
  so the change is additive (Critical Rule 5.4);
- libmobile moves from 0.5.8 to 0.5.9, a semver-compatible patch.

`VERSIONS.md` entry and tag `v0.13.3`.

## 4. Steps

1. **libmobile 0.5.9.** Its plan's step, in the libmobile repository.

   **Done when:** that plan's step is done and `v0.5.9` is pushed.

2. **Pause and resume.**
   - Decisions 1 to 7 in `src/audio.rs`, Android and desktop, and the
     stub's no-ops.
   - libmobile pinned at its `v0.5.9` commit, in both of the manifest's
     `libmobile` lines.
   - The `audiocapture` example: a two-finger tap pauses or resumes
     capture, and its once-a-second state line shows `released`.
   - Tests where no device is needed: pausing and resuming without
     capture changes nothing, and `capture_paused` follows the calls.
   - The version and its `VERSIONS.md` entry.

   **Done when:** the crate's checks pass, and the example shows the
   following, recorded in `out/audio/<YYYYMMDD_NN_capture_pause>/`.
   - On the S23:
     - paused, `dumpsys audio` lists no active recording for the
       example, the indicator goes out and the spectrogram goes black;
     - after Recents and back, it stays released;
     - resumed, the spectrogram moves again.
   - On a Mac with a microphone (the MacBook; the Mac mini has none),
     paused, the menu bar's microphone dot goes out, and resumed, it
     comes back.

## Amendment — 2026-12-07 23:32 EST: approved

The owner approved this plan on 2026-12-07 ("yes, approve both and start
libmobile's step", answering "Approve the capture release and capture
pause plans?"). Nothing in the body changes. The status stays `Draft`
until the commit that implements its first step sets
`In implementation`.

## Amendment — 2026-12-07 23:57 EST: implementation started

Step 1 is done: libmobile's capture release plan step, released as
libmobile 0.5.10 and then 0.5.11 (see below), pushed with its tags at
2026-12-07 23:49 EST. Step 2's code is in the commit that adds this
amendment. From here the document is immutable; it changes only on the
owner's explicit instruction.

libmorph pins libmobile 0.5.11 (`7ba2b9a`), where the body says 0.5.9.
0.5.9 was already taken by libmobile's QR reader on libtextcode, so the
capture release came out as 0.5.10. 0.5.11 carries both, and is the
version this plan uses. CHANGES.md records it with the other departures.

Step 2 on the S23 is recorded in
`out/audiocapture/20261207_01_capture_pause/` and logged in
`out/audiocapture.md`. Each pause ended Android's recording. A trip
through Recents while paused left capture closed. Each resume opened a
new recording session with the same mode. The Mac check and the version
(0.13.3) come next.

## Amendment — 2026-12-08 01:09 EST: implemented

Every step is done, and the status is now `Implemented`.

- Step 1: libmobile's capture release, released as libmobile 0.5.11
  (`7ba2b9a`, tag `v0.5.11`); see the amendment of 2026-12-07 23:57 EST.
- Step 2: `71b3114` (pause and resume, the pin, the example and the
  tests) and `db538a0` (libmorph 0.13.3, its `VERSIONS.md` entry, tag
  `v0.13.3`). The S23 part of its **Done when:** is recorded in
  `out/audiocapture/20261207_01_capture_pause/`.

The Mac part of step 2's **Done when:** (the menu bar's microphone dot on
the MacBook) was not run. The owner accepted the step without it on
2026-12-08 ("no, it's been confirmed sufficiently", answering whether to
run the example on the MacBook for that check).
