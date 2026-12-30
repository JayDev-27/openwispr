# Changelog

Notable changes to Open Wispr. Versions follow [Semantic Versioning](https://semver.org).

## [0.1.4] - 2026-12-30

- Fixed: some apps got the text and still showed the "No text box selected" card
- English and Hindi now use TinyASR, a download of about 35 MB instead of 0.6 GB
- Dozens more languages and regional variants. Turn on the ones you speak in Settings → Languages, and switch from there or the menu bar
- "Detect automatically" listens for any language you turned on, except Hinglish
- Hinglish works as before
- The old English and Hindi model is no longer used. Remove it in Settings → Speech models to free the space

## [0.1.3] - 2026-12-24

- Smart lists: "number 1, … number 2, …" becomes (1), (2), and points such as "first point, … next point, …" or "in bullet points: …" become bullets
- Say "fire emoji" to type 🔥, or "describe the fire emoji" for what it means
- Profiles: Coding writes symbols, camelCase and tech names; Prompting drops filler and lays out sections. Automatic picks one from the app, and "switch to coding profile" works by voice
- "Add a bullet point about cost" is no longer split into a list
- A formatting problem can no longer lose a dictation

## [0.1.2] - 2026-12-24

- Dictating with no text box selected shows a card with your text and a Copy button
- Dictating with a Finder window in front no longer saves the text as a file there
- Language is now one plain choice: English, Hindi or Hinglish
- Short Hindi phrases are no longer mistaken for English

## [0.1.1] - 2026-12-24

- A new logo: five sound bars that step into a W
- The Flow Bar stands upright while you dictate, record or wait when it's docked at the left or right

## [0.1.0] - 2026-12-24

First public version.

- A drag-to-install window, and a guided setup on first launch that moves on as each permission is allowed
- Accessibility repairs itself after an update, when the old switch looks on but no longer works
- Hold-to-talk and hands-free dictation in English, Hindi and Hinglish, transcribed on the Mac
- A Flow Bar that docks at the left, right or bottom of the screen
- Notetaker, with ⌥M to start and stop
- Dictionary, snippets, writing styles and cleanup
- Names you correct after a dictation are learned automatically
- Animated tips, milestones and meeting reminders, each with its own switch
- Upcoming meetings from the macOS calendar
- An MCP server that lets AI apps read your notes
- Vibe coding: variable names and file tags from your project
- Paste the last dictation again with ⌃⌘V
