# Security policy

## Reporting a problem

Please report security problems privately, not in a public issue. Use [**Report a vulnerability**](https://github.com/JayDev-27/openwispr/security/advisories/new) on GitHub and include the version, your macOS version, and steps to reproduce.

This is a volunteer project. We aim to reply within a week and to credit you in the release notes, unless you'd rather we didn't.

## Supported versions

Fixes go into the latest release.

## What the app can do on your Mac

| Permission | Why | Limits |
| --- | --- | --- |
| Microphone | To hear you | Open only while you dictate or record a note |
| Accessibility | To notice the shortcuts, paste your text, and learn names you correct | Keystrokes are checked for shortcuts and never stored. After a dictation, the field you dictated into is read for up to about 30 seconds to spot corrected names. Password fields are skipped. Turn this off under Settings → System → Auto-add to dictionary. When you click Allow and the permission isn’t working, the app resets its own Accessibility entry, and no other app’s, with `tccutil`. |
| Calendar (optional) | To show upcoming meetings | Read on this Mac, never uploaded |

- Dictations, notes and recordings are stored **unencrypted** in `~/Library/Application Support/app.openwispr.desktop`. Turn on FileVault to protect them if your Mac is lost.
- Model downloads are checked against a fixed SHA-256 hash.
- The MCP server runs only when an AI app starts it. It opens the database read-only, and offers notes but not dictations. An AI app you connect may send those notes to its own servers.
