# OrangeOS Visual QA & UI Review Checklist

Run this checklist after every UI stage before marking work complete:

## 1. Build & Automated Tests
- [ ] `cargo fmt --check` passes with zero formatting drift.
- [ ] `cargo test --workspace` passes all unit tests (`opa-packager`, `orange-compositor`, `orange-shell`, `wso-cli`).
- [ ] `cargo build --release -p orange-shell` compiles cleanly with zero errors.

## 2. Independent Breakpoint Verification (Inspect Actual Running App / Screenshots)
- [ ] **Compact Mode (`< 640px` or portrait):**
  - Mobile status bar, Clock/System widget, 4-column app grid, and bottom gesture bar fit without clipping.
  - Opening an app enters full-screen mobile view with working Back button.
  - Mobile Control Center & Notification shade fit cleanly inside viewport.
- [ ] **Medium Mode (`640px–1023px`):**
  - Desktop icons, right overview panel, and floating app windows do not overlap or clip.
- [ ] **Desktop Mode (`>= 1024px`):**
  - Top Menu Bar (`OrangeOS`, `W1`/`W2`, clock + unread badge, Control Center, Lock) aligns cleanly.
  - Multiple windows can open simultaneously, drag smoothly, focus-raise on click, minimize/restore via taskbar, maximize/restore, and close.
  - Right-click desktop context menu opens inside bounds and executes real actions.

## 3. Visual & Interaction Integrity
- [ ] Zero missing-glyph tofu boxes (`▯`); all icons render crisp `Path` vectors.
- [ ] Zero clipped text, overlapping controls, or overflowing containers.
- [ ] Every button, switch, slider, search bar, and navigation control performs its advertised action.
- [ ] Keyboard shortcuts work (`Enter`/`Space`/`↑` unlock, `Esc` closes overlays/locks, `Tab` shows focus rings).
- [ ] Simulated host controls on Windows are honestly labeled (*Shell Preview* / *Host-managed*).
