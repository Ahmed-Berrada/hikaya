# 0008: Psst, the app's name and visual identity

- Status: accepted
- Date: 2026-12-16

## Context

The owner asked for Wispr Flow's art direction and a playful name such as "local-wispr". Wispr is a
trademark, and Wispr Flow's logo, illustrations, copy and colours are its own, so copying them
in a public repository would invite a takedown that could remove the whole project, commercial or
not. What can be taken freely is the register: calm, editorial, generous whitespace, a serif
display face with italics, soft shapes and a quiet floating pill.

Renaming the bundle (`productName`) also changes the Windows install folder, uninstall key, Start
menu shortcut, autostart value, MSI upgrade code and Linux package names, so an update would install
a second copy next to the first.

## Decision

- **Name:** the app the user sees is **Psst** (the sound of a discreet whisper). The project,
  repository, crates, bundle identifier `com.ahmedberrada.hikaya`, `productName` "Hikaya", exe name
  and install paths keep the name Hikaya. `src/hikaya/brand.ts` (`APP_NAME`) and `build.rs` (tray)
  swap Handy's name at load and build time; strings that send the user to find the app in an OS list
  use `OS_APP_NAME` ("Hikaya").
- **Identity:** cream paper `#FFFBF1`, ink `#1D1915` and one saffron `#F5AE1F` for what you press and
  the moment you speak; a Majorelle-night dark mode `#121630` and the Majorelle app tile `#2E44B8`.
  Fraunces (display, with its SOFT and WONK axes), Figtree (UI) and Martian Mono (keys and figures),
  all OFL. Saffron is never text on paper (1.85:1); it is a fill with an ink edge.
- **Mark:** a finger raised to closed lips, drawn as paths on a 100 grid
  (`scripts/hikaya/brand/mark.mjs`), with idle, recording (the mouth opens), transcribing (dots) and
  warning states, readable at 16 px in one colour.
- **Pill:** it follows the system theme (paper in light, night in dark), never an always-dark capsule.
- It was chosen from three independent directions scored on brand and legal distance,
  accessibility and implementability; the mockup is in the owner's design canvas.

## Consequences

- Existing installs update in place. Add/Remove Programs, the Start menu shortcut, the installer
  title and the exe's file description still say Hikaya; changing them needs a one-time NSIS,
  autostart and MSI migration, which is left for later.
- Settings saved under the old name (the local AI provider label, the default cleanup prompt name)
  are renamed on load by `hikaya::rename_saved_defaults`; a prompt name the user changed is kept.
- iPhone home-screen bookmarks of the hub keep the name they were added with until re-added.
- Any future mark change goes through `mark.mjs`, `HikayaMark.tsx` and `TrayIcon.tsx` together, then
  `node scripts/hikaya/brand/render.mjs` and `bun run tauri icon src-tauri/icons/hikaya-1024.png`.
