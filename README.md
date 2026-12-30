<div align="center">

<img src="docs/images/logo.png" width="112" alt="Open Wispr logo: five sound bars that step into a W">

# Open Wispr

**Hold a key, speak, let go. Your words appear wherever you're typing.**

Private dictation for Mac in Hinglish, English, Hindi and dozens more languages. Free, open source, and it never touches your music.

[![CI](https://github.com/JayDev-27/openwispr/actions/workflows/ci.yml/badge.svg)](https://github.com/JayDev-27/openwispr/actions/workflows/ci.yml)
![macOS 13 or later](https://img.shields.io/badge/macOS-13%2B-1a1a1a?logo=apple&logoColor=white)
![Apple silicon](https://img.shields.io/badge/Apple_silicon-1a1a1a)
![Built with Rust](https://img.shields.io/badge/Rust-1a1a1a?logo=rust&logoColor=white)
[![MIT license](https://img.shields.io/badge/license-MIT-369188)](LICENSE.md)

[Website](https://jaydev-27.github.io/openwispr/) · [Quick start](#-quick-start) · [Features](#-features) · [Shortcuts](#%EF%B8%8F-shortcuts) · [Privacy](PRIVACY.md) · [Contributing](CONTRIBUTING.md)

[![Watch the launch film: a glossy black Flow Bar above the words Open Wispr](docs/images/social.jpg)](https://jaydev-27.github.io/openwispr/#film)

<img src="docs/images/home.webp" width="100%" alt="Open Wispr home screen with today's dictations in English, Hinglish and Hindi, a meeting note, and word counts">

</div>

## ✨ Why Open Wispr

- 🔒 **Your voice stays on your Mac.** The speech models run on your own machine. No account, no server, no word limit.
- 🎧 **Your music plays on.** Some dictation tools dip or degrade playback. Open Wispr leaves the volume and audio quality alone.
- ⚡ **It keeps up with you.** Speech is transcribed while you talk, so there's little left to do when you let go.
- 🗣️ **It speaks Hinglish.** Mix English and Hindi in one sentence, or choose plain English or Hindi in Devanagari.
- 🌍 **And your other languages.** Turn on the ones you speak in Settings → Languages, then pick one or let Open Wispr notice which you're using.

## 🎬 Meet the Flow Bar

A small bar that stays out of the way until you need it. Drag it to the left, right or bottom of the screen.

<img src="docs/images/flow-bar.webp" width="100%" alt="The Flow Bar resting, on hover, while holding to talk, hands-free, recording a note, and writing">

Now and then, a small card suggests something worth trying. One switch turns them off.

<div align="center"><img src="docs/images/popups.gif" width="700" alt="Animated cards above the Flow Bar: star on GitHub, hands-free mode, writing styles, a 10,000 word milestone, and moving the bar"></div>

## 🧩 Features

<table>
<tr>
<td width="50%" valign="top"><img src="docs/images/notetaker.webp" alt="Notetaker showing a written note from a design meeting"><br><b>Notetaker</b><br>Records meetings and long thoughts from your microphone and writes them down. Connect your calendar and notes are named after the meeting.</td>
<td width="50%" valign="top"><img src="docs/images/style.webp" alt="Style page with formal, casual and very casual examples"><br><b>Styles</b><br>Casual in WhatsApp, formal in Mail. Open Wispr picks the tone from the app you're in.</td>
</tr>
<tr>
<td valign="top"><img src="docs/images/snippets.webp" alt="Snippets page with short phrases and the full text they type"><br><b>Snippets and dictionary</b><br>Say "my email" and get the whole address. Names you correct are remembered.</td>
<td valign="top"><img src="docs/images/insights.webp" alt="Insights page with a streak, words dictated and dictation speed"><br><b>Insights</b><br>Your streak, your speed, and where you dictate the most.</td>
</tr>
<tr>
<td valign="top"><img src="docs/images/mcp.webp" alt="MCP settings with buttons for Claude, Codex, Gemini CLI and Cursor"><br><b>Works with your AI apps</b><br>A built-in MCP server lets Claude, Codex, Gemini CLI and Cursor read your meeting notes. Dictations stay private.</td>
<td valign="top"><img src="docs/images/vibe-coding.webp" alt="Vibe coding settings with switches for variable names and file tags"><br><b>Vibe coding</b><br>Say "user profile id" and get <code>userProfileId</code>. Say "index dot tsx" in Cursor and it tags the file.</td>
</tr>
</table>

**Lists.** Say "number 1, fix the login, number 2, test it" for (1) and (2), or "first point, … next point, …" for bullets.

**Profiles.** Coding writes `getUserName()` from "camel case get user name, open paren, close paren". Prompting lays a prompt out in sections: Role, Task, Output format. Automatic picks one from the app you're in, or say "switch to coding profile".

**Emoji.** Say "fire emoji" for 🔥, or "describe the fire emoji" for what it means.

It also drops um and uh, turns "question mark" into **?**, and sends finished notes to Slack, Gmail or Notion.

## 🚀 Quick start

You need a Mac with Apple silicon, macOS 13 or later, and, for Hinglish, about 1 GB of free memory while dictating.

**1. [Download the latest release](https://github.com/JayDev-27/openwispr/releases/latest)**, open the `.dmg`, and drag Open Wispr onto Applications.

<img src="docs/images/install.jpg" alt="Install window with an arrow from Open Wispr to the Applications folder" width="480">

**2. Open it from Applications.** The app isn't notarized by Apple yet, so macOS blocks it the first time. Go to System Settings → Privacy & Security, scroll down, and click **Open Anyway**.

**3. Follow the setup.** It opens the first time and walks you through the microphone, Accessibility, your language and its speech model (about 35 MB, or 1.6 GB for Hinglish, once), and a first dictation.

**4. Hold <kbd>right ⌥</kbd>, say something, and let go.**

<details>
<summary><b>Build it yourself</b></summary>

Install [Rust](https://rustup.rs), CMake and the Xcode command line tools, then:

```bash
git clone https://github.com/JayDev-27/openwispr.git
cd openwispr
scripts/bundle.sh
open "dist/Open Wispr.app"
```

`scripts/dmg.sh` packs the app into the drag-to-install disk image.

</details>

> [!NOTE]
> macOS asks for Accessibility again after each update, because the app doesn't have an Apple Developer signature yet. The app clears the old entry and shows you the one switch to turn on.

## ⌨️ Shortcuts

| Do this | To |
| --- | --- |
| Hold <kbd>right ⌥</kbd> | Dictate, and type when you let go |
| Double-tap <kbd>right ⌥</kbd> | Go hands-free. Tap once more to finish |
| <kbd>Esc</kbd> | Cancel |
| <kbd>⌥</kbd> <kbd>M</kbd> | Start or stop Notetaker |
| <kbd>⌃</kbd> <kbd>⌘</kbd> <kbd>V</kbd> | Paste your last dictation again |

You can change the dictation key in Settings → General.

## 🧠 How it works

```mermaid
flowchart LR
    K["Hold ⌥"] --> M["Microphone"]
    M --> V["Split at pauses"]
    V --> W["Speech model<br/>on your Mac"]
    W --> T["Cleanup, style,<br/>dictionary, snippets"]
    T --> P["Your app"]
    T --> H[("History on<br/>your Mac")]
```

| Languages | Model | Download |
| --- | --- | --- |
| Hinglish, in Roman letters | [Whisper Hindi2Hinglish Apex](https://huggingface.co/Oriserve/Whisper-Hindi2Hinglish-Apex), on the GPU | 1.6 GB |
| English, Hindi in Devanagari, and every other language | [TinyASR](https://huggingface.co/TelegramMessenger/TinyASR), on the CPU | about 35 MB each; related languages share one |

<details>
<summary><b>All the languages</b></summary>
<br>

Hinglish, English, Hindi, Afrikaans, Albanian, Amharic, Arabic (Algeria, Egypt, Gulf, Iraq, Levant, Libya, Mauritania, Morocco, Sudan, Tunisia, Yemen), Armenian, Assamese, Azerbaijani, Bashkir, Belarusian, Bengali, Bosnian, Bulgarian, Burmese, Cantonese, Chinese (Simplified, Traditional), Croatian, Czech, Danish, Dutch, Estonian, Finnish, French, Georgian, German, Greek, Gujarati, Hebrew, Hungarian, Icelandic, Indonesian, Italian, Japanese (Hiragana, Katakana), Kannada, Kazakh, Khmer, Korean, Kurdish (Kurmanji, Sorani), Kyrgyz, Lao, Latvian, Lithuanian, Macedonian, Malay, Malayalam, Marathi, Mongolian, Norwegian (Bokmål, Nynorsk), Odia, Persian, Polish, Portuguese, Punjabi, Romanian, Russian, Serbian (Cyrillic, Latin), Sinhala, Slovak, Slovenian, Spanish, Swedish, Tajik, Tamil, Tatar, Telugu, Thai, Turkish, Turkmen, Ukrainian, Urdu, Uzbek (Cyrillic, Latin, mixed with Russian), Vietnamese.

Turn on as many as you like in Settings → Languages. "Detect automatically" listens for any of them except Hinglish; a single short word can be too little to tell them apart. Removing um and uh, spoken punctuation, lists and spoken emoji work in Hinglish, English and Hindi.

</details>

<details>
<summary><b>Why doesn't it disturb music?</b></summary>
<br>

macOS lowers or degrades playback when an app turns on voice processing, or opens the microphone of a Bluetooth headset. Open Wispr does neither. It reads the microphone directly and, on the Recommended setting, never picks a Bluetooth one. Choosing a Bluetooth microphone yourself does put the headset in call quality.

</details>

<details>
<summary><b>Connect another AI app over MCP</b></summary>
<br>

Settings → MCP adds Claude, Codex, Gemini CLI and Cursor with one click. For anything else, use this configuration:

```json
{
  "mcpServers": {
    "open-wispr": {
      "command": "/Applications/Open Wispr.app/Contents/MacOS/open-wispr",
      "args": ["mcp"]
    }
  }
}
```

It offers `list_notes`, `search_notes` and `get_note`, all read-only.

</details>

## 🗺️ Roadmap

- [ ] Signed and notarized downloads
- [ ] Homebrew install
- [ ] Notes from system audio, for the other side of a call

## 🤝 Contributing

Ideas, bug reports and pull requests are welcome. Start with [CONTRIBUTING.md](CONTRIBUTING.md), and see who's here in [CONTRIBUTORS.md](CONTRIBUTORS.md). For help, see [SUPPORT.md](SUPPORT.md). Report security problems as described in [SECURITY.md](SECURITY.md).

## 📄 License

[MIT](LICENSE.md). Models, fonts and icons have their own licenses, listed in [THIRD_PARTY.md](THIRD_PARTY.md).

Open Wispr is an independent project. It is not affiliated with or endorsed by Wispr Flow.

<div align="center">
<br>

**If Open Wispr saves you some typing, [give it a star](https://github.com/JayDev-27/openwispr) ⭐**

[Back to top](#open-wispr)

</div>
