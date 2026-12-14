use macroquad::prelude::*;
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams, Sound};
use std::fs;
use std::path::Path;
use std::sync::OnceLock;

// ---------- Constants ----------
const PLAYER_SPEED: f32 = 320.0;
const PLAYER_SHOOT_CD: f32 = 0.25;
const BULLET_SPEED: f32 = 520.0;
const ALIEN_BULLET_SPEED: f32 = 300.0;
const HIGHSCORE_FILE: &str = "highscore.txt";
const EXPLOSION_DURATION: f32 = 0.8;
const POPUP_DURATION: f32 = 1.5;
const GAME_OVER_RETURN_DELAY: f32 = 15.0;
const WAVE_CLEAR_DURATION: f32 = 2.0;

// ---------- Colors ----------
fn col_cyan()   -> Color { Color::new(0.0, 1.0, 1.0, 1.0) }
fn col_green()  -> Color { Color::new(0.2, 1.0, 0.3, 1.0) }
fn col_red()    -> Color { Color::new(1.0, 0.1, 0.1, 1.0) }
fn col_yellow() -> Color { Color::new(1.0, 1.0, 0.0, 1.0) }
fn col_purple() -> Color { Color::new(0.8, 0.2, 1.0, 1.0) }
fn col_orange() -> Color { Color::new(1.0, 0.5, 0.0, 1.0) }
fn col_white()  -> Color { WHITE }

// ---------- Sound helpers ----------
static SHOOT_SND: OnceLock<Sound> = OnceLock::new();
static HIT_SND: OnceLock<Sound> = OnceLock::new();
static EXPLODE_SND: OnceLock<Sound> = OnceLock::new();
static PLAYER_DIE_SND: OnceLock<Sound> = OnceLock::new();
static UFO_SND: OnceLock<Sound> = OnceLock::new();
static LEVEL_SND: OnceLock<Sound> = OnceLock::new();
static GAME_OVER_SND: OnceLock<Sound> = OnceLock::new();
static MARCH_SND: OnceLock<Sound> = OnceLock::new();

fn make_wav(samples: &[i16], sample_rate: u32) -> Vec<u8> {
    let data_len = samples.len() * 2;
    let file_len = 36 + data_len;
    let mut buf = Vec::with_capacity(file_len);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(file_len as u32 - 8).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&(data_len as u32).to_le_bytes());
    for s in samples {
        buf.extend_from_slice(&s.to_le_bytes());
    }
    buf
}

fn envelope(i: usize, n: usize, attack: f32, release: f32) -> f32 {
    let t = i as f32 / n as f32;
    let a = (t / attack).min(1.0);
    let r = ((1.0 - t) / release).min(1.0);
    a.min(r).max(0.0)
}

fn gen_shoot(sr: u32) -> Vec<i16> {
    let dur = 0.08;
    let n = (dur * sr as f32) as usize;
    let mut phase = 0.0f32;
    (0..n).map(|i| {
        let t = i as f32 / n as f32;
        let f = 1000.0 - 700.0 * t;
        phase += 2.0 * std::f32::consts::PI * f / sr as f32;
        let s = phase.sin() + 0.3 * (2.0*phase).sin();
        let env = envelope(i, n, 0.01, 0.3);
        s * env * 0.25 * 32767.0
    }).map(|v| v as i16).collect()
}

fn gen_hit(sr: u32) -> Vec<i16> {
    let dur = 0.08;
    let n = (dur * sr as f32) as usize;
    let mut phase = 0.0f32;
    let mut seed: u32 = 0x12345678;
    (0..n).map(|i| {
        let t = i as f32 / n as f32;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((seed >> 16) & 0xffff) as f32 / 65535.0 * 2.0 - 1.0;
        let f = 600.0 - 400.0 * t;
        phase += 2.0 * std::f32::consts::PI * f / sr as f32;
        let click = phase.sin() * 0.4;
        let env = envelope(i, n, 0.005, 0.8);
        (noise * 0.4 + click) * env * 0.3 * 32767.0
    }).map(|v| v as i16).collect()
}

fn gen_explosion(sr: u32) -> Vec<i16> {
    let dur = 0.4;
    let n = (dur * sr as f32) as usize;
    let mut seed: u32 = 0xDEADBEEF;
    let mut lp = 0.0f32;
    (0..n).map(|i| {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = ((seed >> 16) & 0xffff) as f32 / 65535.0 * 2.0 - 1.0;
        lp = lp * 0.8 + noise * 0.2;
        let env = envelope(i, n, 0.01, 0.9);
        lp * env * 0.4 * 32767.0
    }).map(|v| v as i16).collect()
}

fn gen_player_die(sr: u32) -> Vec<i16> {
    let dur = 0.6;
    let n = (dur * sr as f32) as usize;
    let mut phase = 0.0f32;
    (0..n).map(|i| {
        let t = i as f32 / n as f32;
        let f = 300.0 * (1.0 - t).powi(2) + 40.0;
        phase += 2.0 * std::f32::consts::PI * f / sr as f32;
        let saw = (phase / (2.0 * std::f32::consts::PI)).fract() * 2.0 - 1.0;
        let env = envelope(i, n, 0.02, 0.9);
        saw * env * 0.35 * 32767.0
    }).map(|v| v as i16).collect()
}

fn gen_ufo(sr: u32) -> Vec<i16> {
    let dur = 0.25;
    let n = (dur * sr as f32) as usize;
    let mut phase1 = 0.0f32;
    let mut phase2 = 0.0f32;
    (0..n).map(|i| {
        let t = i as f32 / n as f32;
        let f1 = 800.0 - 200.0 * t;
        let f2 = 1200.0 - 300.0 * t;
        phase1 += 2.0 * std::f32::consts::PI * f1 / sr as f32;
        phase2 += 2.0 * std::f32::consts::PI * f2 / sr as f32;
        let s = phase1.sin() * 0.6 + phase2.sin() * 0.4;
        let env = envelope(i, n, 0.1, 0.4);
        s * env * 0.2 * 32767.0
    }).map(|v| v as i16).collect()
}

