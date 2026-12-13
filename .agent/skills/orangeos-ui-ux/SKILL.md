---
name: orangeos-ui-ux
description: Reusable UI/UX engineering skill for OrangeOS combining OS UX architecture, adaptive Slint design (Compact/Medium/Desktop), accessibility, and Visual QA verification.
---

# OrangeOS UI/UX Engineering Skill

When modifying any UI in `crates/orange-shell/ui/` or `crates/orange-shell/src/`:

1. **Consult Project Standards First:**
   - [UI_UX_GUIDELINES.md](../../docs/UI_UX_GUIDELINES.md)
   - [DESIGN_SYSTEM.md](../../docs/DESIGN_SYSTEM.md)
   - [UI_REVIEW_CHECKLIST.md](../../docs/UI_REVIEW_CHECKLIST.md)

2. **Reuse Shared Tokens & Components:**
   - Always use `OrangeTheme` tokens from `theme.slint`, pure `Path` icons from `icons.slint`, and widgets from `components.slint`.
   - Never introduce rainbow icon tiles, neon glows, or Unicode symbol glyphs that may render as tofu boxes.

3. **Design for All 3 Adaptive Modes:**
   - Verify Compact (`< 640px`), Medium (`640px–1023px`), and Desktop (`>= 1024px`) independently.

4. **Accessibility & Honesty:**
   - Include `accessible-role`, `accessible-label`, and `FocusScope` focus rings on custom interactive elements.
   - Distinguish real backend actions (Files, Terminal, Notes, `.opa` Store/Uninstall, Storage) from host-scoped *Shell Preview* toggles.

5. **Verify Live:**
   - Run `cargo test --workspace` and `cargo build --release -p orange-shell`, launch `orange-shell.exe`, and inspect the running UI before reporting completion.
