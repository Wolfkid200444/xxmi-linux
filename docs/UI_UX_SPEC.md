# XXMI Linux (`xxmi-linux`) — Authentic XXMI Launcher UI/UX Specification

> **Design North Star:** Official [`SpectrumQT/XXMI-Launcher`](https://github.com/SpectrumQT/XXMI-Launcher) adapted natively for Linux (Tauri + React 19 + TypeScript + Tailwind CSS v4 + `lucide-react`).  
> **Window Dimensions:** Default `1280 × 720` · Minimum `960 × 600` (16:9 game-launcher canvas).

---

## 0. Core Design Mandate — Real XXMI, Zero "AI SaaS Dashboard"

The previous layout looked like a generic AI-generated SaaS dashboard (224px left sidebar, 3-tab header, card grids, preflight checklist boxes). **Delete all of that.**

**XXMI Linux MUST look and feel like the real official XXMI Launcher:**

1. **Full-Bleed Anime Game Artwork Canvas:** The entire `1280 × 720` window is the crisp, full-bleed official wallpaper (`/theme/backgrounds/background-image-{xxmi,gimi,srmi,wwmi,zzmi,himi,efmi}.webp`). Only subtle top and bottom dark vignette gradients frame the controls so the artwork breathes unobstructed in the center.
2. **No Left Sidebar, No Dashboard Cards, No Preflight Boxes on the Canvas:** Never put a permanent left sidebar, multi-tab header, or status card grid on top of the wallpaper.
3. **Thin Official XXMI Top Bar (`48px`):** Translucent dark strip at the top with the **XXMI** Home button, compact official **`game-tile-*.png`** importer switcher thumbnails on the left, and minimal utility icon buttons (**Packages**, **Launchers**, **Logs**, **Settings**) on the right.
4. **Iconic XXMI Bottom Action Bar:** Anchored along the bottom over a smooth dark fade — compact quick-action buttons on the left (`Mods`, `Wrapper`, `Open Folder`), and the signature **Tools** square flyout button + bold warm-gold **Start** (or **Install** / **Update**) button on the right.
5. **Authentic Flat XXMI Dark Overlays:** Clicking **Settings**, **Mods**, **Launchers**, **Packages**, or **Logs** opens a centered, flat dark modal (`#1f2024` / `#24252a` / `#2c2e33`, matching official `SettingsFrame` & `custom-tkinter-theme.json`) over a `55%` black scrim. Every single Linux bridge feature remains 100% accessible inside these clean overlays.

---

## 1. Official Assets, Typography & Color Tokens

### 1.1 Bundled GPL-3.0 Theme Assets (`public/theme/`)

All official XXMI assets are already present in `public/theme/` and served from `/theme/...`:

| Asset Category | Exact Public Paths | Usage |
| :--- | :--- | :--- |
| **Wallpapers** | `/theme/backgrounds/background-image-xxmi.webp`<br>`/theme/backgrounds/background-image-gimi.webp`<br>`/theme/backgrounds/background-image-srmi.webp`<br>`/theme/backgrounds/background-image-wwmi.webp`<br>`/theme/backgrounds/background-image-zzmi.webp`<br>`/theme/backgrounds/background-image-himi.webp`<br>`/theme/backgrounds/background-image-efmi.webp` | Full-bleed `inset-0 w-full h-full object-cover` window canvas |
| **Game Tiles** | `/theme/tiles/game-tile-gimi.png`<br>`/theme/tiles/game-tile-srmi.png`<br>`/theme/tiles/game-tile-wwmi.png`<br>`/theme/tiles/game-tile-zzmi.png`<br>`/theme/tiles/game-tile-himi.png`<br>`/theme/tiles/game-tile-efmi.png`<br>`/theme/tiles/game-tile-background.png` | Home screen 6-tile game picker + Top Bar compact importer switcher thumbnails |
| **Fonts** | `/theme/fonts/Asap.ttf`<br>`/theme/fonts/Segoe UI.ttf` | `Asap` for display titles, Start button, toolbar flyout, badges; `Segoe UI` for Settings/Modals body & form controls |

### 1.2 Official XXMI Color Palette

Directly derived from official `SpectrumQT/XXMI-Launcher` (`SettingsFrame`, `ToolBarFrame`, `custom-tkinter-theme.json`). **Do not use blue-tinted Tailwind slate (`#0f172a` / `#151923`) or SaaS blue primary buttons.**

| Token | Value | Official XXMI Equivalent & Usage |
| :--- | :--- | :--- |
| `--xxmi-bg-canvas` | `#121316` | Fallback behind full-bleed wallpaper |
| `--xxmi-modal-rail` | `#1f2024` | `SettingsTabsListFrame` — left tab sidebar in Settings & modal headers |
| `--xxmi-modal-body` | `#24252a` | `SettingsTabContentFrame` — main overlay content background |
| `--xxmi-section` | `#2c2e33` | `SettingsSectionFrame` — flat grouped option blocks inside overlays |
| `--xxmi-control` | `#2b2c30` | `CTkButton` / `CTkEntry` — inputs, secondary buttons, dropdowns |
| `--xxmi-control-hover` | `#3b3e40` | `CTkButton.hover_color` — hovered secondary buttons & tab items |
| `--xxmi-separator` | `#3d3f44` | `Separator` — hairline dividers inside overlays |
| `--xxmi-border-subtle` | `rgba(255, 255, 255, 0.08)` | Modal outer frame, top bar hairline, card borders |
| `--xxmi-border-control` | `#565b5e` | Focused/default input & button borders inside overlays |
| `--xxmi-terminal` | `#141518` | Live log output & `--wrap` command well |
| `--xxmi-text` | `#e5e5e5` | Primary text (`#ffffff` on hover/headings over wallpaper) |
| `--xxmi-text-secondary` | `#aaaaaa` | Section labels, helper descriptions, inactive tabs |
| `--xxmi-text-muted` | `#707070` | Disabled text, version strings, timestamps |
| `--xxmi-gold` | `#f0b93c` | Iconic primary **Start / Install** CTA fill |
| `--xxmi-gold-hover` | `#f7ca59` | Primary CTA hover fill |
| `--xxmi-gold-active` | `#d9a228` | Primary CTA pressed fill |
| `--xxmi-gold-fg` | `#141518` | High-contrast dark text on gold CTA (`> 10:1` WCAG AAA) |
| `--xxmi-ready` | `#34d399` | Ready dot, bound prefix verified, copied confirmation |
| `--xxmi-warn` | `#f0b93c` | Update available dot, DX11 flag warning, unbound notice |
| `--xxmi-danger` | `#ff3636` | Official XXMI error/warning red (`UnsafeModeText` / `OptionWidgetErrorLabel`) |
| `--xxmi-info` | `#38bdf8` | Active running indicator, download progress |

### 1.3 Copy-Paste Tailwind CSS v4 Stylesheet (`src/index.css`)

```css
@import "tailwindcss";

@font-face {
  font-family: "Asap";
  src: url("/theme/fonts/Asap.ttf") format("truetype");
  font-weight: 100 900;
  font-style: normal;
  font-display: swap;
}

@font-face {
  font-family: "Segoe UI";
  src: url("/theme/fonts/Segoe UI.ttf") format("truetype");
  font-weight: 100 900;
  font-style: normal;
  font-display: swap;
}

@theme {
  --font-display: "Asap", "Segoe UI", system-ui, sans-serif;
  --font-sans: "Segoe UI", "Asap", system-ui, -apple-system, sans-serif;
  --font-mono: "JetBrains Mono", "Fira Code", "Consolas", ui-monospace, monospace;
}

:root {
  --xxmi-bg-canvas: #121316;
  --xxmi-modal-rail: #1f2024;
  --xxmi-modal-body: #24252a;
  --xxmi-section: #2c2e33;
  --xxmi-control: #2b2c30;
  --xxmi-control-hover: #3b3e40;
  --xxmi-separator: #3d3f44;
  --xxmi-border-subtle: rgba(255, 255, 255, 0.08);
  --xxmi-border-control: #565b5e;
  --xxmi-terminal: #141518;

  --xxmi-text: #e5e5e5;
  --xxmi-text-secondary: #aaaaaa;
  --xxmi-text-muted: #707070;

  --xxmi-gold: #f0b93c;
  --xxmi-gold-hover: #f7ca59;
  --xxmi-gold-active: #d9a228;
  --xxmi-gold-fg: #141518;

  --xxmi-ready: #34d399;
  --xxmi-warn: #f0b93c;
  --xxmi-danger: #ff3636;
  --xxmi-info: #38bdf8;
}

html, body, #root {
  width: 100%;
  height: 100%;
  margin: 0;
  padding: 0;
  overflow: hidden;
  background-color: var(--xxmi-bg-canvas);
  color: var(--xxmi-text);
  font-family: var(--font-sans);
  user-select: none;
  -webkit-font-smoothing: antialiased;
}

/* Official XXMI thin neutral scrollbar */
::-webkit-scrollbar { width: 6px; height: 6px; }
::-webkit-scrollbar-track { background: transparent; }
::-webkit-scrollbar-thumb { background: #55585e; border-radius: 9999px; }
::-webkit-scrollbar-thumb:hover { background: #6e727a; }
```

---

## 2. Main Window Architecture (`1280 × 720` Default, `960 × 600` Min)

### 2.1 Visual Layout — Importer View (`gimi | srmi | wwmi | zzmi | himi | efmi`)

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ [XXMI]  [GIMI tile] [SRMI] [WWMI] [ZZMI] [HIMI] [EFMI]     v0.1.0 [📦][🎮4][>_][⚙] │  <- TopBar (48px)
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│                                                                              │
│                      FULL-BLEED OFFICIAL GAME WALLPAPER                      │
│                  (/theme/backgrounds/background-image-<id>.webp)             │
│                                                                              │
│                        (completely clean & unobstructed)                     │
│                                                                              │
│                                                                              │
│  GIMI  Genshin Impact                                                        │
│  [● AAGL · wine-dwproton-wow64  ▾]     (clickable Launcher Pill)             │
│  LAUNCHER v0.1.0   XXMI v0.6.1   GIMI v1.5.2                                 │
├──────────────────────────────────────────────────────────────────────────────┤
│  [🧩 Mods (12)]  [📋 Wrapper]  [📁]             [↑]  [🔧]  [  ▶  Start   ]   │  <- BottomBar
└──────────────────────────────────────────────────────────────────────────────┘
  (Flush 5px progress bar + status text along bottom edge only during download/launch)
```

### 2.2 Visual Layout — Home View (`activeView === "xxmi"`)

```text
┌──────────────────────────────────────────────────────────────────────────────┐
│ [XXMI*] [GIMI tile] [SRMI] [WWMI] [ZZMI] [HIMI] [EFMI]     v0.1.0 [📦][🎮4][>_][⚙] │  <- TopBar (48px)
├──────────────────────────────────────────────────────────────────────────────┤
│                                                                              │
│                      FULL-BLEED OFFICIAL XXMI WALLPAPER                      │
│                 (/theme/backgrounds/background-image-xxmi.webp)              │
│                                                                              │
│                                                                              │
│  Select Games To Mod:                                                        │
│  ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐ ┌─────────┐    │
│  │  GIMI ● │ │  SRMI ● │ │  WWMI ◐ │ │  ZZMI   │ │  HIMI   │ │  EFMI   │    │
│  │ (art)   │ │ (art)   │ │ (art)   │ │ (art)   │ │ (art)   │ │ (art)   │    │
│  └─────────┘ └─────────┘ └─────────┘ └─────────┘ └─────────┘ └─────────┘    │
│                                                                              │
│  LAUNCHER v0.1.0                                      4 Launchers Detected   │
└──────────────────────────────────────────────────────────────────────────────┘
```

### 2.3 Full-Bleed Wallpaper & Vignette Layer

- Root container: `relative w-screen h-screen overflow-hidden bg-[#121316]`
- Wallpaper `<img>`:
  - `src={activeView === "xxmi" ? "/theme/backgrounds/background-image-xxmi.webp" : `/theme/backgrounds/background-image-${activeView}.webp`}`
  - `className="absolute inset-0 w-full h-full object-cover object-center select-none pointer-events-none transition-opacity duration-300"`
- Subtle top & bottom protective vignettes (never dim the middle of the artwork):
  - Top vignette: `pointer-events-none absolute inset-x-0 top-0 h-28 bg-gradient-to-b from-black/75 via-black/30 to-transparent`
  - Bottom vignette: `pointer-events-none absolute inset-x-0 bottom-0 h-60 bg-gradient-to-t from-black/88 via-black/45 to-transparent`

---

## 3. Canvas Chrome Components

### 3.1 Official XXMI Top Bar (`TopBar.tsx`, `h-12` / `48px`)

- Container: `relative z-20 h-12 px-4 bg-black/50 backdrop-blur-[6px] border-b border-white/[0.07] flex items-center justify-between gap-3`
- **Left Cluster (`flex items-center gap-2 min-w-0`):**
  1. **XXMI Home Button:**
     - Compact pill/button (`h-8 px-2.5 rounded-md flex items-center gap-1.5 font-display font-bold text-[13px] tracking-wider transition-all cursor-pointer`).
     - Active (`activeView === "xxmi"`): `bg-white/15 text-white border border-white/25`.
     - Inactive: `text-white/75 hover:text-white hover:bg-white/10 border border-transparent`.
     - Tooltip: `"XXMI Home — Select Game"`.
  2. **Divider:** `h-5 w-px bg-white/15 mx-0.5`
  3. **Importer Switcher Tiles (6 items: `gimi`, `srmi`, `wwmi`, `zzmi`, `himi`, `efmi`):**
     - Uses official `/theme/tiles/game-tile-${id}.png` artwork thumbnails!
     - Dimensions: `relative w-[54px] h-[30px] rounded-[5px] overflow-hidden border transition-all cursor-pointer shrink-0`
     - Inactive: `border-white/15 opacity-70 brightness-75 hover:opacity-100 hover:brightness-100 hover:border-white/45`
     - Active (`activeView === id`): `border-[#f0b93c] opacity-100 brightness-105 ring-1 ring-[#f0b93c]/60 shadow-[0_0_12px_rgba(240,185,60,0.35)]`
     - Top-right `6px` status dot inside tile:
       - Ready (installed + runtime + prefix ready): `bg-[#34d399]`
       - Update available: `bg-[#f0b93c]`
       - Installed but unbound: `border border-[#f0b93c] bg-black/70`
       - Not installed: hidden (keeps tiles clean)
     - Tooltip: e.g. `"GIMI — Genshin Impact"`
- **Center Warning Indicator (only if relevant, matching official `UnsafeModeText`):**
  - If `activeView !== "xxmi"` and `dxWarn` (DX11 flag disabled on a game requiring DX11): subtle clickable red/amber text `DX11 Flag Off` (`font-display text-xs text-[#ff3636] hover:underline`, clicking enables DX11 or opens Settings).
- **Right Cluster (`flex items-center gap-1.5 shrink-0`):**
  - **Version text:** `v0.1.0` (`font-mono text-[11px] text-white/45 mr-1.5 hidden min-[1040px]:inline`)
  - **4 Icon Utility Buttons** (each `relative h-8 min-w-8 px-2 rounded-md flex items-center justify-center gap-1.5 text-white/75 hover:text-white hover:bg-white/10 transition-colors cursor-pointer`):
    1. **Packages / Updates** (`Package`, `16px`): shows a `7px` `#f0b93c` dot at top-right if any package has an update available.
    2. **Launchers** (`Gamepad2` or `Radar`, `16px`): shows compact count next to icon (`text-[11px] font-mono text-white/70`, e.g. `4`).
    3. **Logs** (`Terminal`, `16px`): shows pulsing `#38bdf8` dot when a game is running, or `#ff3636` dot when `unread` `ERR` output arrived.
    4. **Settings** (`Settings`, `16px`): opens the official XXMI split Settings overlay.

### 3.2 Home View — 6-Tile Official Game Picker (`HomeCanvas.tsx`)

Shown only when `activeView === "xxmi"` over `/theme/backgrounds/background-image-xxmi.webp`:

- Positioned in the lower third just like official `LauncherFrame` (`SelectGameText` + `GameTileButton` row):
  - Container: `relative z-10 flex-1 flex flex-col justify-end px-8 pb-7`
- **Heading:** `"Select Games To Mod:"` (`font-display font-bold text-[22px] text-white tracking-tight drop-shadow-[0_2px_8px_rgba(0,0,0,0.85)] mb-4`)
- **6-Tile Row:** `grid grid-cols-3 min-[1060px]:grid-cols-6 gap-3.5`
- **Each `GameTileCard`:**
  - `group relative aspect-[180/100] rounded-[10px] overflow-hidden border border-white/20 bg-black/40 shadow-[0_6px_20px_rgba(0,0,0,0.55)] transition-all duration-150 hover:scale-[1.03] hover:border-white/70 cursor-pointer`
  - Image: `/theme/tiles/game-tile-${id}.png` with `w-full h-full object-cover brightness-85 group-hover:brightness-105 transition-all`
  - Bottom scrim: `absolute inset-x-0 bottom-0 h-10 bg-gradient-to-t from-black/85 to-transparent flex items-end justify-between px-2.5 pb-1.5`
  - Bottom-left text: Importer code (`GIMI`, `font-display font-bold text-xs tracking-wide text-white`)
  - Bottom-right status pill:
    - Ready: green dot + `"Ready"` (`text-[10px] text-[#34d399]`)
    - Bound/Installed: `"Bound"` or `"Update"` (`text-[10px] text-[#f0b93c]`)
    - Not installed: `"Install"` (`text-[10px] text-white/55`)
- **Bottom Footer Strip (below tiles, `mt-5 flex items-center justify-between text-[11px] font-mono text-white/55`):**
  - Left: `LAUNCHER v0.1.0`
  - Right: Clickable `"4 Linux Launchers Detected"` (opens Launchers overlay)

### 3.3 Importer View — Minimal Bottom-Left Info & Bottom Action Bar (`ImporterCanvas.tsx`)

Shown when `activeView` is one of `gimi | srmi | wwmi | zzmi | himi | efmi`:

- Layout: `relative z-10 flex-1 flex flex-col justify-end px-7 pb-6`
- **Minimal Bottom-Left Info Overlay (sits directly above the bottom action row, `mb-5`):**
  1. **Title Line (`flex items-baseline gap-3`):**
     - Importer Code: `GIMI` (`font-display font-bold text-[32px] leading-none text-white drop-shadow-[0_2px_10px_rgba(0,0,0,0.9)]`)
     - Game Name: `Genshin Impact` (`font-display font-medium text-[15px] text-white/80 drop-shadow-[0_1px_6px_rgba(0,0,0,0.9)]`)
  2. **Sleek Clickable Launcher Pill (`mt-2.5`):**
     - `inline-flex items-center gap-2 h-8 px-3 rounded-md bg-black/60 hover:bg-black/75 backdrop-blur-sm border border-white/15 hover:border-white/35 text-[12.5px] text-[#e5e5e5] transition-all cursor-pointer`
     - **When bound:** Green dot (`bg-[#34d399]` if `prefixReady`, else `#f0b93c`) + **`AAGL · wine-dwproton-wow64`** (or `Steam · Proton Experimental`) + `ChevronDown` (`14px`, `text-white/50`).
     - **When unbound:** Amber dot (`bg-[#f0b93c]`) + **`Select Launcher…`** + `ChevronDown`.
     - **Click behavior:** Opens the **Launchers Overlay** directly to the bind/picker view for the active importer!
  3. **Official XXMI Version Strip (`mt-2 flex items-center gap-4 font-mono text-[11px] text-white/55`):**
     - `LAUNCHER v0.1.0` · `XXMI ${version(versions["xxmi-libs"])}` · `${code} ${version(versions[id])}`
     - Clicking any version opens the **Packages Overlay**.

- **Iconic XXMI Bottom Action Bar (`flex items-center justify-between gap-4`):**
  - **Left Quick-Action Cluster (`flex items-center gap-2`):**
    1. **`Mods (12)` Button:** `h-10 px-3.5 rounded-md bg-black/55 hover:bg-black/75 backdrop-blur-sm border border-white/15 hover:border-white/30 text-[13px] font-display font-semibold text-[#e5e5e5] flex items-center gap-2 transition-colors cursor-pointer` (`Puzzle` icon + `Mods` + tabular count badge `(12/16)`). Opens **Mods Overlay**.
    2. **`Wrapper` Button:** Same dark translucent style (`Copy` icon + `"Wrapper"`). **One-click copies** `wrapper` (`xxmi-linux --wrap <id> -- %command%` or full AppImage path) to clipboard; transitions to green `Check` + `"Copied"` for `1800ms`.
    3. **`Open Folder` Icon Button:** `h-10 w-10 rounded-md bg-black/55 hover:bg-black/75 backdrop-blur-sm border border-white/15 hover:border-white/30 flex items-center justify-center text-white/80 hover:text-white cursor-pointer` (`FolderOpen` `16px`, tooltip `"Open Importer Folder"`).
  - **Right Iconic XXMI Action Group (`flex items-center gap-2 relative`):**
    1. **Update Button (conditional — shown only when `available(id)` is true, matching official `UpdateButton`):**
       - `h-[52px] w-[52px] rounded-lg bg-black/65 hover:bg-[#2c2e33] border border-[#f0b93c]/70 text-[#f0b93c] flex items-center justify-center shadow-lg transition-all cursor-pointer` (`ArrowUpCircle` / `Download` `22px`, tooltip `"Update package to latest version"`).
    2. **Tools Flyout Button (matching official `ToolsButton` + `ToolBarFrame`):**
       - `h-[52px] w-[46px] rounded-lg bg-[#1f2024]/90 hover:bg-[#2c2e33] border border-white/15 hover:border-white/30 text-[#e5e5e5] flex items-center justify-center shadow-lg transition-all cursor-pointer` (`Wrench` or `MoreVertical` `18px`).
       - Clicking toggles the **Upward ToolBar Flyout** (`absolute bottom-[60px] right-0 w-[230px] rounded-[12px] bg-[#141518]/92 backdrop-blur-md border border-white/12 p-1.5 shadow-2xl z-30`):
         - `Repair / Install 3dmloader` (`Wrench` icon — installs missing `3dmloader`/`xxmi-libs` or repairs active importer)
         - `Open d3dx.ini` (`FileCode2` icon — calls `backend.openImporterItem(id)`)
         - `Open Mods Folder` (`FolderOpen` icon — calls `backend.openFolder("mods", id)`)
         - `Check for Updates` (`RefreshCw` icon — calls `check()`)
         - `Scan Launchers` (`Radar` icon — calls `rescan()` + opens Launchers overlay)
         - `View Live Logs` (`Terminal` icon — opens Logs overlay)
       - Each item styled like official `ToolsBarButton`: `w-full h-9 px-2.5 rounded-md flex items-center gap-2.5 font-display text-[13.5px] text-[#cccccc] hover:text-white hover:bg-white/10 transition-colors cursor-pointer`.
       - Closes on item click, outside click, or `Escape`.
    3. **Primary CTA Button (`Start` / `Install` / `Select Launcher` / `Running…`):**
       - `h-[52px] min-w-[210px] px-7 rounded-lg font-display font-bold text-[20px] tracking-wide flex items-center justify-center gap-2.5 shadow-[0_6px_24px_rgba(0,0,0,0.55),inset_0_1px_0_rgba(255,255,255,0.35)] transition-all cursor-pointer disabled:opacity-60 disabled:cursor-not-allowed`
       - **Gold Active Style:** `bg-[#f0b93c] hover:bg-[#f7ca59] active:bg-[#d9a228] text-[#141518]`
       - **State Matrix:**
         - `!installed[id]` or `missingRuntime.length > 0` → `Download` + **`Install`** (installs missing runtime + importer)
         - `installing !== null` → `Loader2` (`animate-spin`) + **`Installing…`**
         - `!bound` → `Link2` + **`Select Launcher`** (opens Launchers overlay)
         - `running === id` → `Loader2` (`animate-spin`) + **`Running…`** (opens Logs overlay on click)
         - Ready → `Play` (filled) + **`Start`** (calls `launch()`)

### 3.4 Bottom Download / Launch Progress Strip (Official `BottomBarFrame` Behavior)

Rendered flush at the bottom of the window **only when `installing !== null` or `running !== null`**:
- `absolute inset-x-0 bottom-0 z-30 bg-black/80 backdrop-blur-sm border-t border-white/10`
- Top text row (`px-5 py-1.5 flex items-center justify-between font-sans text-xs text-[#f0f0f0]`):
  - Left: e.g. `"Downloading GIMI…"` / `"Installing 3dmloader…"` / `"Launching GIMI via AAGL…"`
  - Right: e.g. `"64%"` (during download) or `"View Logs"` link (during launch)
- Flush progress bar (`h-[5px] w-full bg-[#1f262d]`):
  - Fill: `h-full bg-[#f0b93c] transition-all duration-150` (indeterminate shimmer when `running` or `checking`).

---

## 4. Official XXMI-Style Dark Overlays (Modals)

All secondary views open as clean, flat dark overlays centered over the blurred/dimmed wallpaper (`fixed inset-0 z-40 bg-black/55 backdrop-blur-[2px] flex items-center justify-center p-6`). Pressing `Escape` or clicking the backdrop (when not dirty/installing) closes the overlay.

### 4.1 Settings Overlay (`SettingsOverlay.tsx`) — Exact `SettingsFrame` Split Layout

- **Dimensions:** `w-full max-w-[940px] h-[560px] max-h-[calc(100vh-80px)] rounded-[16px] bg-[#24252a] border border-white/10 shadow-2xl flex overflow-hidden relative`
- **Close Button (`×`):** Top-right `absolute top-3.5 right-3.5 h-8 w-8 rounded-md text-white/60 hover:text-white hover:bg-white/10 flex items-center justify-center cursor-pointer`.
- **Left Vertical Tab Strip (`w-[220px] shrink-0 bg-[#1f2024] border-r border-white/[0.06] p-4 flex flex-col`):**
  - Title: `"Settings"` (`font-sans text-[20px] text-[#888888] px-2.5 mb-4`, exact match to official `SettingsLabel`)
  - 4 Vertical Tabs (`h-[42px] px-3 rounded-[10px] text-left font-sans text-[14.5px] transition-colors cursor-pointer`):
    - Inactive: `text-[#999999] hover:text-white hover:bg-[#2c2e33]/70`
    - Active: `bg-[#2c2e33] text-white font-medium`
    1. **General / Launcher**
    2. **`<CODE>` (`d3dx.ini`)** (e.g., `GIMI`)
    3. **Wrapper**
    4. **Advanced**
  - Bottom of rail: subtle active importer badge (`GIMI · Genshin Impact`) + data directory link (`Open Data Folder`).
- **Right Scrollable Content Pane (`flex-1 bg-[#24252a] flex flex-col min-w-0`):**
  - Scroll viewport: `flex-1 overflow-y-auto px-6 py-5 space-y-4`
  - Every settings group sits inside an official `SettingsSectionFrame`: `rounded-[12px] bg-[#2c2e33] p-4 space-y-3.5` with a section header label (`text-[13px] font-medium text-[#aaaaaa] mb-1`).

**Tab Contents (100% feature parity with `src/backend.ts` `Settings`):**
1. **General / Launcher Tab:**
   - **Bound Installation:** Shows currently bound launcher, runner, game path, and Wine/Proton prefix + `"Change Launcher"` button (opens Launchers overlay) + `"Unbind"` button.
   - **Direct Launch (`directLaunch`):** Toggle switch (`"Skip launcher UI and invoke runner directly when supported"`).
   - **Directories:** Monospace read-only paths for `dataDir` and `configPath` with `"Open"` buttons (`backend.openFolder("data")`, `backend.openFolder("config")`).
2. **Importer (`<CODE>` / `d3dx.ini`) Tab:**
   - **Hunting Mode (`hunting`):** 3-way segmented control: `Off (0)` | `On (1)` | `Dev (2)` with 1-line helper explaining F10 reload & shader hunting.
   - **Shader Cache (`cacheShaders`):** Switch (`"Cache compiled shaders to reduce stutter"`).
   - **Show Warnings (`showWarnings`):** Switch (`"Display 3DMigoto overlay warnings in-game"`).
   - **Loader Mode (`mode`):** 3-way segmented control: `Auto` | `Hook` | `Inject`.
   - **Force DirectX 11 (`dx11`):** Switch (`"Pass DX11 flags (${meta.dx11Args.join(' ')}) required by 3DMigoto"`).
   - **Utilities:** `"Open Raw d3dx.ini"` button + `"Reset to Defaults"` button.
3. **Wrapper Tab:**
   - **Launch Wrapper Command:** Dark `#141518` monospace code well with `wrapper`, inline `"Copy"` button, and `"Use full AppImage path"` checkbox (`fullPath`).
   - **Launcher Setup Guides:** Compact 4-tab switcher (`Steam` | `Lutris` | `Heroic` | `Bottles`) with crisp 2-step paste instructions.
   - **Resolved Launch Command Preview:** Read-only `#141518` monospace box showing `preview` (or `previewError` in `#ff3636`) so users can verify the exact Wine/Proton command before launching.
4. **Advanced Tab:**
   - **Custom Launch Arguments (`extraArgs`):** Text input / token editor for extra game arguments.
   - **Environment Variables (`env`):** Dynamic `KEY = VALUE` rows with `+ Add Variable` and delete buttons.
   - **Custom Prefix & Runner Override (`override`):** Switch that expands 3 absolute-path inputs: `WINEPREFIX / Compatdata Path`, `Wine / Proton Runner Executable`, `Game Executable Override`.
- **Sticky Save Bar (bottom of right pane, shown only when `dirty === true`):**
  - `shrink-0 px-6 py-3 bg-[#1f2024] border-t border-white/10 flex items-center justify-between`
  - Left: Amber dot + `"Unsaved changes for <CODE>"`
  - Right: `"Discard"` (ghost) + `"Save Changes"` (gold `#f0b93c` button, `text-[#141518] font-semibold`).

### 4.2 Mods Overlay (`ModsOverlay.tsx`)

- **Dimensions:** `w-full max-w-[820px] h-[560px] max-h-[calc(100vh-80px)] rounded-[16px] bg-[#24252a] border border-white/10 shadow-2xl flex flex-col overflow-hidden`
- **Header (`px-5 py-4 bg-[#1f2024] border-b border-white/[0.06] flex items-center justify-between`):**
  - Left: `"<CODE> Mods"` (`font-display font-bold text-[18px] text-white`) + count badge (`12 / 16 enabled`).
  - Right: `"Refresh"` (`RefreshCw`), `"Open Mods Folder"` (`FolderOpen`), Close (`X`).
- **Filter Toolbar (`px-5 py-3 border-b border-white/[0.06] flex items-center justify-between gap-3`):**
  - Search input (`bg-[#141518] border border-[#565b5e]/60 rounded-md h-8 px-3 text-[13px] w-64`).
  - Filter pills: `All` | `Enabled` | `Disabled`.
- **Mod List (`flex-1 overflow-y-auto px-5 py-3 space-y-1.5`):**
  - Each row (`px-3.5 py-2.5 rounded-[10px] bg-[#2c2e33] hover:bg-[#34363c] flex items-center justify-between gap-3 transition-colors`):
    - Left: `Switch` toggle (`enabled`), Mod display name (struck-through & muted when disabled), relative `folder` path in monospace `11px` `#888888`, and subtle `DISABLED_` pill when off.
    - Right: `${iniCount} ini` badge + hover `Open Folder` icon (`backend.openImporterItem(id, mod.folder)`).
- **Empty State:** Centered message with `"Open Mods Folder"` button.

### 4.3 Launchers & Binding Overlay (`LaunchersOverlay.tsx`)

- **Dimensions:** `w-full max-w-[860px] max-h-[calc(100vh-80px)] rounded-[16px] bg-[#24252a] border border-white/10 shadow-2xl flex flex-col overflow-hidden`
- **Header (`px-5 py-4 bg-[#1f2024] border-b border-white/[0.06] flex items-center justify-between`):**
  - Left: `"Launchers & Game Binding"` + subtext `"Attach XXMI Linux to your existing Steam, AAGL, Lutris, Heroic, Bottles, or custom Wine/Proton installs."`
  - Right: `"Rescan All"` (`RefreshCw`, spins when `scanning`), `"+ Custom Prefix"` (opens Custom Path form), Close (`X`).
- **Body (`flex-1 overflow-y-auto p-5 space-y-5`):**
  1. **Section A — Bind Installation for `<CODE>` (shown when an importer is active):**
     - Radio list of detected `Install`s (matching `importerId === id` first, with a toggle to show unmatched/other installs).
     - Each row (`p-3.5 rounded-[10px] bg-[#2c2e33] border transition-colors cursor-pointer`, selected: `border-[#f0b93c] bg-[#f0b93c]/10`):
       - Launcher name (`Steam`, `AAGL`, `Lutris`, etc.) + `Flatpak` tag if applicable + runner chip (`runnerName(install.runner)`).
       - Monospace `gamePath` & `prefix` lines.
       - Right: `"Bound"` gold pill or `"Select"` label (`Unbind` button available on bound row).
  2. **Section B — All 11 Supported Linux Launchers:**
     - Compact 2-column grid (`grid-cols-1 sm:grid-cols-2 gap-2.5`) listing all 11 launchers (`steam`, `aagl`, `thrl`, `honkers`, `sleepy`, `wavey`, `lutris`, `heroic`, `bottles`, `faugus`, `custom`), showing green `Detected` vs muted `Not Found`, packaging (`Flatpak`/`Native`), root path, and discovered game badges.
- **Custom Prefix Inline Form (or sub-modal):** Lets the user enter `Name`, `Game Path`, `Executable`, `WINEPREFIX`, and `Runner` (absolute paths) and bind immediately.

### 4.4 Packages Overlay (`PackagesOverlay.tsx`)

- **Dimensions:** `w-full max-w-[740px] max-h-[calc(100vh-80px)] rounded-[16px] bg-[#24252a] border border-white/10 shadow-2xl flex flex-col overflow-hidden`
- **Header:** `"XXMI Packages & Runtime"` + `"Check Updates"` button + Close (`X`).
- **Body (`p-5 space-y-4 overflow-y-auto`):**
  - **Runtime Section (`3dmloader` & `xxmi-libs`):** 2 rows in `#2c2e33` `rounded-[10px]` showing installed version, latest version, progress bar when active, and `Install` / `Update` / `Reinstall`.
  - **Model Importers Section (`GIMI`, `SRMI`, `WWMI`, `ZZMI`, `HIMI`, `EFMI`):** 6 rows with mini `game-tile-*.png` thumbnail (`36×20px`), version status, error note if update check failed, and `Install` / `Update` / `Reinstall`.

### 4.5 Live Logs Overlay (`LogsOverlay.tsx`)

- **Dimensions:** `w-full max-w-[900px] h-[540px] max-h-[calc(100vh-80px)] rounded-[16px] bg-[#1f2024] border border-white/10 shadow-2xl flex flex-col overflow-hidden`
- **Header:** `"Activity & Injection Logs"` + status pill (`Idle` / `Running GIMI…` / `Exit 0` / `Error`) + filter pills (`All`, `OUT`, `ERR`) + `Auto-scroll` toggle + `Copy` + `Clear` + Close (`X`).
- **Next Command Strip:** `bg-[#24252a] border-b border-white/[0.06] px-4 py-2 flex items-center justify-between gap-3` showing `NEXT CMD` + monospace `preview` + `Copy` button.
- **Terminal Viewport:** `flex-1 overflow-y-auto bg-[#141518] px-4 py-3 font-mono text-[12px] leading-5 select-text` (`OUT` in `#cccccc`, `ERR` in `#ff5c5c`).

---

## 5. Component Tree & Store Integration (`src/`)

Align directly with the existing Tauri wire contract in `src/backend.ts` and controller in `src/store.ts`.

### 5.1 Recommended File Structure

```text
src/
├── index.css                     # @font-face (Asap, Segoe UI), Tailwind v4, XXMI palette (§1.3)
├── main.tsx
├── backend.ts                    # Existing Tauri invoke/listen contract (DO NOT break)
├── store.ts                      # Controller hook + Context (add activeView & overlay state)
├── App.tsx                       # Full-bleed wallpaper canvas + TopBar + Home/Importer + Overlays
└── components/
    ├── TopBar.tsx                # 48px translucent bar: XXMI home, 6 game-tile switchers, 4 icons
    ├── HomeCanvas.tsx            # XXMI wallpaper + "Select Games To Mod" 6-tile official grid
    ├── ImporterCanvas.tsx        # Bottom-left title + Launcher Pill + Bottom Action Bar + ToolBar flyout
    ├── ProgressStrip.tsx         # Flush bottom download/launch progress bar
    ├── SettingsOverlay.tsx       # Official XXMI 940×560 split modal (General, Importer, Wrapper, Advanced)
    ├── ModsOverlay.tsx           # Mods search/filter/toggle overlay
    ├── LaunchersOverlay.tsx      # Launcher binder + 11-launcher scanner + Custom Prefix form
    ├── PackagesOverlay.tsx       # 3dmloader, xxmi-libs, and 6 importer packages manager
    ├── LogsOverlay.tsx           # Live stdout/stderr terminal overlay + launch preview
    ├── Toast.tsx                 # Subtle top-center or bottom-center transient toast
    └── ui.tsx                    # XXMI-styled Switch, SegmentedControl, OverlayShell, CopyButton
```

### 5.2 Minimal Store Additions (`src/store.ts`)

Keep all existing backend actions (`rescan`, `bind`, `check`, `install`, `launch`, `refreshMods`, `save`, `edit`, `reload`) intact, and update navigation state to:

- `home: boolean` (default `false` if a game is already bound/installed, or `true` on first launch with no bound games; toggling `XXMI` sets `home = true`, clicking any importer tile sets `id = chosen` and `home = false`).
- `overlay: null | "settings" | "mods" | "launchers" | "packages" | "logs"` (replaces `tab` + `modal` + `logs` drawer split, so every secondary panel opens cleanly as an XXMI dark overlay).
- `settingsTab: "general" | "importer" | "wrapper" | "advanced"` (remembers active tab inside `SettingsOverlay`).

---

## 6. Copy-Paste Tailwind Class Recipes

| Element | Exact Tailwind Classes |
| :--- | :--- |
| **Gold Start / Install CTA** | `h-[52px] min-w-[210px] px-7 rounded-lg bg-[#f0b93c] hover:bg-[#f7ca59] active:bg-[#d9a228] text-[#141518] font-display font-bold text-[20px] tracking-wide flex items-center justify-center gap-2.5 shadow-[0_6px_24px_rgba(0,0,0,0.55),inset_0_1px_0_rgba(255,255,255,0.35)] transition-all cursor-pointer disabled:opacity-60` |
| **Tools Square Button** | `h-[52px] w-[46px] rounded-lg bg-[#1f2024]/90 hover:bg-[#2c2e33] border border-white/15 hover:border-white/30 text-[#e5e5e5] flex items-center justify-center shadow-lg transition-colors cursor-pointer` |
| **Canvas Quick Button (`Mods`, `Wrapper`)** | `h-10 px-3.5 rounded-md bg-black/55 hover:bg-black/75 backdrop-blur-sm border border-white/15 hover:border-white/30 text-[13px] font-display font-semibold text-[#e5e5e5] inline-flex items-center gap-2 transition-colors cursor-pointer` |
| **Launcher Pill (Bottom-Left)** | `inline-flex items-center gap-2 h-8 px-3 rounded-md bg-black/60 hover:bg-black/75 backdrop-blur-sm border border-white/15 hover:border-white/35 text-[12.5px] text-[#e5e5e5] transition-all cursor-pointer` |
| **Overlay Backdrop** | `fixed inset-0 z-40 bg-black/55 backdrop-blur-[2px] flex items-center justify-center p-6` |
| **Overlay Section Box (`SettingsSectionFrame`)** | `rounded-[12px] bg-[#2c2e33] p-4 space-y-3.5` |
| **Overlay Input (`CTkEntry`)** | `w-full h-9 px-3 rounded-[6px] bg-[#2b2c30] border border-[#565b5e] text-[13px] text-[#eeeeee] placeholder:text-[#888888] focus:outline-none focus:border-[#f0b93c] transition-colors` |
| **Overlay Secondary Button (`CTkButton`)** | `h-8 px-3 rounded-[6px] bg-[#2b2c30] hover:bg-[#3b3e40] border border-[#565b5e] text-[13px] text-[#eeeeee] inline-flex items-center gap-1.5 transition-colors cursor-pointer` |
| **Switch Track / Thumb** | Track: `relative inline-flex h-5 w-9 shrink-0 rounded-full transition-colors cursor-pointer` (`bg-[#4a4d50]` off, `bg-[#f0b93c]` on) · Thumb: `pointer-events-none inline-block h-4 w-4 rounded-full shadow transition-transform mt-0.5 ml-0.5` (`bg-[#d5d9de] translate-x-0` off, `bg-[#141518] translate-x-4` on) |

---

## 7. Responsive Behavior & Keyboard Shortcuts

- **`1280 × 720` (Default):** Full 6-column tile row on Home; full labels on all bottom-bar buttons; `940 × 560` Settings overlay.
- **`960 × 600` (Minimum):**
  - Home 6-tile grid wraps cleanly to `grid-cols-3` (`2 × 3`).
  - Top bar hides `v0.1.0` text below `1040px` so all 6 importer tiles and 4 utility icons fit comfortably with zero horizontal overflow.
  - All overlays clamp to `max-h-[calc(100vh-64px)]` and `max-w-[calc(100vw-48px)]`.
- **Keyboard Shortcuts:**
  - `Ctrl+0`: Return to `XXMI` Home screen.
  - `Ctrl+1` .. `Ctrl+6`: Switch directly to `GIMI`, `SRMI`, `WWMI`, `ZZMI`, `HIMI`, `EFMI`.
  - `Ctrl+M`: Open/toggle Mods overlay.
  - `Ctrl+L`: Open/toggle Logs overlay.
  - `Ctrl+,`: Open/toggle Settings overlay.
  - `Escape`: Close active ToolBar flyout or Overlay.

---

## 8. Parity Pack Additions

These additions bring full feature parity with official `SpectrumQT/XXMI-Launcher` (plus Linux-native enhancements) while keeping the full-bleed wallpaper canvas completely unobstructed. Every new control lives strictly inside the existing `TopBar`, `HomeCanvas` tiles, or flat dark `#1f2024` / `#24252a` / `#2c2e33` `SettingsOverlay` sections — **never** as floating cards or banners over the artwork.

### 8.1 Top Bar & Home Canvas (`TopBar.tsx`, `HomeCanvas.tsx`, `ImporterCanvas.tsx`)

- **Hide / Show Importers:**
  - **Home Tile Toggle (`HomeCanvas.tsx`):** Each `GameTileCard` includes a compact top-right eye icon button (`h-6 w-6 rounded-md bg-black/65 hover:bg-black/85 border border-white/15 text-white/75 hover:text-white`, `EyeOff` when visible, `Eye` when hidden) revealed on tile hover (`opacity-0 group-hover:opacity-100 focus:opacity-100`, always visible on hidden tiles). Clicking stops propagation and hides the importer from both the **Top Bar** switcher and the default **Home** grid.
  - **Show Hidden Toggle (`HomeCanvas.tsx`):** Positioned right-aligned on the `"Select Games To Mod:"` heading row (`flex items-center justify-between mb-4`) — shown only when `hiddenCount > 0`. Styled as a quiet translucent pill (`h-7 px-2.5 rounded-md bg-black/45 hover:bg-black/65 border border-white/15 text-[12px] text-white/70 hover:text-white inline-flex items-center gap-1.5 cursor-pointer`) reading `"Show hidden (N)"` / `"Hide unused (N)"`. When toggled on, hidden tiles render at `opacity-50 grayscale` with an always-visible `Eye` restore button so hidden games can always be unhidden.
  - **Settings Mirror:** Also accessible as a compact 6-chip toggle row under **Settings → General / Launcher** (`Visible Importers`) so users can manage visibility from either place.
- **App & Importer Update Indicators:**
  - **App Release Pill (`TopBar.tsx`):** When startup update checks detect a newer `xxmi-linux` GitHub release, render a compact clickable pill in the Top Bar right cluster (in place of or directly beside the muted `v0.1.0` text):
    - Classes: `h-7 px-2.5 rounded-full bg-[#f0b93c]/15 hover:bg-[#f0b93c]/25 border border-[#f0b93c]/50 text-[#f0b93c] font-mono text-[11px] font-medium inline-flex items-center gap-1.5 transition-colors cursor-pointer`
    - Label: `ArrowUpRight` (`12px`) + `v0.2.0 available` (opens the GitHub release URL in the system browser).
  - **Importer Update Button (`ImporterCanvas.tsx`):** When the active importer package (or runtime) has an update available, light up the existing `52 × 52px` **Update** button left of **Tools** (`bg-[#f0b93c]/15 hover:bg-[#f0b93c]/25 border-[#f0b93c] text-[#f0b93c] shadow-[0_0_14px_rgba(240,185,60,0.28)]`) alongside the existing `#f0b93c` dot on the Top Bar **Packages** icon and tile status dot.

### 8.2 Settings → General / Launcher (`SettingsOverlay.tsx`)

Add two flat `#2c2e33` `SettingsSectionFrame` blocks below **Bound Installation** (keeping **Directories** at the bottom):

- **Launcher Behavior (`rounded-[12px] bg-[#2c2e33] p-4 space-y-3.5`):**
  - **On Game Launch:** 3-way segmented control (`bg-[#1f2024] p-0.5 rounded-[7px] border border-[#565b5e]/50`, active pill `bg-[#3b3e40] text-white`, inactive `text-[#aaaaaa]`): `Keep Open` | `Minimize` | `Close`.
  - **Window Mode:** 4-way segmented control (same styling): `Default` | `Borderless` | `Fullscreen` | `Windowed`.
  - **Check for updates on startup:** Standard XXMI `Switch` row (default `On`).
  - **Visible Importers:** Compact horizontal row of 6 importer toggle chips (`GIMI`, `SRMI`, `WWMI`, `ZZMI`, `HIMI`, `EFMI`) synced with the Home tile eye toggle.
- **Linux Launch Enhancers (`rounded-[12px] bg-[#2c2e33] p-4 space-y-3.5`, helper subtitle `"Applied on direct launches"`):**
  - **GameMode (`gamemoderun`):** Standard `Switch` row. If `gamemoderun` is missing from `PATH`, disable the toggle and display a subtle inline hint `"Not installed"` (`text-[11px] text-[#707070] font-mono`).
  - **MangoHud (`mangohud`):** Standard `Switch` row. Same `"Not installed"` muted hint when the binary is absent.

### 8.3 Settings → Importer (`<CODE>` / `d3dx.ini`) (`SettingsOverlay.tsx`)

Preserve existing **Hunting Mode**, **Shader Cache**, **Show Warnings**, **Custom Mods Directory**, **Loader Mode**, and **Force DirectX 11**, and organize the expanded controls into three clean `#2c2e33` `SettingsSectionFrame` blocks:

1. **3DMigoto Overlay & Shaders (`d3dx.ini`):**
   - `Hunting Mode` (`Off (0)` | `On (1)` | `Dev (2)`) — existing
   - `Show Warnings` toggle — existing
   - `Mute Warnings` toggle (default `On` — silences 3DMigoto error beep)
   - `Shader Cache` toggle — existing
   - `Enforce Rendering` toggle (default `On`)
   - `Dump Shaders` toggle (default `Off`)
2. **Injection & Config Files:**
   - `Loader Mode` (`Auto` | `Hook` | `Inject`) & `Force DirectX 11` toggle — existing
   - `Custom Mods Directory` path input + folder picker — existing
   - `Overwrite d3dx.ini` toggle (default `On` — helper: `"Uncheck to preserve manual edits to d3dx.ini"`)
   - `Injection Delay (ms)` compact numeric input (`w-24 h-8 px-2.5 rounded-[6px] bg-[#2b2c30] border border-[#565b5e] text-right font-mono text-[13px] text-[#eeeeee] focus:border-[#f0b93c]`, default `0`, `min={0}`)
3. **Game Auto-Configuration:**
   - `Auto-Configure Game` toggle (default `On` — helper: `"Applies recommended game config (WWMI Engine.ini LOD fix / ZZMI High Character Quality)"`)
   - **WWMI-only** (rendered exclusively when `id === "wwmi"`): `Unlock 120 FPS` toggle (default `Off` — helper: `"Patches GameUserSettings.ini to unlock 120 FPS"`)

### 8.4 Settings → Wrapper — Smart Steam Integration (`SettingsOverlay.tsx`)

Place a dedicated `#2c2e33` `SettingsSectionFrame` (**Steam Launch Options**) directly above the **Launch Wrapper Command** well whenever the active importer is bound to a Steam installation:

- **Status Badge Row (`flex items-center justify-between gap-3`):**
  - Displays a flat status pill (`inline-flex items-center gap-2 px-2.5 py-1 rounded-[6px] bg-[#1f2024] border border-white/[0.08] text-[12px]`):
    - **Clean state:** Emerald dot (`bg-[#34d399]`) + `Steam Launch Options: Clean (Unmodded via Steam, Modded via XXMI)`
    - **Wrapped state:** Gold dot (`bg-[#f0b93c]`) + `Steam Launch Options: Wrapped (Modded via Steam & XXMI)`
- **Action Row (`flex items-center gap-2 flex-wrap`):**
  - **Write to Steam Launch Options** (`h-8 px-3 rounded-[6px] bg-[#2b2c30] hover:bg-[#3b3e40] border border-[#565b5e] text-[13px] text-[#eeeeee] cursor-pointer`): Injects the wrapper into Steam's `localconfig.vdf` while preserving existing user args (e.g., `MANGOHUD=1 gamemoderun`) and creating a `.bak` backup first.
  - **Remove from Steam** (same secondary button style, `hover:border-[#ff3636]/60 hover:text-[#ff3636]`, disabled when already `Clean`): Restores clean Steam launch options.
- **1-Line Helper (`text-[12px] text-[#aaaaaa]`):**
  - *"Optional — leaving Steam untouched lets you play unmodded from Steam and modded when clicking Start in XXMI Linux."*

### 8.5 Settings → Advanced (`SettingsOverlay.tsx`)

Add a `#2c2e33` `SettingsSectionFrame` (**Launch Hooks**) between **Environment Variables** and **Custom Prefix & Runner Override**:

- **Pre-Launch Command:** Full-width monospace input (`CTkEntry` recipe: `w-full h-9 px-3 rounded-[6px] bg-[#2b2c30] border border-[#565b5e] font-mono text-[12.5px] text-[#eeeeee] placeholder:text-[#707070] focus:outline-none focus:border-[#f0b93c]`), placeholder e.g. `Optional shell command run before game launch`.
- **Post-Load Command:** Same full-width monospace input, placeholder e.g. `Optional shell command run after game launch`.
- Both fields participate in the existing `dirty` state and sticky **Save Changes / Discard** footer bar.