fn gen_level(sr: u32) -> Vec<i16> {
    let notes = [523.25, 659.25, 783.99, 1046.5];
    let note_dur = 0.08;
    let mut out: Vec<i16> = Vec::new();
    for (idx, &f) in notes.iter().enumerate() {
        let n = (note_dur * sr as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..n {
            let t = i as f32 / n as f32;
            phase += 2.0 * std::f32::consts::PI * f / sr as f32;
            let s = phase.sin() + 0.3 * (2.0 * phase).sin();
            let env = envelope(i, n, 0.01, 0.4);
            let tail = if idx == notes.len() - 1 { 1.0 } else { (1.0 - t * 0.3).max(0.0) };
            out.push((s * env * tail * 0.2 * 32767.0) as i16);
        }
    }
    out
}

fn gen_game_over(sr: u32) -> Vec<i16> {
    let notes = [392.0, 329.63, 261.63, 196.0];
    let note_dur = 0.2;
    let mut out: Vec<i16> = Vec::new();
    for &f in notes.iter() {
        let n = (note_dur * sr as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..n {
            phase += 2.0 * std::f32::consts::PI * f / sr as f32;
            let s = phase.sin() + 0.4 * (2.0 * phase).sin();
            let env = envelope(i, n, 0.02, 0.7);
            out.push((s * env * 0.25 * 32767.0) as i16);
        }
    }
    out
}

fn gen_march(sr: u32) -> Vec<i16> {
    let notes = [130.81, 130.81, 130.81, 130.81];
    let note_dur = 0.12;
    let mut out: Vec<i16> = Vec::new();
    for &f in notes.iter() {
        let n = (note_dur * sr as f32) as usize;
        let mut phase = 0.0f32;
        for i in 0..n {
            phase += 2.0 * std::f32::consts::PI * f / sr as f32;
            let p = (phase / (2.0 * std::f32::consts::PI)) % 1.0;
            let s = if p < 0.5 { 1.0 } else { -1.0 } * 0.6;
            let env = envelope(i, n, 0.01, 0.6);
            out.push((s * env * 0.3 * 32767.0) as i16);
        }
    }
    out
}

async fn load_snd(samples: Vec<i16>, sr: u32) -> Sound {
    load_sound_from_bytes(&make_wav(&samples, sr)).await.unwrap()
}

async fn init_sounds() {
    let sr = 44100u32;
    let _ = SHOOT_SND.set(load_snd(gen_shoot(sr), sr).await);
    let _ = HIT_SND.set(load_snd(gen_hit(sr), sr).await);
    let _ = EXPLODE_SND.set(load_snd(gen_explosion(sr), sr).await);
    let _ = PLAYER_DIE_SND.set(load_snd(gen_player_die(sr), sr).await);
    let _ = UFO_SND.set(load_snd(gen_ufo(sr), sr).await);
    let _ = LEVEL_SND.set(load_snd(gen_level(sr), sr).await);
    let _ = GAME_OVER_SND.set(load_snd(gen_game_over(sr), sr).await);
    let _ = MARCH_SND.set(load_snd(gen_march(sr), sr).await);
}

fn play(snd: &OnceLock<Sound>) {
    if let Some(s) = snd.get() {
        play_sound(s, PlaySoundParams { looped: false, volume: 0.5 });
    }
}

fn play_march() {
    if let Some(s) = MARCH_SND.get() {
        play_sound(s, PlaySoundParams { looped: false, volume: 0.4 });
    }
}

// ---------- Entities ----------
struct Player { x: f32, y: f32, w: f32, h: f32, lives: i32, cooldown: f32 }
impl Player {
    fn new() -> Self { Self { x: screen_width()/2.0, y: screen_height()-60.0, w: 44.0, h: 26.0, lives: 3, cooldown: 0.0 } }
    fn rect(&self) -> Rect { Rect::new(self.x-self.w/2.0, self.y-self.h/2.0, self.w, self.h) }
    fn draw(&self, override_x: Option<f32>, override_y: Option<f32>, override_color: Option<Color>) {
        let px = override_x.unwrap_or(self.x);
        let py = override_y.unwrap_or(self.y);
        let c = override_color.unwrap_or_else(col_cyan);
        let by = py + self.h/2.0 - 4.0;
        draw_rectangle(px-20.0, by, 40.0, 6.0, c);
        draw_rectangle(px-14.0, by-6.0, 28.0, 6.0, c);
        draw_rectangle(px-6.0, by-14.0, 12.0, 8.0, c);
        draw_rectangle(px-2.0, by-20.0, 4.0, 6.0, WHITE);
        draw_rectangle(px-22.0, by+2.0, 4.0, 4.0, c);
        draw_rectangle(px+18.0, by+2.0, 4.0, 4.0, c);
    }
}

struct Alien { x: f32, y: f32, alive: bool, color: Color, row: usize, split_on_death: bool }
impl Alien {
    fn rect(&self) -> Rect { Rect::new(self.x-18.0, self.y-12.0, 36.0, 24.0) }
    fn draw(&self) {
        let frame = ((get_time()*3.0) as i64 % 2) as usize;
        let shapes: [&[[u8; 11]; 8]; 3] = [
            &[
                [0,0,0,0,1,1,1,0,0,0,0],
                [0,0,1,1,1,1,1,1,1,0,0],
                [0,1,1,1,1,1,1,1,1,1,0],
                [1,1,0,1,1,1,1,1,0,1,1],
                [1,1,1,1,1,1,1,1,1,1,1],
                [0,0,1,0,0,0,0,0,1,0,0],
                [0,1,0,1,0,0,0,1,0,1,0],
                [1,0,1,0,0,0,0,0,1,0,1],
            ],
            &[
                [0,0,1,0,0,0,0,0,1,0,0],
                [0,0,0,1,0,0,0,1,0,0,0],
                [0,0,1,1,1,1,1,1,1,0,0],
                [0,1,1,0,1,1,1,0,1,1,0],
                [1,1,1,1,1,1,1,1,1,1,1],
                [1,0,1,1,1,1,1,1,1,0,1],
                [1,0,1,0,0,0,0,0,1,0,1],
                [0,0,0,1,1,0,1,1,0,0,0],
            ],
            &[
                [0,0,0,1,1,1,1,1,0,0,0],
                [0,1,1,1,1,1,1,1,1,1,0],
                [1,1,1,1,1,1,1,1,1,1,1],
                [1,1,1,0,0,0,0,0,1,1,1],
                [1,1,1,1,1,1,1,1,1,1,1],
                [0,0,0,1,1,0,1,1,0,0,0],
                [0,0,1,1,0,1,0,1,1,0,0],
                [0,1,1,0,0,0,0,0,1,1,0],
            ],
        ];
        let shape = match self.row { 0=>shapes[0], 1|2=>shapes[1], _=>shapes[2] };
        let px = 2.5;
        let ox = self.x - 11.0*px/2.0;
        let oy = self.y - 8.0*px/2.0;
        for r in 0..8 {
            for c in 0..11 {
                if shape[r][c] == 1 {
                    let shift = if r >= 6 && frame == 1 {
                        if c < 5 { -1.5 } else { 1.5 }
                    } else { 0.0 };
                    draw_rectangle(ox + c as f32*px + shift, oy + r as f32*px, px, px, self.color);
                }
            }
        }
    }
}

struct Bullet { x: f32, y: f32, from_player: bool, speed: f32, zigzag_phase: f32 }
impl Bullet { 
    fn rect(&self) -> Rect { Rect::new(self.x-2.0, self.y-6.0, 4.0, 12.0) } 
}

struct Ufo { x: f32, y: f32, dir: f32, alive: bool, hue: f32 }
impl Ufo {
    fn rect(&self) -> Rect { Rect::new(self.x-28.0, self.y-12.0, 56.0, 24.0) }
    fn color(&self) -> Color {
        let h = self.hue % 1.0;
        let r = (h * 6.0).sin().abs();
        let g = ((h + 0.33) * 6.0).sin().abs();
        let b = ((h + 0.66) * 6.0).sin().abs();
        Color::new(r, g, b, 1.0)
    }
}

#[derive(Clone)]
struct Barrier { x: f32, y: f32, cols: i32, rows: i32, block: f32, cells: Vec<Vec<bool>> }
impl Barrier {
    fn new(x: f32, y: f32) -> Self {
        let cols = 14; let rows = 9;
        let mut cells = vec![vec![true; cols as usize]; rows as usize];
        for r in 0..rows {
            for c in 0..cols {
                if r<2 && (c<2 || c>=cols-2) { cells[r as usize][c as usize] = false; }
                if r>=rows-2 && c>=4 && c<cols-4 { cells[r as usize][c as usize] = false; }
            }
        }
        Self { x, y, cols, rows, block: 5.0, cells }
    }
    fn draw(&self) {
        for r in 0..self.rows {
            for c in 0..self.cols {
                if self.cells[r as usize][c as usize] {
                    draw_rectangle(self.x + c as f32*self.block, self.y + r as f32*self.block, self.block, self.block, col_green());
                }
            }
        }
    }
    fn hit(&mut self, rect: Rect) -> bool {
        let mut hit = false;
        for rr in 0..self.rows {
            for cc in 0..self.cols {
                if !self.cells[rr as usize][cc as usize] { continue; }
                let cr = Rect::new(self.x + cc as f32*self.block, self.y + rr as f32*self.block, self.block, self.block);
                if rects_overlap(cr, rect) { self.cells[rr as usize][cc as usize] = false; hit = true; }
            }
        }
        hit
    }
}

fn rects_overlap(a: Rect, b: Rect) -> bool {
    a.x < b.x+b.w && a.x+a.w > b.x && a.y < b.y+b.h && a.y+a.h > b.y
}

fn load_highscore() -> i32 {
    if Path::new(HIGHSCORE_FILE).exists() {
        fs::read_to_string(HIGHSCORE_FILE).ok().and_then(|s| s.trim().parse().ok()).unwrap_or(0)
    } else { 0 }
}
fn save_highscore(score: i32) { let _ = fs::write(HIGHSCORE_FILE, score.to_string()); }

struct Explosion { x: f32, y: f32, t: f32, duration: f32 }
impl Explosion {
    fn draw(&self) {
        let p = (self.t/self.duration).clamp(0.0,1.0);
        let alpha = 1.0 - p;
        let frame = ((self.t*12.0) as i64 % 4) as usize;
        let sizes = [6.0, 12.0, 18.0, 14.0];
        let r = sizes[frame];
        let color = Color::new(1.0, 0.5+0.5*p, 0.0, alpha);
        for a in 0..8 {
            let angle = a as f32 * std::f32::consts::TAU / 8.0;
            let dist = p * 30.0;
            let dx = self.x + angle.cos()*dist;
            let dy = self.y + angle.sin()*dist;
            draw_circle(dx, dy, r*0.3, color);
        }
    }
}

struct ScorePopup { x: f32, y: f32, text: String, t: f32, duration: f32, color: Color }
impl ScorePopup {
    fn draw(&self) {
        let p = (self.t/self.duration).clamp(0.0,1.0);
        let alpha = 1.0 - p;
        let rise = p*60.0;
        let c = Color::new(self.color.r, self.color.g, self.color.b, alpha);
        let size = 24.0 + (1.0-p)*8.0;
        let tw = measure_text(&self.text, None, size as u16, 1.0).width;
        draw_text(&self.text, self.x-tw/2.0, self.y-rise, size, c);
    }
}

// ---------- Attract / Demo mode ----------
struct DemoAlien { x: f32, y: f32, row: usize }
struct DemoMode {
    aliens: Vec<DemoAlien>, dir: f32, timer: f32, move_delay: f32,
    ufo_x: f32, ufo_dir: f32, ufo_active: bool, ufo_timer: f32, ufo_hue: f32,
}
impl DemoMode {
    fn new() -> Self {
        let mut aliens = Vec::new();
        for row in 0..3 { for col in 0..8 { aliens.push(DemoAlien { x: 180.0+col as f32*56.0, y: 300.0+row as f32*48.0, row: row%4 }); } }
        Self { aliens, dir: 1.0, timer: 0.0, move_delay: 0.5, ufo_x: -30.0, ufo_dir: 1.0, ufo_active: false, ufo_timer: 3.0, ufo_hue: 0.0 }
    }
    fn update(&mut self, dt: f32) {
        self.timer += dt;
        if self.timer >= self.move_delay {
            self.timer = 0.0;
            let mut edge = false;
            for a in &self.aliens {
                if (self.dir>0.0 && a.x>screen_width()-100.0) || (self.dir<0.0 && a.x<80.0) { edge=true; break; }
            }
            if edge { self.dir *= -1.0; } else { for a in &mut self.aliens { a.x += 12.0*self.dir; } }
        }
        self.ufo_hue += dt*0.5;
        if self.ufo_active {
            self.ufo_x += 150.0*self.ufo_dir*dt;
            if self.ufo_x < -80.0 || self.ufo_x > screen_width()+80.0 {
                self.ufo_active = false; self.ufo_timer = rand::gen_range(5.0f32,10.0f32);
            }
        } else {
            self.ufo_timer -= dt;
            if self.ufo_timer <= 0.0 {
                self.ufo_active = true;
                self.ufo_dir = if rand::gen_range(0,2)==0 {1.0} else {-1.0};
                self.ufo_x = if self.ufo_dir>0.0 {-40.0} else {screen_width()+40.0};
                self.ufo_timer = rand::gen_range(5.0f32,10.0f32);
            }
        }
    }
    fn draw(&self) {
        let colors = [col_red(), col_purple(), col_yellow(), col_cyan()];
        let frame = ((get_time()*3.0) as i64 % 2) as usize;
        let shapes: [&[[u8; 11]; 8]; 3] = [
            &[
                [0,0,0,0,1,1,1,0,0,0,0],
                [0,0,1,1,1,1,1,1,1,0,0],
                [0,1,1,1,1,1,1,1,1,1,0],
                [1,1,0,1,1,1,1,1,0,1,1],
                [1,1,1,1,1,1,1,1,1,1,1],
                [0,0,1,0,0,0,0,0,1,0,0],
                [0,1,0,1,0,0,0,1,0,1,0],
                [1,0,1,0,0,0,0,0,1,0,1],
            ],
            &[
                [0,0,1,0,0,0,0,0,1,0,0],
                [0,0,0,1,0,0,0,1,0,0,0],
                [0,0,1,1,1,1,1,1,1,0,0],
                [0,1,1,0,1,1,1,0,1,1,0],
                [1,1,1,1,1,1,1,1,1,1,1],
                [1,0,1,1,1,1,1,1,1,0,1],
                [1,0,1,0,0,0,0,0,1,0,1],
                [0,0,0,1,1,0,1,1,0,0,0],
            ],
            &[
                [0,0,0,1,1,1,1,1,0,0,0],
                [0,1,1,1,1,1,1,1,1,1,0],
                [1,1,1,1,1,1,1,1,1,1,1],
                [1,1,1,0,0,0,0,0,1,1,1],
                [1,1,1,1,1,1,1,1,1,1,1],
                [0,0,0,1,1,0,1,1,0,0,0],
                [0,0,1,1,0,1,0,1,1,0,0],
                [0,1,1,0,0,0,0,0,1,1,0],
            ],
        ];
        for a in &self.aliens {
            let sq = match a.row { 0=>shapes[0], 1=>shapes[1], _=>shapes[2] };
            let px = 2.5; let ox = a.x - 11.0*px/2.0; let oy = a.y - 8.0*px/2.0;
            let color = colors[a.row % colors.len()];
            for r in 0..8 {
                for c in 0..11 {
                    if sq[r][c] == 1 {
                        let shift = if r>=6 && frame==1 { if c<5 {-1.5} else {1.5} } else {0.0};
                        draw_rectangle(ox+c as f32*px+shift, oy+r as f32*px, px, px, color);
                    }
                }
            }
        }
        if self.ufo_active {
            let h = self.ufo_hue % 1.0;
            let r = (h*6.0).sin().abs();
            let g = ((h+0.33)*6.0).sin().abs();
            let b = ((h+0.66)*6.0).sin().abs();
            let c = Color::new(r,g,b,1.0);
            draw_ellipse(self.ufo_x, 224.0, 28.0, 9.0, c);
            draw_ellipse(self.ufo_x, 218.0, 14.0, 9.0, c);
            draw_circle(self.ufo_x-12.0, 226.0, 2.0, col_red());
            draw_circle(self.ufo_x, 226.0, 2.0, col_red());
            draw_circle(self.ufo_x+12.0, 226.0, 2.0, col_red());
        }
    }
}

// ---------- Game state ----------
struct Game {
    player: Player,
    aliens: Vec<Alien>,
    bullets: Vec<Bullet>,
    barriers: Vec<Barrier>,
    ufo: Option<Ufo>,
    ufo_timer: f32,
    ufo_sound_timer: f32,
    score: i32,
    highscore: i32,
    level: i32,
    alien_dir: f32,
    alien_timer: f32,
    alien_move_delay: f32,
    alien_drop: f32,
    game_over: bool,
    win: bool,
    paused: bool,
    new_high: bool,
    explosions: Vec<Explosion>,
    score_popups: Vec<ScorePopup>,
    dying: bool,
    die_timer: f32,
    await_continue: bool,
    in_demo: bool,
    demo: DemoMode,
    game_over_timer: f32,
    march_timer: f32,
    wave_clear_timer: f32,
    wave_clear_flash: f32,
}

impl Game {
    fn new() -> Self {
        let hs = load_highscore();
        let demo = DemoMode::new();
        Self {
            player: Player::new(),
            aliens: Vec::new(), bullets: Vec::new(), barriers: Vec::new(),
            ufo: None, ufo_timer: rand::gen_range(7.0f32,15.0f32), ufo_sound_timer: 0.0,
            score: 0, highscore: hs, level: 1,
            alien_dir: 1.0, alien_timer: 0.0, alien_move_delay: 0.5, alien_drop: 20.0,
            game_over: false, win: false, paused: false, new_high: false,
            explosions: Vec::new(), score_popups: Vec::new(),
            dying: false, die_timer: 0.0, await_continue: false,
            in_demo: true, demo, game_over_timer: 0.0, march_timer: 0.0,
            wave_clear_timer: 0.0, wave_clear_flash: 0.0,
        }
    }
    fn start_game(&mut self) {
        self.player = Player::new();
        self.aliens.clear(); self.bullets.clear(); self.barriers.clear();
        self.ufo = None; self.ufo_timer = rand::gen_range(7.0f32,15.0f32);
        self.score = 0; self.level = 1; self.alien_dir = 1.0; self.alien_timer = 0.0;
        self.game_over = false; self.win = false; self.paused = false; self.new_high = false;
        self.explosions.clear(); self.score_popups.clear();
        self.dying = false; self.await_continue = false; self.in_demo = false;
        self.game_over_timer = 0.0; self.march_timer = 0.0;
        self.wave_clear_timer = 0.0; self.wave_clear_flash = 0.0;
        self.spawn_aliens(); self.spawn_barriers(); self.recompute_alien_speed();
        play_march();
    }
    fn spawn_aliens(&mut self) {
        let colors = [col_red(), col_purple(), col_yellow(), col_cyan()];
        for row in 0..4 {
            for col in 0..10 {
                self.aliens.push(Alien { x: 100.0+col as f32*62.0, y: 70.0+row as f32*52.0, alive: true, color: colors[row as usize], row: row as usize, split_on_death: false });
            }
        }
    }
    fn spawn_barriers(&mut self) {
        let spacing = screen_width()/5.0;
        for i in 0..4 { let bx = spacing*(i as f32+1.0)-40.0; self.barriers.push(Barrier::new(bx, screen_height()-170.0)); }
    }
    fn recompute_alien_speed(&mut self) {
        let remaining = self.aliens.iter().filter(|a| a.alive).count() as f32;
        let killed = (1.0 - remaining/40.0).clamp(0.0,1.0);
        let base = (0.55 - self.level as f32*0.04).max(0.20);
        let mult = 1.0 + killed*killed*7.0;
        self.alien_move_delay = (base/mult).max(0.04);
    }
    fn finalize_score(&mut self) {
        if self.score > self.highscore { self.highscore = self.score; self.new_high = true; save_highscore(self.highscore); }
    }
    fn next_level(&mut self) {
        self.level += 1;
        
        let current_lives = self.player.lives;
        self.player = Player::new();
        self.player.lives = current_lives.min(5); 

        self.aliens.clear(); self.bullets.clear(); self.barriers.clear(); self.ufo = None;
        self.alien_dir = 1.0; self.game_over = false; self.win = false;
        self.dying = false; self.await_continue = false;
        self.explosions.clear(); self.score_popups.clear(); self.game_over_timer = 0.0;
        self.wave_clear_timer = 0.0; self.wave_clear_flash = 0.0;
        self.spawn_aliens(); self.spawn_barriers(); self.recompute_alien_speed();
    }

    fn update(&mut self, dt: f32) {
        if self.in_demo { self.demo.update(dt); return; }

        if self.wave_clear_timer > 0.0 {
            self.wave_clear_timer -= dt;
            self.wave_clear_flash -= dt;
            self.bullets.clear();
            if self.wave_clear_timer <= 0.0 { self.next_level(); }
            return;
        }

        if self.game_over {
            self.game_over_timer += dt;
            if self.game_over_timer >= GAME_OVER_RETURN_DELAY { self.return_to_demo(); return; }
        }
        for e in self.explosions.iter_mut() { e.t += dt; }
        self.explosions.retain(|e| e.t < e.duration);
        for p in self.score_popups.iter_mut() { p.t += dt; }
        self.score_popups.retain(|p| p.t < p.duration);
        if self.dying {
            self.die_timer -= dt;
            if self.die_timer <= 0.0 { self.dying = false; self.await_continue = true; }
            return;
        }
        if self.await_continue {
            if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter) {
                self.await_continue = false;
                let lives = self.player.lives;
                self.player = Player::new(); self.player.lives = lives;
                self.bullets.retain(|b| b.from_player);
            }
            return;
        }
        if self.game_over || self.paused { return }

        self.march_timer -= dt;
        if self.march_timer <= 0.0 {
            play_march();
            let speed = 0.8 / (1.0 + (40.0 - self.aliens.iter().filter(|a| a.alive).count() as f32) * 0.06);
            self.march_timer = speed.max(0.08);
        }

        if is_key_down(KeyCode::Left) { self.player.x -= PLAYER_SPEED*dt; }
        if is_key_down(KeyCode::Right) { self.player.x += PLAYER_SPEED*dt; }
        self.player.x = self.player.x.clamp(self.player.w/2.0, screen_width()-self.player.w/2.0);

        self.player.cooldown -= dt;
        if is_key_pressed(KeyCode::Space) && self.player.cooldown <= 0.0 {
            self.bullets.push(Bullet { x: self.player.x, y: self.player.y-self.player.h/2.0, from_player: true, speed: BULLET_SPEED, zigzag_phase: 0.0 });
            self.player.cooldown = PLAYER_SHOOT_CD;
            play(&SHOOT_SND);
        }

        for b in self.bullets.iter_mut() { 
            if !b.from_player { b.zigzag_phase += dt * 15.0; b.x += b.zigzag_phase.sin() * 40.0 * dt; }
            b.y += if b.from_player { -b.speed } else { b.speed } * dt; 
        }
        self.bullets.retain(|b| b.y > -20.0 && b.y < screen_height()+20.0);

        self.alien_timer += dt;
        let mut edge = false;
        for a in self.aliens.iter().filter(|a| a.alive) {
            if (self.alien_dir>0.0 && a.x>screen_width()-40.0) || (self.alien_dir<0.0 && a.x<40.0) { edge = true; break; }
        }
        if self.alien_timer >= self.alien_move_delay {
            self.alien_timer = 0.0;
            if edge {
                self.alien_dir *= -1.0;
                for a in self.aliens.iter_mut().filter(|a| a.alive) { a.y += self.alien_drop; }
            } else {
                for a in self.aliens.iter_mut().filter(|a| a.alive) { a.x += 12.0*self.alien_dir; }
            }
        }

        let live: Vec<usize> = self.aliens.iter().enumerate().filter(|(_,a)| a.alive).map(|(i,_)| i).collect();
        if !live.is_empty() && rand::gen_range(0.0f32,1.0f32) < 0.03*(1.0+self.level as f32*0.2) {
            let idx = live[rand::gen_range(0usize, live.len())];
            let a = &self.aliens[idx];
            self.bullets.push(Bullet { x: a.x, y: a.y+12.0, from_player: false, speed: ALIEN_BULLET_SPEED, zigzag_phase: 0.0 });
        }

        if self.ufo.is_none() {
            self.ufo_timer -= dt;
            if self.ufo_timer <= 0.0 {
                let dir = if rand::gen_range(0,2)==0 {1.0} else {-1.0};
                self.ufo = Some(Ufo { x: if dir>0.0 {-30.0} else {screen_width()+30.0}, y: 30.0, dir, alive: true, hue: 0.0 });
                play(&UFO_SND); self.ufo_sound_timer = 1.5;
            }
        } else {
            if let Some(u) = self.ufo.as_mut() {
                u.x += 120.0*u.dir*dt;
                u.hue += dt*1.5;
                if u.x < -60.0 || u.x > screen_width()+60.0 { self.ufo = None; self.ufo_timer = rand::gen_range(7.0f32,15.0f32); }
            }
            self.ufo_sound_timer -= dt;
            if self.ufo_sound_timer <= 0.0 { play(&UFO_SND); self.ufo_sound_timer = 1.5; }
        }

        let mut remove_bullets: Vec<usize> = Vec::new();
        let mut alien_killed = false;
        let mut spawned_aliens: Vec<Alien> = Vec::new();
        for i in 0..self.bullets.len() {
            if !self.bullets[i].from_player { continue; }
            let br = self.bullets[i].rect();
            
            let mut hit_alien = false;
            for a_idx in 0..self.aliens.len() {
                let a = &mut self.aliens[a_idx];
                if !a.alive { continue; }
                if rects_overlap(br, a.rect()) {
                    a.alive = false;
                    self.score += 10*self.level;
                    hit_alien = true;
                    alien_killed = true;
                    
                    // --- ALIEN EXPLOSION ---
                    self.explosions.push(Explosion { x: a.x, y: a.y, t: 0.0, duration: EXPLOSION_DURATION });
                    
                    if a.split_on_death {
                        let half_w = a.rect().w / 2.0;
                        spawned_aliens.push(Alien { x: a.x - half_w/2.0, y: a.y, alive: true, color: a.color, row: a.row, split_on_death: false });
                        spawned_aliens.push(Alien { x: a.x + half_w/2.0, y: a.y, alive: true, color: a.color, row: a.row, split_on_death: false });
                        self.score_popups.push(ScorePopup { x: a.x, y: a.y, text: "SPLIT!".to_string(), t: 0.0, duration: POPUP_DURATION, color: col_orange() });
                    }
                    break;
                }
            }
            if hit_alien { remove_bullets.push(i); play(&HIT_SND); continue; }

            let mut hit_ufo = false;
            if let Some(u) = self.ufo.as_mut() {
                if u.alive && rects_overlap(br, u.rect()) {
                    u.alive = false;
                    let pts = 100*self.level;
                    self.score += pts;
                    self.score_popups.push(ScorePopup { x: u.x, y: u.y, text: format!("RAINBOW +{}", pts), t: 0.0, duration: POPUP_DURATION, color: col_yellow() });
                    if rand::gen_range(0.0f32, 1.0f32) < 0.25 {
                        spawned_aliens.push(Alien { x: u.x, y: u.y, alive: true, color: col_green(), row: 2, split_on_death: true });
                        self.score_popups.push(ScorePopup { x: u.x, y: u.y + 30.0, text: "REINFORCEMENT!".to_string(), t: 0.0, duration: POPUP_DURATION, color: col_red() });
                    }
                    hit_ufo = true;
                }
            }
            if hit_ufo { remove_bullets.push(i); play(&EXPLODE_SND); continue; }
            
            for b in self.barriers.iter_mut() { 
                if b.hit(br) { 
                    remove_bullets.push(i); 
                    play(&HIT_SND); 
                    break; 
                } 
            }
        }
        
        for i in remove_bullets.into_iter().rev() { self.bullets.remove(i); }
        for alien in spawned_aliens { self.aliens.push(alien); }
        if alien_killed { self.recompute_alien_speed(); }

        let mut remove_alien_bullets: Vec<usize> = Vec::new();
        let mut player_hit = false;
        for i in 0..self.bullets.len() {
            if self.bullets[i].from_player { continue; }
            let br = self.bullets[i].rect();
            let mut rem = false;
            for b in self.barriers.iter_mut() { if b.hit(br) { rem = true; play(&HIT_SND); break; } }
            if !rem && rects_overlap(br, self.player.rect()) { player_hit = true; rem = true; }
            if rem { remove_alien_bullets.push(i); }
        }
        for i in remove_alien_bullets.into_iter().rev() { self.bullets.remove(i); }

        if player_hit {
            self.player.lives -= 1;
            self.explosions.push(Explosion { x: self.player.x, y: self.player.y, t: 0.0, duration: EXPLOSION_DURATION });
            if self.player.lives <= 0 { self.game_over = true; self.game_over_timer = 0.0; play(&GAME_OVER_SND); }
            else { self.dying = true; self.die_timer = EXPLOSION_DURATION; play(&PLAYER_DIE_SND); }
        }

        for i in 0..self.aliens.len() {
            if !self.aliens[i].alive { continue; }
            let ar = self.aliens[i].rect();
            for b in self.barriers.iter_mut() { b.hit(ar); }
            if self.aliens[i].y + 12.0 >= self.player.y { self.game_over = true; self.game_over_timer = 0.0; play(&GAME_OVER_SND); }
        }

        if self.aliens.iter().all(|a| !a.alive) && self.wave_clear_timer <= 0.0 {
            self.win = true; self.wave_clear_timer = WAVE_CLEAR_DURATION; self.wave_clear_flash = WAVE_CLEAR_DURATION; self.ufo = None; play(&LEVEL_SND);
        }

        if self.game_over { self.finalize_score(); }
    }

    fn return_to_demo(&mut self) {
        self.in_demo = true;
        self.aliens.clear(); self.bullets.clear(); self.barriers.clear(); self.ufo = None;
        self.explosions.clear(); self.score_popups.clear();
        self.game_over = false; self.win = false; self.dying = false; self.await_continue = false;
        self.game_over_timer = 0.0; self.wave_clear_timer = 0.0; self.wave_clear_flash = 0.0;
    }

    fn draw_demo(&self) {
        let title = "SPACE INVADERS PART II";
        let ts = 52.0;
        let tw = measure_text(title, None, ts as u16, 1.0).width;
        draw_text(title, screen_width()/2.0-tw/2.0, 150.0, ts, col_cyan());
        self.demo.draw();
        let lines = [
            ("* SCORE ADVANCE TABLE *", col_yellow(), 22.0),
            ("= ? MYSTERY", col_orange(), 22.0),
            ("= 10 POINTS", col_purple(), 22.0),
            ("= 20 POINTS", col_yellow(), 22.0),
            ("= 30 POINTS", col_cyan(), 22.0),
        ];
        for (i, (txt, col, size)) in lines.iter().enumerate() {
            let w = measure_text(txt, None, *size as u16, 1.0).width;
            draw_text(txt, screen_width()/2.0-w/2.0, 390.0+i as f32*30.0, *size, *col);
        }
        let hs = format!("HIGH SCORE: {}", self.highscore);
        let hw = measure_text(&hs, None, 22, 1.0).width;
        draw_text(&hs, screen_width()/2.0-hw/2.0, 560.0, 22.0, col_yellow());
        let blink = ((get_time()*2.0) as i64 % 2) == 0;
        if blink {
            let s = "PRESS S TO START";
            let w = measure_text(s, None, 28, 1.0).width;
            draw_text(s, screen_width()/2.0-w/2.0, 580.0, 28.0, col_white());
        }
    }

    fn draw(&self) {
        clear_background(BLACK);
        if self.wave_clear_timer > 0.0 && self.wave_clear_flash > 0.0 {
            let flash_alpha = (self.wave_clear_flash / WAVE_CLEAR_DURATION).clamp(0.0, 1.0) * 0.6;
            let flash_color = Color::new(1.0, 1.0, 1.0, flash_alpha);
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), flash_color);
        }
        let t = get_time() as f32;
        for i in 0..80 {
            let x = (i as f32*137.0)%screen_width();
            let spd = 1.0+(i%3) as f32;
            let y = (i as f32*89.0+t*30.0*spd)%screen_height();
            let shade = 0.2+(i%4) as f32*0.15;
            draw_circle(x, y, 1.2, Color::new(shade, shade, shade, 1.0));
        }
        if self.in_demo { self.draw_demo(); return; }
        draw_rectangle(0.0, screen_height()-40.0, screen_width(), 2.0, col_red());
        let lives_to_show = if self.player.lives > 0 { self.player.lives - 1 } else { 0 };
        let mut display_num_lives = format!("{}", self.player.lives);
        if self.player.lives < 0 { display_num_lives = "0".to_string(); }
        draw_text(&display_num_lives, 20.0, screen_height()-15.0, 28.0, col_yellow());
        for i in 0..lives_to_show {
            let px = 60.0 + i as f32 * 45.0;
            let py = screen_height()-25.0;
            self.player.draw(Some(px), Some(py), Some(col_cyan()));
        }

        for b in &self.barriers { b.draw(); }
        for b in &self.bullets {
            if b.from_player { draw_rectangle(b.x - 1.5, b.y - 8.0, 3.0, 16.0, col_green()); }
            else {
                let blink = ((get_time() * 10.0) as i64 % 2) == 0;
                if blink { draw_rectangle(b.x - 1.0, b.y - 7.0, 2.0, 14.0, col_red()); draw_rectangle(b.x - 1.5, b.y + 5.0, 3.0, 3.0, col_yellow()); }
                else { draw_rectangle(b.x - 1.5, b.y - 5.0, 3.0, 10.0, col_red()); }
            }
        }
        for a in self.aliens.iter().filter(|a| a.alive) { a.draw(); }
        if let Some(u) = &self.ufo { if u.alive { let c = u.color(); draw_ellipse(u.x, u.y+4.0, 28.0, 9.0, c); draw_ellipse(u.x, u.y-2.0, 14.0, 9.0, c); draw_circle(u.x-12.0, u.y+6.0, 2.0, col_red()); draw_circle(u.x, u.y+6.0, 2.0, col_red()); draw_circle(u.x+12.0, u.y+6.0, 2.0, col_red()); } }
        if !self.dying && !self.await_continue { self.player.draw(None, None, None); }
        for e in &self.explosions { e.draw(); }
        for p in &self.score_popups { p.draw(); }

        draw_text(&format!("Score: {}", self.score), 12.0, 28.0, 22.0, WHITE);
        draw_text(&format!("Level: {}", self.level), 12.0, 52.0, 22.0, col_cyan());
        draw_text(&format!("Hi: {}", self.highscore), screen_width()-130.0, 28.0, 22.0, col_yellow());

        if self.wave_clear_timer > 0.0 {
            let msg = format!("WAVE {} CLEARED!", self.level);
            let size = 56.0;
            let tw = measure_text(&msg, None, size as u16, 1.0).width;
            let blink = ((get_time()*4.0) as i64 % 2) == 0;
            let color = if blink { col_yellow() } else { col_green() };
            draw_text(&msg, screen_width()/2.0-tw/2.0, screen_height()/2.0, size, color);
            let hint = "Get ready for next wave...";
            let hw = measure_text(hint, None, 22, 1.0).width;
            draw_text(hint, screen_width()/2.0-hw/2.0, screen_height()/2.0+40.0, 22.0, col_white());
        }
        if self.await_continue { let msg = "PRESS FIRE TO CONTINUE"; let size = 34.0; let tw = measure_text(msg, None, size as u16, 1.0).width; let blink = ((get_time()*3.0) as i64 % 2) == 0; let color = if blink { col_yellow() } else { WHITE }; draw_text(msg, screen_width()/2.0-tw/2.0, screen_height()/2.0, size, color); }
        if self.paused && !self.game_over { draw_text("PAUSED", screen_width()/2.0-90.0, screen_height()/2.0, 60.0, col_yellow()); }
        if self.game_over {
            let (msg, color) = if self.win { ("WAVE CLEARED", col_green()) } else { ("GAME OVER", col_red()) };
            let size = 60.0; let tw = measure_text(msg, None, size as u16, 1.0).width;
            draw_text(msg, screen_width()/2.0-tw/2.0, screen_height()/2.0-40.0, size, color);
            let sub = if self.win { "Press N for next level  |  R to restart" } else { "Press R to restart" }; let sw = measure_text(sub, None, 24, 1.0).width;
            draw_text(sub, screen_width()/2.0-sw/2.0, screen_height()/2.0+20.0, 24.0, WHITE);
            let remain = GAME_OVER_RETURN_DELAY - self.game_over_timer; let ret = format!("Returning to title in {:.0}s", remain.max(0.0)); let rw = measure_text(&ret, None, 18, 1.0).width;
            draw_text(&ret, screen_width()/2.0-rw/2.0, screen_height()/2.0+90.0, 18.0, GRAY);
            if self.new_high { let nh = "NEW HIGH SCORE!"; let nw = measure_text(nh, None, 28, 1.0).width; draw_text(nh, screen_width()/2.0-nw/2.0, screen_height()/2.0+60.0, 28.0, col_yellow()); }
        }
    }
}

