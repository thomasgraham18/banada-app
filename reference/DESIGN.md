# Banada: UI design spec

The look of the Banada desktop app (Rust + egui/eframe). Code: the `banada-ui` crate
(`ui/src/`) holds every token and shared widget named here; screens use those, not their own
colours or sizes. Where this file and the code disagree, fix one of them.

Style in one line: **a modern dark hub with some glow**: a near-black window lit by faint
brand-coloured glows, rounded cards with soft shadows that lift on hover, a violet-to-pink brand
gradient on the things that matter, a clean sans-serif for words and a monospace only for
technical values. The window has no Windows frame: Banada draws its own title bar.

This replaces the earlier terminal style (square corners, one monospace font, `[ text ]`
markers), which is in git history. The `reference/*.html` and `*.png` mockups show that old
style; use them only for layout ideas, not looks.

---

## 1. Tokens (`ui/src/tokens.rs`)

### Colours

| Token | Hex | Use |
|---|---|---|
| `BG` | `#0A0A0E` | Window background |
| `FIELD_BG` | `#0E0D13` | Text fields, inset areas |
| `NAV_BG` | `#0D0C12` | Left navigation and title bar |
| `SURFACE` | `#15131C` | Cards and panels |
| `SURFACE_HOVER` | `#1C1926` | Card / row / nav item under the mouse |
| `SELECTED_BG` | `#221B36` | Selected row or nav item |
| `LINE` | `#282433` | Card borders, dividers (1 px) |
| `LINE_SOFT` | `#1F1C28` | Dividers between rows inside a card |
| `TRACK` | `#2B2737` | Unfilled part of a progress bar; scroll bar handle |
| `TEXT` | `#ECE9F4` | Headings, primary text |
| `TEXT_BODY` | `#B6B0C4` | Paragraphs, descriptions |
| `MUTED` | `#8F899E` | Labels, metadata, hints (lowest text contrast allowed) |
| `ACCENT` | `#A78BFA` | Primary buttons, selection, links, progress, focus |
| `ACCENT_HOVER` | `#C4B5FD` | Accent under the mouse |
| `ACCENT_2` | `#E879F9` | Far end of the brand gradient (`paint::brand`); never alone |
| `ON_ACCENT` | `#0C0A12` | Text and icons on an accent fill |
| `OK` | `#4ADE80` | Installed, done, online |
| `WARN` | `#FBBF24` | Needs attention, nothing broken (not found, unfinished) |
| `ERROR` | `#F87171` | Failed |
| `CLOSE_HOVER` | `#C42B1C` | The window's close button under the mouse |

Rules: one brand (the `ACCENT` to `ACCENT_2` gradient). Status colours only for status (never
decoration). Badges use the status
colour at 16 % opacity as their fill and the full colour for their text.

### Shape and spacing
- Radii: **12 px** cards and panels (`radius::CARD`), **8 px** buttons, fields, nav items and rows
  (`radius::BUTTON`), fully round badges and progress bars (`radius::PILL`).
- Spacing: 8-point grid, `space::{XS 4, S 8, M 16, L 24, XL 32, XXL 48}`. Card padding is `L`.
  Page margins are `XL`. Gaps between cards are `M`.
- Borders are 1 px `LINE`. Cards have a soft black shadow (`card_frame`); a primary button
  under the mouse and a filling progress bar get an accent glow.
- Gradients are meshes (`paint::gradient_rect`, anti-aliased by hand); glows are `paint::glow`.
  The window backdrop is two faint glows (`paint::backdrop`), so pages draw on a transparent
  background.

### Type (`ui/src/fonts.rs`)
- **Inter 4.1** (embedded from `ui/assets/fonts/`, SIL OFL, licence in `Inter-OFL.txt`) for
  all words, so every PC renders the same. egui's bundled sans-serif stays behind it for
  symbols Inter lacks. Semibold (`text_strong`) for headings, card titles, button labels;
  regular (`text`) otherwise.
- **JetBrains Mono** (embedded, SIL OFL) via `mono` / `mono_bold`, only for versions, paths,
  file sizes, counts in tables, and logs.
- Sizes: page title 26 (with a short gradient stroke under it), Home greeting 30, card title 17,
  body 14, small/metadata 12-13.
- Sentence case for everything ("Check for updates", not "CHECK FOR UPDATES" or "check updates").

---

## 2. Layout

```
+----------------+-----------------------------------------------+
| banada         |  page header (title, actions on the right)    |
|                |                                               |
| Home           |  page content (cards, lists)                  |
| Mods           |                                               |
| Activity    •  |                                               |
| Settings       |                                               |
|                |                                               |
| v0.1.0         |                                               |
+----------------+-----------------------------------------------+
```

