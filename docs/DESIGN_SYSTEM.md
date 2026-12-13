# OrangeOS Design System (`1.1`)

## 1. Color & Surface Tokens (`crates/orange-shell/ui/theme.slint`)
| Token | Value | Purpose |
| --- | --- | --- |
| `bg-desktop` | `#090a0e` | Primary desktop / lock screen canvas |
| `bg-window` | `#11131a` | Application window client surface |
| `bg-surface` | `#161922` | Cards, sidebars, titlebars, panels |
| `bg-elevated` | `#1d212d` | Interactive rows, secondary buttons |
| `bg-hover` | `#252a39` | Pointer hover state |
| `accent` | `#ff7a1a` | Primary OrangeOS citrus accent |
| `accent-soft` | `#ff7a1a20` | Active tab / toggle fill |
| `accent-border` | `#ff7a1a55` | Active window / focus accent hairline |
| `focus-ring` | `#ff9a4d` | Keyboard `FocusScope.has-focus` indicator |
| `border-subtle` | `#ffffff12` | Default structural 1px stroke |
| `border-strong` | `#ffffff24` | Elevated window / modal 1px stroke |
| `text-primary` | `#f3f4f6` | Headings & primary labels |
| `text-secondary` | `#9ca3af` | Subtitles & metadata |
| `text-muted` | `#6b7280` | Disabled / tertiary captions |

## 2. Typography Scale
- **Display (`type-display`):** `64px` Semibold (`-1.5px` tracking) — Lock Screen clock
- **Title (`type-title`):** `18px` Semibold — View headings
- **Subtitle (`type-subtitle`):** `14px` Semibold — Section / panel titles
- **Body (`type-body`):** `13px` Regular / `12.5px`–`13px` Semibold — Rows, lists, controls
- **Caption (`type-caption`):** `11.5px` Regular / Medium — Metadata, sizes, badges

## 3. Spacing & Radii (4px Base Grid)
- `space-xs`: `4px` | `space-sm`: `8px` | `space-md`: `12px` | `space-lg`: `16px` | `space-xl`: `24px`
- `radius-window`: `12px` | `radius-card`: `10px` | `radius-control`: `8px` | `radius-squircle`: `12px`

## 4. Icon Guidelines (`crates/orange-shell/ui/icons.slint`)
- All icons are pure Slint `Path` vectors on a `24x24` viewBox (`2px` stroke).
- Never rely on Unicode symbol fonts that can render missing-glyph tofu boxes (`▯`).
- App icons sit inside uniform `#161922` squircles (`1px` `#ffffff24` border) with `#f3f4f6` or `#ff7a1a` strokes.

## 5. Reusable Components (`crates/orange-shell/ui/components.slint`)
- `OrangeButton` (`primary` | `secondary` | `ghost` | `danger`, `FocusScope` + `accessible-role: button`)
- `OrangeIconButton` (`accessible-role: button`, `accessible-label`)
- `OrangeSwitch` (`accessible-role: checkbox`, `accessible-checked`)
- `OrangeSlider` (`accessible-role: slider`, `accessible-value`)
- `OrangeListRow` (title, subtitle, trailing value)
- `OrangeSectionCard` (consistent `#161922` surface container)
- `DesktopWindow` (draggable titlebar, minimize, maximize/restore, close, focus-raise, position persistence)