fn draw_ellipse(cx: f32, cy: f32, rx: f32, ry: f32, color: Color) {
    for i in 0..20 {
        let a1 = i as f32/20.0*std::f32::consts::TAU;
        let a2 = (i+1) as f32/20.0*std::f32::consts::TAU;
        let p1 = vec2(cx+rx*a1.cos(), cy+ry*a1.sin());
        let p2 = vec2(cx+rx*a2.cos(), cy+ry*a2.sin());
        draw_triangle(vec2(cx,cy), p1, p2, color);
    }
}

#[macroquad::main("Space Invaders Part II")]
async fn main() {
    init_sounds().await;
    let mut game = Game::new();
    loop {
        let dt = get_frame_time().min(0.05);
        if game.in_demo {
            if is_key_pressed(KeyCode::S) { game.start_game(); }
            if is_key_pressed(KeyCode::Escape) { break; }
            game.update(dt); game.draw();
            next_frame().await;
            continue;
        }
        if is_key_pressed(KeyCode::P) && !game.game_over && !game.dying && !game.await_continue && game.wave_clear_timer <= 0.0 { game.paused = !game.paused; }
        if is_key_pressed(KeyCode::R) && game.game_over { game.start_game(); }
        if is_key_pressed(KeyCode::N) && game.win && game.game_over { game.next_level(); }
        if is_key_pressed(KeyCode::Escape) { break; }
        game.update(dt); game.draw();
        next_frame().await;
    }
}
