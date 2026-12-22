---
id: "0047"
title: "A question's clips play at full rate beside the chat: the project's clip command names them, the pane plays both options in step, and a page this machine serves plays the real video"
type: feature
milestone: "Engine: studio"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3710"]
nick_input: none
completed:
---

# 0047 — A question's clips play at full rate beside the chat

## Context

Research: `docs/research/3721-harness-plugins.md` (§4a, §6 item 5, §9).

Nick asked on 2026-12-15 for clips at more than 10 frames a second, and
why Claude's artifacts aren't used for them. The answer (§4a): a Claude
Code mod has no video element, and a swapped `Image` redraws ten times a
second at most. An animated `Svg` with `isInteractive` plays at the
screen's rate, and a page served on `127.0.0.1` plays the real video in
the desktop app's built-in browser. An artifact uploads the clip to
claude.ai, which is the floor, so it is never the default.

Nothing names a clip today (§6 item 5): no `shuyi-crew.ron` command
gives one, and no question format holds one. The engine's `shuyi clip`
and `compare` (engine#3713, done) make GIFs and side-by-sides, but not
the vector form the pane draws. The pane Nick signed off
(`docs/research/3721-pane-sketches/pane-v4.html`, `docs/studio-plugins.md`)
plays both options of a question in step under the question, with
pause, half speed and "Full size". This ticket gives it what to play.

**Either order with 3751:** if 3751 is done, add each option's clips to
its `questions --json`; if not, 3751 adds them, read from the record
this ticket keeps.

**Clips in the needs-you card (0046, 0047, 3751):** the card is in
0046's pane, showing 3751's questions; the clips are this ticket's.
Whichever of 0047 and 3751 lands second wires the clips (both options
in one animated `Svg`, in step, and "Full size" opening `clip serve`'s
player in the desktop app's built-in browser) into the card: if 0047
lands after the card exists, 0047 wires them; if 3751 adds the card
after 0047 landed, 3751 wires them in. If 0046 lands after both, it
draws the card with them.

## Nick input

None. Nick signed off the pane, clips included, on 2026-12-15.

## Scope

**Touches:** `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/clip.rs`, `crates/shuyi-crew/src/clip_player.html`, `crates/shuyi-crew/build.rs`, `crates/shuyi-crew/Cargo.toml`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/check.rs`, `crates/shuyi-crew/src/questions.rs`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/clip.rs`

**In:**
- `commands.clip` in `shuyi-crew.ron`, optional, with `{question}` and
  `{out}`. Shuyi Crew runs it with `{out}` a fresh folder,
  `<git common dir>/shuyi-crew/clips/<question>/`, and each option's
  `clip` (below) on its standard input, one `<n> <clip>` line per
  option. It prints `clip v1` JSON on stdout: per option, `vector` (one
  SVG file: CSS or SMIL keyframes, or a short sprite strip) and `video`
  (WebM first, MP4 as a second source); or `both`, one A|B video; and
  `fps`. Every name is a file under `{out}`.
- Shuyi Crew reads that JSON and each file's size and extension, and
  nothing inside a file (`AGENTS.md`, rule 4). The two vector forms
  together stay under 100,000 characters, so the card fits one `Svg`
  (131,072 at most) with its controls; a larger one is kept for "Full
  size" only, and the record says so.
- 3710's question format: each option gains an optional `clip`, a name
  the project's command understands (a replay, a scene, a branch).
  Shuyi Crew passes it and never reads it. `shuyi-crew check` fails a
  question with a `clip` when `commands.clip` is missing, naming both.
- `shuyi-crew clip make <question>`: runs the command and records its
  JSON and the question file's blob id beside the files. A question
  whose file has changed since shows no clips until it is made again.
  `questions --json` reads the record and never runs the command.
- `shuyi-crew clip serve <question> [--idle <minutes>]`: a static player
  page on `127.0.0.1` only, on a free port, under a path holding 128
  random bits. Play, pause, step one frame, loop, half speed, and the
  two options in step: the A|B video, or two videos on one clock. It
  serves the page and the files the record names, and nothing else,
  with `Range` for seeking. It prints the URL (`--json`:
  `{"url": …}`) and stops when its standard input closes, after
  `--idle` minutes with no request (30 by default), or on Ctrl-C.
- `docs/shuyi-crew-ron.md`: `commands.clip`, `clip v1`, both commands.
- A request to the engine (its `AGENTS.md`, *Sibling repositories*):
  `shuyi clip` gives the vector form and WebM, in `clip v1`, so a
  game's `commands.clip` is one call.

**Out (do not do):**
- Publishing a clip as an artifact, or any upload. A "share to my
  phone" step is a later ticket, with the person's yes each time.
- Making, decoding or transcoding a clip; checking what an SVG or a
  video holds. The project's command makes them.
- The pane's drawing: 0046. Wiring the clips into its card only under
  the rule above.
- Sound, and the terminal, which has no `Svg` (it shows the question
  as text).

## Implementation steps

1. `commands.clip` in the ron reader, with its placeholder errors in
   the existing form.
2. `clip v1` and `clip make`; the record under `clips/<question>/`.
3. The option `clip` field and its `check` in 3710's format.
4. `clip serve`: `std::net::TcpListener` on `127.0.0.1:0`, GET and HEAD,
   one `Range`, a `Host` check against the bound address, and a
   `Content-Security-Policy` of `default-src 'self'; script-src
   'sha256-<hash>'`, the hash of exactly the page's inlined player
   script. Written on `std`,
   since a server crate is more than this needs. The token comes from
   the OS's random source (`getrandom`, MIT OR Apache-2.0).
5. The player page: one HTML file built into the binary, its player
   script inlined in it, no script or font from another host. The build
   computes that script's SHA-256 (`sha2`, already in the lock) for the
   CSP, so the server serves the page and the clip files the record
   names, and no script file.
6. The docs, then the engine request.

## Acceptance criteria

- [ ] A `shuyi-crew.ron` without `commands.clip` reads as before; one
      whose `clip` lacks `{question}` or `{out}` fails, naming the
      placeholder.
- [ ] `clip make` on a fixture command records the clips; a JSON naming
      a file outside `{out}`, or one that doesn't exist, fails naming it.
- [ ] Vector forms over the cap are kept for "Full size" and marked so.
- [ ] A question whose file changed after `clip make` shows no clips.
- [ ] `shuyi-crew check` fails an option's `clip` with no `commands.clip`.
- [ ] `clip serve` listens on `127.0.0.1` only and prints its URL.
- [ ] A wrong token, a file the record doesn't name, a path with `..`
      and a foreign `Host` are each refused, and nothing is read for them.
- [ ] A `Range` request gets `206` and the right bytes.
- [ ] The page names no other host, and its CSP is `default-src 'self';
      script-src 'sha256-<hash>'`, the hash of the page's inlined
      script, so the player runs and no other script does.
- [ ] The server exits when its standard input closes, and after
      `--idle`.
- [ ] Nothing sends anything off the machine.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit: `commands.clip` parsing and its errors; `clip v1` reading; the
  cap.
- Integration: a temporary repository with a fixture clip command (a
  script writing a small SVG and a few bytes named `.webm`, `.mp4`),
  then `clip make`, `check` and the stale case.
- Integration: `clip serve` on that fixture, asked over a real socket:
  the bound address, the token, the named files only, `..`, `Host`,
  `Range`, the CSP, stdin closing, `--idle 0`.
- Unit: the served CSP's `script-src` hash equals the SHA-256 of the
  script inlined in the served page.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
