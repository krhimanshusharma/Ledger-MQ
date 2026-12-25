# MenQor Ledger / Ops — Design Tokens

Official visual design tokens for **MenQor Holding (Software & Research Sector)** applied identically across **Windows (WinUI 3 / C#)** and **Android (Kotlin / Jetpack Compose)**.

## Color Palette

| Token | Hex | Usage |
| --- | --- | --- |
| `color.shell.obsidian.deep` | `#05070B` | Root window background, primary dark canvas |
| `color.shell.obsidian.surface` | `#0A0E14` | Secondary dark panels, command rails, drawers |
| `color.surface.stone.primary` | `#C6D1DA` | Cool Stone frosted glass primary surface tint |
| `color.surface.stone.secondary` | `#A5BAC9` | Cool Stone frosted secondary surface / hover tint |
| `color.border.granite.default` | `#4E738A` | Active/focused panel borders and crisp dividers |
| `color.border.granite.subtle` | `#375365` | Default card outlines, table grid lines |
| `color.accent.sky.primary` | `#007DB4` | **Primary CTA & active state only** |
| `color.accent.sky.active` | `#38A3D1` | **Primary CTA hover / selected highlight only** |
| `color.text.on_dark.primary` | `#F4F7FA` | Crisp off-white primary text on obsidian surfaces |

> **Accent Discipline:** `#007DB4` / `#38A3D1` (Sky Blue) is strictly reserved for the single primary call-to-action or active navigation state in a view. Never use it for decorative backgrounds, charts, or neutral badges.

## Frosted Surface & Elevation Specs

| Token | Value | Notes |
| --- | --- | --- |
| `surface.frost.blur_radius` | `20px` (Compose `RenderEffect` / WinUI `AcrylicBrush`) | Apply over Obsidian shell backdrop |
| `surface.frost.fill_primary` | `rgba(198, 209, 218, 0.14)` (`#C6D1DA` @ 14%) | Primary frosted command card |
| `surface.frost.fill_secondary` | `rgba(165, 186, 201, 0.10)` (`#A5BAC9` @ 10%) | Nested summary or inspector card |
| `surface.frost.border` | `1px solid #375365` (focus: `#4E738A`) | Granite Slate hairline stroke |
| `radius.card` | `12px` | Standard panel and drawer corners |
| `radius.control` | `8px` | Buttons, inputs, status chips |
| `radius.pill` | `999px` | Chain-integrity indicator badge |

## Typography

| Role | Family | Weight | Size | Tracking | Case |
| --- | --- | --- | --- | --- | --- |
| Authority Metric | `Playfair Display` | 600–700 | `32px–44px` | `-0.01em` | Normal |
| Screen Heading | `Playfair Display` | 600 | `24px–28px` | `0.00em` | Normal |
| Section Heading | `Playfair Display` | 500 | `18px–20px` | `0.00em` | Normal |
| Eyebrow Label | `Inter` | 600 | `11px–12px` | `0.14em–0.18em` | `UPPERCASE` |
| UI Control / Button | `Inter` | 600 | `14px` | `0.02em` | Normal |
| Body / Table Cell | `Inter` | 400–500 | `13px–14px` | `0.00em` | Tabular numerals (`tnum`) |

## Spacing Scale

`4px` (`xs`), `8px` (`sm`), `12px` (`md`), `16px` (`lg`), `24px` (`xl`), `32px` (`2xl`), `48px` (`3xl`).

## Machine-Readable Token Export

```json
{
  "brand": "MenQor Holding",
  "product": "MenQor Ledger / Ops",
  "color": {
    "obsidianDeep": "#05070B",
    "obsidianSurface": "#0A0E14",
    "stonePrimary": "#C6D1DA",
    "stoneSecondary": "#A5BAC9",
    "graniteDefault": "#4E738A",
    "graniteSubtle": "#375365",
    "skyPrimary": "#007DB4",
    "skyActive": "#38A3D1",
    "textOnDark": "#F4F7FA"
  },
  "frostedSurface": {
    "blurPx": 20,
    "primaryAlpha": 0.14,
    "secondaryAlpha": 0.10,
    "borderPx": 1
  },
  "typography": {
    "display": "Playfair Display",
    "ui": "Inter",
    "eyebrowTrackingEm": [0.14, 0.18]
  }
}
```

## Platform Mapping

- **Phase 5 — Android (`apps/android-compose/.../MenqorTheme.kt`):** Map tokens to Material 3 `darkColorScheme` (`background = #05070B`, `surface = #0A0E14`, `primary = #007DB4`, `onPrimary = #F4F7FA`, `outline = #4E738A`, `outlineVariant = #375365`) with custom `FontFamily` resources for `Playfair Display` and `Inter`.
- **Phase 6 — Windows (`apps/windows-winui/.../ThemeTokens.xaml`):** Define `ResourceDictionary` `SolidColorBrush`, `AcrylicBrush` (backed by `#C6D1DA` / `#A5BAC9` tints), and `FontFamily` entries matching the exact hex values above.
