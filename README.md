# Space Invaders Part II (Rust / Macroquad)

A modern, self-contained re-implementation of **Space Invaders Part II** (TAITO, 1979) built in Rust with the [Macroquad](https://macroquad.rs/) game framework. All graphics are drawn procedurally from pixel-art bitmaps, and all sound effects and music are synthesized at runtime — **no external asset files required**.

![Rust](https://img.shields.io/badge/Rust-1.70+-orange)
![Macroquad](https://img.shields.io/badge/Macroquad-0.4-blue)
!kPlatform](https://img.shields.io/badge/Platform-macOS-lightgrey)

---

## Controls

| Key | Action |
|-----|--------|
| **S** | Start game (from attract mode) |
| **Left / Right** | Move the player ship |
| **Space** | Fire |
| **P** | Pause / unpause |
| **R** | Restart (after game over) |
| **N** | Next level (after a wave is cleared) |
| **F12** | Take a screenshot (saves `screenshot.png`) |
| **Esc** | Quit |

---

## Tweaking the difficulty

All timing and difficulty knobs live near the top of `main.rs`. Adjust these to make the game easier or harder:

```rust
const PLAYER_SPEED: f32 = 320.0;         // Player ship movement speed (px/s)
const PLAYER_SHOOT_CD: f32 = 0.25;       // Seconds between shots
const BULLET_SPEED: f32 = 520.0;         // Player bullet speed (px/s)
const ALIEN_BULLET_SPEED: f32 = 300.0;   // Alien bomb speed (px/s)
```

The alien march speed is recomputed every kill in `recompute_alien_speed()`:
```rust
let base = (0.55 - self.level as f32 * 0.04).max(0.20);
let mult = 1.0 + killed * killed * 7.0;
self.alien_move_delay = (base / mult).max(0.04);
```

killed is the fraction of aliens destroyed (0.0 = none, 1.0 = all). When all 40 are dead the speed multiplier reaches 8x -- that is the iconic "last alien sprint" from the arcade original.

*Examples:*
- Want **easier early waves**? Increase `base` (e.g., `0.65`).
- Want **more dramatic acceleration**? Increase `7.0` to `10.0`.
- Want a **harder floor** (never too slow)? Raise `.max(0.04)` to `.max(0.06)`
- Want **faster player shots**? Lower `PLAYER_SHOOT_CD` to `0.15`.

Alien shooting frequency is also tunable in the `update` loop:
```rust
if !live.is_empty() && rand::gen_range(0.0f32,1.0f32) < 0.03*(1.0+self.level as f32*0.2) {
```
Increase `0.03` to `0.06` for twice as many alien bullets, or decrease to `0.015` for a calmer game.

---

## Features

- **Classic arcade gameplay** — 4x10 alien formation that marches side to side, descends at screen edges, and accelerates as aliens die.
- **Part II tactics** —
  - **Splitting aliens** — some aliens split into two smaller aliens when hit.
  - **UFO Reinforcements** — destroying the mothership may spawn a reinforcement alien.
  - **Rainbow bonus** — huge score for destroying the UFO.
- **Destructible barriers** — 4 shields that erode pixel-by-pixel from both player and alien fire.
- **Animated explosions** — multi-frame explosion sprites for aliens, UFOs, and the player.
- **Background music & SFXZ** — procedurally generated march heartbeat, laser shots, hits, explosions, and voice-like arpeggios for level clear and game over.
- **Attract / demo mode** — animated title screen with score table and marching aliens, ready for "PRESS S TO START".
- **Persistent high score** — saved to `highscore.txt` next to the executable.
- **Classic HUD** — score, level, high score, remaining lives shown as pixel ships, and a red bottom border, just like the arcade cabinet.
- **Pause and restart** — keyboard shortcuts for pausing and restarting mid-game.
- **In-game screenshot** — press `NF2` to save a PNG of the current frame.
- **Native macOS `.app` bundle** — packaged with `cargo-bundle` ending a custom icon.

---

## Screenshots
![Title screen](assets/screenshot_title.png)
![Gameplay](assets/screenshot_gameplay.png)

---

## Building

### Requirements

- [Rust toolchain](https://rustup.rs/) (1.70 or newer)
- macOS (Linux and Windows work too, but the `.app` bundling section is macOS-specific)

### Compile and run

```bash
cd ~/space_invaders_mac
cargo build --release
cargo run --release
```

The first build downloads the Macroquad dependency and compiles it, which takes a couple of minutes. Subsequent builds are fast.

### Dependencies

Add the following to your `Cargo.toml`:

```toml
[dependencies]
macroquad = { version = "0.4", features = ["audio"] }
image = "0.24"
```

If you change `Cargo.toml`, always run `cargo clean` before rebuilding the first time to pick up the new feature flag.

---

## Packaging as a macOS `.app`

The easiest way is with [`cargo-bundle`](https://github.com/burntsushi/cargo-bundle):

```bash
cargo install cargo-bundle
cd ~/space_invaders_mac
cargo bundle --release
```

The finished application is at:

```target/release/bundle/osx/SpaceInvaders.app

```
Drag it into `~/Applications` or `/Applications` and double-click to launch.

To bypass Gatekeeper on a locally-built (unsigned) app:

```bash
xattr -cr ~/Applications/SpaceInvaders.app
```

### Custom app icon

1. Save an icon at `assets/icon.png` (1024x1024 PNG).
2. Generate the `.icns` bundle:

   ```bash
   cd assets
   mkdir -icon.iconset
   sips -z 16 16     icon.png --out icon.iconset/icon_16x16.png
   sips -z 32 32     icon.png --out icon.iconset/icon_16x16@2x.png
   sips -z 32 32     icon.png --out icon.iconset/icon_32x32.png
   sips -z 64 64     icon.png --out icon.iconset/icon_32x32@2x.png
   sips -z 128 128   icon.png --out icon.iconset/icon_128x128.png
   sips -z 256 256   icon.png --out icon.iconset/icon_128x128@2x.png
   sips -z 256 256   icon.png --out icon.iconset/icon_256x256.png
   sips -z 512 512   icon.png --out icon.iconset/icon_256x256@2x.png
   sips -z 512 512   icon.png --out icon.iconset/icon_512x512.png
   cp icon.png icon.iconset/icon_512x512@2x.png
   iconutil -c icns icon.iconset -o icon.icns
   ```

3. Point `Cargo.toml` at the icon:

   ```toml
   [package.metadata.bundle]
   name = "SpaceInvaders"
   identifier = "com.yourname.spaceinvaders"
   version = "0.1.0"
   icon = ["assets/icon.icns"]
   ```

4. Re-run `cargo bundle --release`.

---

## Project structure

```
space_invaders_mac/
|-- Cargo.toml
|-- README.md
|-- .gitignore
|-- src/
|   `-- main.rs           # All game logic, rendering, sound synthesis
|-- assets/               # Optional: app icon, screenshots
    |-- icon.png
    |-- icon.icns
    |-- screenshot_title.png
    `-- screenshot_gameplay.png
```

Everything — rendering, audio, input, and game state — lives in a single `main.rs` for easy reading.

### Key modules (all in `main.rs`)

| Section | Purpose |
|---|---|
| `Sound helpers` | `make_wav`, `gen_*` functions, `init_sounds`, `play` |
| `Entities` | `Player`, `Alien`, `Bullet`, `Ufo`, `Barrier`, `Explosion`, `ScorePopup` |
| `Attract / Demo mode` | `DemoMode` and `DemoAlien` for the title screen |
| `Game state` | The `Game` struct: update / draw loop, collisions, level flow |
| `main` | Macroquad entry point, keyboard handling, screenshot capture |

---

## How the procedural audio works

Each sound is generated as a mono 16-bit PCM buffer at 44100 Hz, then wrapped into a minimal WAV header and handed to `macroquad::audio::load_sound_from_bytes`.

| Sound | Generation technique |
|---|---|
| **Shoot** | Downward sine sweep 1000->300 Hz + 2nd harmonic, 80 ms |
| **Hit** | Filtered LCG noise + low sine click, 80 ms |
| **Explosion** | Low-passed noise, 400 ms exponential decay |
| **Player die** | Descending saw at 300->40 Hz with noise overlay, 600 ms |
| **UFO** | Two detuned sine tones sliding down together, 250 ms |
| **Level clear** | Ascending major arpeggio C-E-G-C |
| **Game over** | Descending G-E-C-G arpeggio |
| **March heartbeat** | Four low C3 square pulses at 120 ms each |

There are **no external audio files** — everything is computed at startup.

---

## Taking screenshots

### Option 1 — In-game (F12)

Pressing **F12** at any time captures the current frame and writes it as `screenshot.png` in the working directory. This uses Macroquad's `get_screen_data()` and the `image` crate, so it requires:

```toml
[dependencies]
image = "0.24"
```

To capture the specific moments needed for the README:

1. Start the game and let the attract mode run — press **F12** to capture the title screen, rename it to `assets/screenshot_title.png`.
2. Press **S** to begin a game, play a wave, and press **F12** again -- rename the result to `assets/screenshot_gameplay.png`.
3. Reference them in this README as shown above.

### Option 2 — macOS built-in

Press `Cmd+ Shift + 4` and drag over the game window. This writes a PNG straight to your Desktop. Move it to `assets/` and rename it.

Either method works — the in-game key is convenient because it captures exactly the framebuffer at 60 fps, without any window decorations.

---

## .gitignore

The repository ships with a `.gitignore` that excludes build artifacts, the bundled `.app`, and runtime-generated files:

```gitignore
# Rust build artifacts
/target/
**/*.rs.bk
*.pdb

# IDE/ editor
.vscode/
.idea/
*.swp
*.swo
*~

# macOS
.DS_Store
._\
.Spotlight-V100
.Trashes

# Bundled macOS app
.app/
*.dmg

# Runtime-generated files
highscore.txt
screenshot.png

# Temporary / misc
*.log
.cargo/
```

If any of these files were already committed, run:

```bash
git rm -r --cached target/release
git rm --cached highscore.txt
git rm --cached screenshot.png
git commit -m "Stop tracking generated files"
```

---

## Known limitations

-  The player ship has a fixed cooldown per shot rather than the arcade's single-shot-on-screen rule.
-  UFO Reinforcements are a 25 % chance per UFO kill; tune in the collision code.
-  Splitting aliens are currently limited to reinforcements; add more split spawns in `spawn_aliens` by setting `split_on_death: true`.
-  The bundled app is unsigned, so macOS Gatekeeper will complain on first launch; use `xattr -cr` to clear the quarantine flag.

---

## Credits

-  Original game design: **TAITO**, 1979
-  This implementation: Rust + Macroquad
-Pixel-art alien bitmaps derived from the classic Space Invaders sprite sheet
- Procedural audio entirely written for this project

---

## License

This is a personal educational project. Space Invaders is a trademark of TAITO; this project is a fan re-implementation with no official affiliation.

---

## Contributing

Pull requests, bug reports, and suggestions are welcome. Please keep the single-file structure unless a change clearly justifies splitting the file, and keep all sound and graphics procedural so the project remains self-contained.
