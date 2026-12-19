# DankUI Framework (`dankui`)

A modular, high-performance, backend-agnostic **Rust / `egui` GUI Framework** engineered for:
- Standalone frameless transparent desktop apps (`eframe`)
- Internal DXGI D3D11 / D3D12 SwapChain game overlays (`hudhook`, `egui-directx11`, `egui-directx12`)
- Discord bot dashboards, hardware monitors, IPC tools, and diagnostic suites

---

## Core Architecture

```text
dankui/
├── Cargo.toml
├── build.bat
├── crates/
│   ├── dank-ui/                    # Pure egui framework crate (zero backend lock-in)
│   │   ├── assets/                 # Embedded NotoSans, Bungee, FontAwesome Pro (Duotone + Solid)
│   │   └── src/
│   │       ├── lib.rs              # DankUi facade + prelude
│   │       ├── theme.rs            # 5 Strains, custom colors, Global Rounding (0..24), GlowConfig
│   │       ├── icons.rs            # FontAwesome Pro + vector icons + IconTheme slots
│   │       ├── icon_browser.rs     # FontViewer Icon Studio modal
│   │       ├── leaf.rs             # 7-leaflet Bezier emblem
│   │       ├── background.rs       # BackgroundLayer (None, Constellation, MatrixLeafRain, LeafDrift, Vortex, StarfieldWarp, Image)
│   │       ├── shell.rs            # WindowShell (titlebar, footer toasts, 8-way resize, Standalone & Overlay)
│   │       ├── layout.rs           # Compact icon sidebar with spring indicator
│   │       ├── overlay.rs          # Pre-app SplashScreen, auto-sized Modals, LoadingOverlay
│   │       ├── widgets.rs          # Feature cards, switches, sliders, global search, log console
│   │       └── framework/
│   │           ├── mod.rs          # AppRuntime + dynamic splash boot pipeline
│   │           ├── plugin.rs       # Hot-loadable/unloadable DankPlugin trait + PluginRegistry + GlobalSearch
│   │           ├── config.rs       # Typed ConfigStore + dirty tracking + KV import/export
│   │           ├── keybinds.rs     # Focus-safe KeybindRegistry + Hover-to-Keybind
│   │           ├── global_hotkeys.rs # Win32 RegisterHotKey bridge for minimized focus restore
│   │           ├── storage.rs      # Unified Documents/dank/profiles/default.cfg persistence
│   │           └── events.rs       # Ring-buffer LogBuffer, EventBus, Footer NotificationManager
│   └── dank-dx11/                  # Internal DX11 IDXGISwapChain overlay DLL (dank.dll)
└── apps/dankui/                    # Standalone desktop application (dankui.exe)
    └── src/
        ├── main.rs                 # Pre-app splash, icon sidebar, global search, plugins, diagnostics, config
        └── plugins.rs              # Example hot-loadable plugins
```

---

## Key Features

- **Pre-App Animated Splash Screen**: Runs on a transparent viewport *before* the app shell renders while `AppRuntime` executes real dynamic boot steps (`TransparentEmblem` or `FloatingModal` style).
- **Global Rounding (`0px` Square → `24px` Rounded)**: One master `RoundingConfig` scales every border, shadow, glow, card, input, button, toggle, and modal with 100% pixel-aligned `CornerRadius` tessellation.
- **Per-Element Glow Control**: Independently tune blur & intensity for Shell, Buttons, Toggles, Icons, and Cards (plus `Subtle`, `Balanced`, `Neon`, and `Off` presets).
- **Pluggable Background Layers**: Swap between `None`, `AmbientGlow`, `CyberGrid`, `Scanlines`, `Particles`, or custom `Image(TextureId)` clipped strictly inside the shell body.
- **Compact Icon Sidebar + Global Search**: Large `20px` vector icons with hover tooltips and a gliding vertical neon indicator bar, paired with live global search across all loaded plugins, dynamic settings, and Config sections.
- **Zero-Shift Bottom Footer Notifications**: Auto-expiring status toasts render directly in the bottom footer bar with a countdown hairline.
- **8-Way Edge/Corner Resizing + Effortless Drag**: Non-selectable UI labels (`selectable_labels = false`) keep the entire titlebar smooth to drag, with 8-way edge/corner resize handles in Standalone mode and corner resize in Overlay mode.
- **Hot-Loadable Plugin System**: Implement `DankPlugin` to register dynamic settings (`ConfigStore`), hotkeys (`KeybindRegistry`), event hooks (`EventBus`), and custom modal UI — hot-load or unload plugins in real time with zero leaks.

---

## Quick Start

```powershell
cargo run -p dankui
```
