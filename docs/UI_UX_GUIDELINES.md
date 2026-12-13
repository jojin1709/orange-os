# OrangeOS UI/UX Guidelines

**Role:** Senior UI/UX Designer, OS UX Architect, Adaptive Interface Designer, Slint Engineer, Accessibility Specialist, and Visual QA Engineer.

## 1. Authoritative Design References
- **Apple Human Interface Guidelines (HIG):** Clear hierarchy, restrained translucency, intuitive direct manipulation, and predictable window/navigation chrome.
- **GNOME HIG:** Unified header bars (Start / Center / End), boxed list groups, master-detail sidebars, and adaptive breakpoints.
- **Microsoft Fluent 2:** 4px spatial grid, layered dark charcoal surfaces (never flat `#000000`), semantic Global → Alias tokens, and crisp 1px structural borders.
- **KDE HIG / Kirigami:** Consistent spacing units, logical grouping, and pixel-aligned monochrome/semantic vector icons.
- **Slint Native Documentation:** `FocusScope` + `has-focus` focus rings, `KeyBinding`, `accessible-role`, `accessible-label`, and `accessible-action-default`.

## 2. Adaptive Breakpoints — One OS, Three Experiences
1. **Compact (`width < 640px` or portrait `height > width && width < 820px`) — Mobile Mode**
   - Status bar at top (`32px`), Clock + System widget, 4-column app grid, bottom gesture navigation (`Back`, `Home`, `Control Center`), and full-screen app views.
2. **Medium (`640px <= width < 1024px`) — Tablet Mode**
   - Top bar (`36px`), two-column widget & launcher layout, floating/adaptive app windows, bottom taskbar/dock.
3. **Maximized (`width >= 1024px`) — Desktop Mode**
   - Top Menu Bar (`OrangeOS` launcher, Workspace `W1`/`W2` switcher, Date/Time + unread notifications badge, Control Center, Lock).
   - Multi-window `DesktopWindow` manager (draggable titlebar, minimize, maximize/restore, close, z-order focus, remembered `(x, y)` positions).
   - Right-click desktop context menu and bottom Taskbar/Dock.

## 3. Non-Negotiable Quality Rules
- **No AI-slop aesthetics:** No rainbow icon tiles, no neon/cyberpunk glows, no excessive gradients, no empty decorative cards.
- **No fake hardware claims:** When running on Windows, simulated toggles (Wi-Fi, Bluetooth, Volume) must be clearly labeled as *Shell Preview* or *Host-managed*. Files, Terminal, Notes, `.opa` Store/Uninstall, Storage space, and OS/CPU/Memory telemetry must use real system data.
- **Usability over effects:** Never sacrifice readability, contrast, or keyboard/mouse responsiveness for visual polish.
