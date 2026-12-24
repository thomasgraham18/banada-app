# Banada: UI design spec ("Line Igloo")

The look of the Banada desktop app and the admin tool (Rust + egui/eframe), approved by Thomas
on 2026-12-20. Mockups: the "Banada: UI concepts" canvas (https://claude.ai/artifact/B55oaZRi5jPMpFdme3M8X1),
board "B Line Igloo" and the row "Line Igloo: the other screens".

Code: the `banada-ui` crate (`ui/src/`) holds every token and shared widget named here; screens
use those, not their own colours or sizes. Where this file and the code disagree, fix one of them.

> **Newer than this file (2026-12-24):** the look of the Igloo 21 table, with keys that sink, one filled coral button and
> quiet boxes. Start any page from [`page-kit/`](page-kit/GUIDE.md) and its skill `banada-page`. Where the two differ
> (outlined coral buttons, "no big filled buttons", square boxes), the kit is right. Tokens, themes and fonts below still hold.

**Mood:** an igloo lit by neon on an arctic night. Thin glowing lines on a near-black navy
ground, no stock art, no big filled buttons. Glow is the only depth.

This replaces the earlier "modern dark hub" look (Inter, rounded cards, a violet-to-pink
gradient), which is in git history, and before it the terminal style.

---

## 1. Tokens (`ui/src/tokens.rs`)

### Colours

| Token | Hex | Use |
|---|---|---|
| `GROUND` (= `BG`, `NAV_BG`) | `#070B1F` | The window. Never a gradient, and never pure black (that is Banada Admin) |
| `CYAN` (= `ACCENT`) | `#7FF0FF` | Main line colour: outlines, active nav, progress, focus, links |
| `CORAL` | `#FF8A7A` | **The one call to action** (primary button, ON AIR). At most one coral thing per screen |
| `CORAL_GLOW` | `#FF6A5C` | The glow around coral things and the script titles |
| `MINT` (= `OK`) | `#5EF2C2` | Success, OK, installed, KEEP |
| `AMBER` (= `WARN`) | `#FFB36B` | In progress, update available, warnings, REPLACE |
| `VIOLET` (= `ACCENT_2`) | `#B49CFF` | The igloo's ground line; secondary accent |
| `ERROR` | `#FF5C86` | Failed. A pink-red, so it can't be read as coral or amber |
| `WARM_WHITE` | `#FFF3E0` | Logo and page titles |
| `TEXT` | `#DFE8FF` | Primary text |
| `TEXT_BODY` | `#B6C0EA` | Paragraphs, descriptions |
| `MUTED` | `#8A96C8` | Labels, metadata (about 6:1 on the ground; lowest allowed) |
| `LINE` | `#5D6792` | Card outlines, dividers (rgba(138,150,200,.25) on the ground) |
| `LINE_SOFT` | `#1F2540` | Dividers between list rows |
| `TRACK` | `#56738A` | Unlit part of a progress line, scroll bar handle |
| `FIELD_BG`, `SURFACE`, `SURFACE_HOVER`, `SELECTED_BG` | barely off the ground | Text fields, menus, a row under the mouse, a selected row. Cards have no fill |

**Five themes** (the approved media kit, 2026-12-21): Igloo (the default, the table above), Dark
(black and violet), Hearth (warm dark brown, lamp-light lines), Aurora (spruce green, orchid lines)
and Daylight (ink on snow, the light one, no glow). Banada picks in Settings, Banada Panel with its
title-bar button. **Banada Admin is always Igloo**, like the app; the violet ADMIN tag, its name in the taskbar and its icon tell them apart. Each is
a `Look` in `tokens.rs` holding every colour: text at least 4.5:1 on all surfaces, lines and tracks 3:1.

Screens never name a colour constant (a test in `tokens.rs` checks): they ask `accent()`, `look()`
for surfaces and lines, and `kit::pal::*` for text and meanings, so they follow the theme. Admin's
screens use `admin-gui/src/theme.rs`.

Drawings (igloo, buddies, the games) are written in Igloo's colours and keep them in the dark
themes. On Daylight `sprite::themed` inks them; a new colour in a drawing needs its pair in
`sprite::INKED`. The title bar's mark takes the theme's accent.

The older names stay as aliases so screens build unchanged; new code should use the Line Igloo
names. Status colours only for status, never decoration.

### Shape, glow, spacing
- **Everything is outline:** 1 to 2 px neon borders, softly rounded corners (`radius::CARD`
  14, `radius::BUTTON` 10), no filled or see-through cards, no drop shadows (menus keep a dark
  shadow only to lift off the page). Less boxy means fewer boxes inside boxes and more open
  space, never a fill. Compact, not cramped: a card's margin is 16 up and down,
  20 sideways.
- **Glow** (`ui/src/paint.rs`): egui can't blur, so a glow is the same line drawn again,
  wider and fainter: `neon_line`, `neon_closed`, `neon_circle`, and `neon_rect` (glow outside
  and inside, like CSS `box-shadow: 0 0 14px c, inset 0 0 14px c`). Text glow is `glow_text` /
  `glow_galley` (faint copies in a ring behind the letters).
- Spacing: 8-point grid, `space::{XS 4, S 8, M 16, L 24, XL 32, XXL 48}`. Page margins
  `PAGE_MARGIN_X` 40 and `PAGE_MARGIN_TOP` 20.
- Wide screens: pages reflow into two columns (`kit::split_wide`, from about 1100 points).

### Type (`ui/src/fonts.rs`, all embedded from `ui/assets/fonts/`)
- **Yellowtail** (Apache 2.0) via `script`: the logo and page titles **only**. Warm white with
  a coral glow. Titles 52 px, signpost logo 34 to 54 px, Home greeting 40 px.
- **DM Mono** (SIL OFL) via `mono` / `mono_bold`: everything functional: labels, navigation,
  tags, buttons, versions, counts. Labels are capitals with wide letter spacing (`spaced_job`,
  `mono_label`: 0.12 to 0.3 em), 11 to 14 px.
- **DM Sans** (SIL OFL) via `text` (400), `text_medium` (500, names in lists), `text_strong`
  (700): body and names, 14 to 16 px. Static cuts of Google's variable font (egui can't pick a
  weight from a variable font); remake them with `fonttools varLib.instancer` if needed.
