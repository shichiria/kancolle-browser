---
name: kancolle-browser-dev
description: Start the KanColle Browser repository in Tauri development mode. Use when the user asks to launch, start, or run this project for development.
---

# KanColle Browser Dev

Run `npm run tauri dev` from the `kancolle-browser` repository root.

On Windows, use a normal non-PTY execution session and leave the long-running process alive. Treat startup as successful after Vite reports ready and the Tauri application process starts. Report that the app is running; do not build, test, or modify project files unless the user separately asks.
