# Contributing to Open Wispr

Thanks for helping. Bug reports, fixes, translations and design ideas are all welcome.

## Before you start

- For a small fix, open a pull request directly.
- For a new feature, open an issue first so we can agree on the shape of it.
- For a security problem, follow [SECURITY.md](SECURITY.md) instead of opening an issue.

## Set up

You need an Apple silicon Mac with macOS 13 or later, [Rust](https://rustup.rs), CMake (`brew install cmake`) and the Xcode command line tools (`xcode-select --install`).

```bash
git clone https://github.com/JayDev-27/openwispr.git
cd openwispr
cargo test --release
scripts/bundle.sh
open "dist/Open Wispr.app"
```

Work on the interface without building the app. This serves it with sample data at <http://localhost:4611>, and the popups at `/card.html?kind=star`:

```bash
node dev/serve.mjs
```

Keep your own data out of experiments by pointing the app at another folder:

```bash
OPEN_WISPR_DATA=/tmp/open-wispr "dist/Open Wispr.app/Contents/MacOS/open-wispr"
```

macOS ties the Accessibility permission to the app's signature. The default ad-hoc signature changes with every build, so you may have to allow it again. Set `SIGN_ID` to a signing identity to avoid that.

## Where things are

| Path | What it does |
| --- | --- |
| `src/session.rs` | Recording, transcribing and typing, from key press to pasted text |
| `src/engine.rs`, `src/models.rs` | Whisper and TinyASR, and downloading models |
| `src/langs.rs` | The languages on offer, and which download each one needs |
| `vendor/tinyasr` | TinyASR's source, kept as published |
| `src/audio.rs` | Microphone capture |
| `src/hotkey.rs` | Global shortcuts |
| `src/bar.rs` | The Flow Bar |
| `src/card.rs`, `src/tips.rs`, `ui/card.html` | Popups: the window, when they show, and how they look |
| `src/text.rs` | Cleanup, styles, dictionary and snippets |
| `src/mcp.rs`, `src/calendar.rs`, `src/code.rs` | AI apps, calendar and vibe coding |
| `ui/` | The main window, in plain HTML, CSS and JavaScript |

## Ground rules

- **Never touch playback.** Don't turn on voice processing, change the output device, or pick a Bluetooth microphone automatically.
- **Nothing leaves the Mac** unless the user asks for it.
- **Stay quick.** Check speed changes with `open-wispr bench hinglish clip.wav`, and include before and after numbers.
- Add a test for logic you change, and run `cargo test --release` before you push.
- Include a screenshot for interface changes, using sample data.

By contributing, you agree that your work is released under the [MIT License](LICENSE.md), and to follow the [Code of Conduct](CODE_OF_CONDUCT.md).