- **Title bar** (`window::title_bar`, `TITLE_BAR_HEIGHT` 40 px, `NAV_BG`, across the whole
  window): the logo and wordmark on the left; minimize, maximize/restore and close (46 px wide,
  close turns `CLOSE_HOVER`) on the right. Dragging it moves the window, double-clicking it
  maximizes. `window::resize_edges` (called last each frame) resizes from the edges. Close sends
  the normal close request, so the "task running" guard applies.
- **Navigation** (`NAV_WIDTH` 216 px, `NAV_BG`): Home, one entry per feature (from the feature
  registry, each with its `Feature::icon`), Activity, Settings, each with a line icon
  (`paint::Icon`); the app version at the bottom. Selected item: an accent tint fading to the
  right and a 3 px gradient bar on the left, both sliding in. Activity shows an accent dot while
  there are unread notifications. Only screens that exist are listed: no "coming soon".
- **Pages** scroll with `page_scroll`, which puts the `XL` margins inside the scroll area so the
  scroll bar (solid, `SCROLL_BAR_WIDTH`) sits at the window's right edge, never over text. They
  start with `page_header`: title, optional line under it, actions on the right.
- **Text next to buttons** goes through `split_row`: the buttons are laid out first and the text
  wraps in the width left, so it never runs under them. Painted tables cut cells with "…"
  (`paint::text_elided`) and drop optional columns when narrow.
- A feature may split its page further (Mods has its own games list on the left).

## 3. Components (`ui/src/widgets.rs`)

| Widget | Look | Use |
|---|---|---|
| `card` / `card_frame` | `SURFACE`, 1 px `LINE`, 12 px radius, soft shadow, `L` padding | Any grouped content |
| `clickable_card` | card; lifts 3 px, glows and its border turns accent on hover | Home feature cards |
| `icon_tile` | 44 px rounded square, the feature icon; fills with the gradient on hover | Top of a Home card |
| `primary_button` | brand gradient, `ON_ACCENT` semibold text, 8 px, 36 px high, glow on hover | One per area: the main action |
| `secondary_button` | `SURFACE_HOVER`, 1 px `LINE` turning accent on hover, `TEXT` | "Keep it", "Not now" |
| `small_button` | accent text and border, tinted on hover, 28 px | Actions in table rows |
| `link` | coloured text, underline on hover | "Change", inline actions |
| `badge` | pill, tone colour at 16 % + tone text | "Installed", "1 update", "Failed" |
| `progress_bar` | 8 px pill, `TRACK` + brand gradient | Progress that is not moving |
| `progress_bar_live` | as above, plus a light sweeping along it (keeps repainting) | Work running now |
| `nav_item` / `nav_item_with_icon` | see Navigation | Left navigation |
| `page_header`, `page_scroll`, `split_row` | see Layout | Every page |
| `section_label` | semibold 13 `MUTED` | Above a group of cards or a list |
| `dot` | small filled circle | Online, unread |

## 4. States

- **Loading**: spinner + a short sentence ("Loading the mod list..."). Never a blank page.
- **Empty**: one muted sentence saying what would be here and, if possible, what to do.
- **Error**: `ERROR` text in plain English (from `core::Error::user_message()`), plus the action
  that fixes it (a retry button, "pick another folder"). Never a raw Rust error or a stack trace.
- **Working**: a progress bar with a one-line description of the current step, and Cancel while
  cancelling is still possible. Background work also appears in Activity.
- **Done**: a short `OK` sentence where the work happened, and a notification in Activity.

## 5. Home

A **banner** with a greeting by the time of day ("Good evening") and one line on how things
stand (updates waiting, work running), over the brand gradient. Then **feature cards**, as many
to a row as fit (at least 260 px wide): the feature's icon tile, its optional action at the top
right (or an arrow sliding in on hover), title, optional badge ("1 update"), one-line status.
Clicking the card opens the feature. Below: **Updates**, then **Recent activity**, the last few
notifications.

## 6. Do / don't
- Do keep screens few and clear; prefer one good card to three busy ones.
- Do use `mono` only for technical values.
- Do keep motion short (`FADE`, about 0.12 s) and tied to the mouse or to work in progress;
  nothing animates on its own when nothing is happening (it would keep the CPU busy).
- Don't use the gradient for decoration everywhere: buttons that matter, progress, selection,
  the logo and the Home banner.
- Don't use `[ bracket ]` markers, `//` comments or fake shell prompts as decoration (the old
  terminal style).