- No Inter.

---

## 2. Layout

```
+---------------------+--------------------------------------------+
| Banada (script)     |  EYEBROW IN MONO CYAN            [ACTION]  |
|                     |  Title (script)                            |
| 01  Home            |  one line of body text                     |
| 02  Mods            |                                            |
| 03  Minecraft       |  content: lists with 1 px dividers,        |
| 04  Downloads       |  outline cards                             |
| 05  Activity  .     |                                            |
| 06  Settings        |                                            |
|                     |                                            |
| BANADA 0.5.0        |                                            |
| SIGNED BY SERVER    |                                            |
| CHECKED 20:05       |                                            |
+---------------------+--------------------------------------------+
```

- **Title bar** (`window::title_bar`, 36 px, ground): only the window buttons. Dragging moves
  the window, double-click maximizes; `window::resize_edges` runs last each frame.
- **Signpost** (Banada's sidebar, `client/src/shell/signpost.rs`): the script logo, one wooden post with a sign
  for each place (Home, the buddy, Games, Minecraft, Mods, Files, Movies; a 3D sticker, the name, and a point to the
  right, every other one a little further right), the buddy on a patch of snow at its foot, and small icons for
  Activity, Request help, Settings and folding. The sign of the page shown glows in the place's own colour. It has no
  ground, edge or line of its own: the page goes on behind it, so a page's ground must be `look().ground` at its left
  edge (Home's village goes on by itself, `Layout::going_on`). 176, 240 and 272 px wide in a 660, 1080 and 1440 high
  window and in between (`signpost::width`); in a low one the gaps close, then the buddy shrinks and goes, then the
  signs get lower. Folded (`FOLDED` 68 px, Ctrl+B) it is only the pictures, with the names as tips to the right; it
  slides for 0.22 s while one look fades into the other. Admin has numbered mono lines (`nav_entry`) instead.
- **Pages** scroll with `page_scroll` (margins inside, so the scroll bar is at the window's
  edge) and start with `page_header_with`: optional mono eyebrow, script title, optional body
  line, actions top-right.
- **Text next to buttons** goes through `split_row`, so it never runs under them.
- **Home:** the neon igloo line drawing (cyan dome and bricks, violet ground, coral door) with the
  buddy on the ground line beside it, a script greeting and one line under it, then Play, the friends' lineup
  (buddies on a violet line, lit up while their owner is here, else at 45 %), the feature cards, Updates and Recent activity.
- **Admin** (redesigned from the owner's approved drawing; built from `ui/src/panes.rs` only): a numbered
  sidebar ("Banada" + ADMIN tag), then each page's tabs at the top. No filled boxes, neon outlines only,
  one big glowing card a page, one coral button a page, a chosen one of several outlined in white. Script
  titles glow. The full width is used (21:9 too), sizes follow the window, pop-ups end in buttons of one
  height, plain words.
- **`ui/src/neon.rs`** is the older Admin style; `banada-panel` and what is not built from panes use it.

## 3. Components (`ui/src/widgets.rs`)

| Widget | Look | Use |
|---|---|---|
| `primary_button` | filled coral with dark mono capitals spaced .25 em, always a glow, more on hover (in Admin and Panel a coral outline) | The one call to action of a screen |
| `secondary_button` | cyan outline, mono capitals, glows on hover | Every other action |
| `small_button` | the same, compact | Actions in rows and banners |
| `badge` (tag) | mono 11 px capitals in a 1 px outline of the tone colour, faint glow. `Tone::Ok` mint, `Warn` amber, `New` coral, `Accent` cyan | "OK", "UPDATED", "NEW", "OFFLINE" |
| `segmented` | two-sided outline switch; the chosen side filled with its colour and dark text | KEEP MINE (mint) / REPLACE (amber) |
| `progress_bar`, `progress_bar_live` | 3 px cyan line with a glow on a `TRACK` line; live adds a travelling light | Progress |
| `progress_line` | the same, with "UPDATING" and "41 / 96" in mono cyan above | Progress with a count |
| `card`, `clickable_card` | 1 px `LINE` outline, no fill; clickable ones turn cyan and glow on hover | Grouped content, Home cards |
| `icon_tile` | cyan line icon in a square outline | Top of a Home card |
| `nav_entry` / `nav_item` | a mono line with a divider under it; the active one cyan with a glowing underline | Admin's and Panel's navigation |
| `icon_button` | a bare muted icon, accent under the mouse, with a tip | Small actions |
| `wheel::Wheel` | names on a drum between two glowing lines, smaller and dimmer away from the middle; no end | Picking a buddy's name |
| `logo`, `script_title`, `heading` | Yellowtail, warm white, coral glow | Logo, page titles |
| `eyebrow`, `section_label`, `mono_label` | mono capitals, cyan (labels) or muted | Over titles and groups |
| `divider` | 1 px `LINE_SOFT` | Between list rows |
| `dashed_note` | dashed outline, coral mono label over muted text | "NEVER TOUCHED" reassurances |
| `on_air_sign` | coral neon "ON AIR", or a dim "OFF AIR" | Admin Publish |
| `dot` | small glowing dot | Online, unread |
| `link` | coloured text, underline on hover | Inline actions |

Lists: rows split by 1 px dividers, a leading cyan line icon (1.6 px stroke) where there is
one, the name in DM Sans 500, the version in mono, a tag on the right.

## 4. States
- **Loading**: spinner + a short sentence. Never a blank page.
- **Empty**: one muted sentence saying what would be here and what to do.
- **Error**: `ERROR` text in plain English (from `core::Error::user_message()`) plus the action
  that fixes it. Never a raw Rust error.
- **Working**: a progress line with the current step, Cancel while it is still possible.
- **Done**: a short `OK` sentence where the work happened, and a notification in Activity.

## 5. Voice
Warm, short, a little playful ("Come on in", "4 friends inside"). Never technical jargon on
friend-facing screens.

The buddy's mint-outlined speech tag is the one place Banada says "I". It says what is up and what to
do about it in one or two short sentences, in the words of its temper.

## 6. Do / don't
- Don't: photos or the raster igloo as a background, gradients, glassmorphism, rounded cards,
  big filled buttons, emoji, Inter, more than one coral thing per screen (row actions are
  `secondary_button` or `small_button`).
- Motion: hover and selection fades (`FADE`, about 0.12 s), progress, and what the player sets going
  (folding the signpost, turning a wheel; at once with Windows' "Animation effects" off). Nothing moves on
  its own when nothing is happening (it would keep the CPU busy).
- The one exception is the **buddy** (approved 2026-12-20): a short trick every few seconds, slow
  breathing while asleep, pacing during an install, and its aura (solid pieces in the buddy's own 3D
  scene, moving at the Graphics setting's rate), and dancing while music plays on the PC (30 pictures a second, with a few notes in its glow). Only
  while the window has the focus, and never with
  Windows' "Animation effects" off.
- The **buddy's games** (approved 2026-12-21) move while they are played. Their pages keep to the rest: neon
  lines on the ground colour, coral only for the one main action (on the Igloo 21 table that is STAND during
  a hand and Deal before and after it, never both). A ride pauses when the window loses the focus.
- Fonts lack some symbols (DM Sans and DM Mono have no ● or ✓): draw them (`dot`, `paint::icon`)
  instead of typing them, or they fall back to egui's font and look out of place.
