# no-tengo-enie

Wayland input method (input-method-unstable-v2 + virtual-keyboard-unstable-v1)
that lets you hold a letter and pick an accented variant from a popup
(`n` -> `ñ`, `e` -> `é`, `?` -> `¿`). Made for niri; also works on sway, labwc,
river, Wayfire and COSMIC.

## Commands

```sh
cargo build --release --locked
cargo test                          # tests in accents.rs and picker.rs
./target/release/no-tengo-enie      # run from a terminal, Ctrl+C to stop
pkill -x no-tengo-enie              # if the keyboard misbehaves
```

Needs Rust 1.85+, pkg-config and the libxkbcommon, cairo, pango and wayland
headers (package names per distro are in README.md).

## Layout

`main.rs` has the overview and the event loop. One module per part:

| module | job |
|---|---|
| `config.rs` | everything configurable: `ACCENTS` table, delay, colours, fonts, sizes |
| `accents.rs` | variant lookup; uppercase is derived (N -> Ñ) |
| `keyboard.rs` | xkbcommon keymap and modifiers |
| `picker.rs` | the popup as data: selection and what each key does. No Wayland, no drawing. |
| `app.rs` | the state machine (Idle -> Holding -> Picking) that decides what each key does |
| `render.rs` | draws the popup with cairo + pango into memory |
| `popup.rs` | uploads that image to the `zwp_input_popup_surface_v2` |
| `wayland.rs` | binds protocols and turns events into calls on `App`; wiring only |

Keep that split: logic in `app.rs`/`picker.rs`, which stay testable without a
compositor; Wayland and drawing code stay thin.

## Things to keep in mind

- Keys without variants must be forwarded immediately. A letter with variants
  is held until release or until `--delay` (default 400 ms) passes.
- With Ctrl, Alt or Super down it must do nothing, so shortcuts keep working.
- Popup keys: `1`-`9` pick, arrows/`Tab` move, `Enter` picks, `Esc` types the
  plain letter, `Backspace` cancels, any other key types the plain letter and
  passes through. README.md documents this; keep both in sync.
- Only `--delay` is a runtime option; the rest is in `config.rs` and needs a
  rebuild.
- Tested against real niri daily; other compositors were tested in nested or
  headless sessions. Don't claim support for a compositor without trying it.

## Style

README.md is in Spanish (with a one-paragraph English summary at the top);
code and comments are in English. `dotfiles` pins this repo at a commit in its
`install.sh`.
