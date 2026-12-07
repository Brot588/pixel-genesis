//! 软件渲染器：世界画进一张世界坐标的贴图，再按摄像机缩放贴到屏幕上。

use crate::sim::*;

pub const SW: i32 = 896;
pub const SH: i32 = 560;

#[derive(Clone, Copy)]
pub struct Cam {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub struct Frame {
    pub buf: Vec<u8>,
    world: Vec<u8>,
    mini: Vec<u8>,
    pub show_minimap: bool,
    /// 暗角：每像素的量化档位 + 档位对应的 8.8 定点权重。
    /// 暗角形状是静态的，构造时算一次，每帧只做整数乘法。
    vig_idx: Vec<u8>,
    vig_k: [u16; 32],
}

const VIG_EDGE: i32 = 26;
const VIG_STRENGTH: f32 = 0.45;

#[inline]
fn palette(t: Terrain) -> [[u8; 3]; 3] {
    match t {
        Terrain::Water => [[0x16, 0x34, 0x5e], [0x1a, 0x3d, 0x6b], [0x1e, 0x47, 0x78]],
        Terrain::Sand => [[0xc9, 0xb0, 0x6a], [0xd6, 0xbf, 0x7c], [0xbf, 0xa3, 0x5e]],
        Terrain::Grass => [[0x3f, 0x7a, 0x34], [0x47, 0x8a, 0x3a], [0x35, 0x6b, 0x2c]],
        Terrain::Farm => [[0x6b, 0x52, 0x30], [0x74, 0x5a, 0x36], [0x62, 0x4a, 0x2c]],
        Terrain::Forest => [[0x2a, 0x5a, 0x24], [0x2f, 0x64, 0x28], [0x25, 0x51, 0x1f]],
        Terrain::Rock => [[0x5d, 0x5d, 0x6b], [0x6a, 0x6a, 0x78], [0x52, 0x52, 0x5e]],
        Terrain::Snow => [[0xd8, 0xe2, 0xea], [0xc9, 0xd6, 0xe0], [0xe6, 0xee, 0xf4]],
        Terrain::Ash => [[0x33, 0x33, 0x3a], [0x3b, 0x3b, 0x42], [0x2b, 0x2b, 0x31]],
        Terrain::Road => [[0xb6, 0x98, 0x6e], [0xc2, 0xa6, 0x7c], [0xa8, 0x8a, 0x62]],
    }
}

/* ================================================================== */
/* 人物像素素材                                                        */
/* ================================================================== */

const OUTLINE: [u8; 3] = [0x11, 0x13, 0x1b];
const EYE: [u8; 3] = [0x1a, 0x12, 0x10];
const BONE: [u8; 3] = [0xf2, 0xee, 0xdc];
const WOOD: [u8; 3] = [0x7a, 0x50, 0x2a];
const GOLD: [u8; 3] = [0xe0, 0xb0, 0x45];
const STEEL: [u8; 3] = [0xd2, 0xdc, 0xea];
const PLUME: [u8; 3] = [0xc0, 0x3a, 0x2a];

const SKIN: [[u8; 3]; 3] = [[0xf0, 0xcb, 0xa4], [0x86, 0xbc, 0x55], [0xff, 0xe6, 0xc8]];
const CLOTH: [[u8; 3]; 3] = [[0x4f, 0x7f, 0xd8], [0x8a, 0x52, 0x30], [0x3f, 0xa8, 0x78]];
const ARMOR: [[u8; 3]; 3] = [[0xb8, 0xc2, 0xd2], [0x6e, 0x6a, 0x64], [0x9f, 0xb0, 0xbc]];
const HAIR: [[u8; 3]; 3] = [[0x8a, 0x3b, 0x2a], [0x2a, 0x22, 0x1c], [0xf0, 0xd8, 0x78]];
const BOOT: [[u8; 3]; 3] = [[0x5a, 0x3c, 0x24], [0x3f, 0x2a, 0x1c], [0x2f, 0x4c, 0x34]];

const HUMAN_BODY: [&str; 12] = [
    ".............",
    ".....hhh.....",
    "....hhhhh....",
    "....sssss....",
    "....seses....",
    "....sssss....",
    "...mmmmmmm...",
    "..lmccccc....",
    "..lmccccc....",
    "..lmccccc....",
    "..ll.ggggg...",
    ".....ccccc...",
];
const HUMAN_LEGS_A: [&str; 3] = [".....cc.cc...", ".....cc.cc...", ".....ll.ll..."];
const HUMAN_LEGS_B: [&str; 3] = ["....cc...cc..", "....cc...cc..", "...ll.....ll."];

const ORC_BODY: [&str; 12] = [
    "......h......",
    "...sssssss...",
    "...sssssss...",
    "...srssrss...",
    "...sssssss...",
    "..ksssssssk..",
    "..ksssssssk..",
    "..mmmmmmmmm..",
    "..mcccccccm..",
    "..mcccccccm..",
    "...lllllll...",
    "....ccccc....",
];
const ORC_LEGS_A: [&str; 3] = ["....cc.cc....", "....cc.cc....", "....ll.ll...."];
const ORC_LEGS_B: [&str; 3] = ["...cc...cc...", "...cc...cc...", "..ll.....ll.."];

const ELF_BODY: [&str; 12] = [
    "....hhhhh....",
    "....hhhhh....",
    "....sssss....",
    "...ssesess...",
    "....sssss....",
    "....hhhhh....",
    "...ccccccc...",
    "..hccccccc...",
    "..hccccccc...",
    "..hccccccc...",
    "...ggggggg...",
    "....ccccc....",
];
const ELF_LEGS_A: [&str; 3] = [".....cc.cc...", ".....cc.cc...", ".....ll.ll..."];
const ELF_LEGS_B: [&str; 3] = ["....cc...cc..", "....cc...cc..", "...ll.....ll."];

#[derive(Clone, Copy, Default)]
struct Part {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    c: [u8; 3],
}

fn p(x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) -> Part {
    Part { x, y, w, h, c }
}

fn slot(f: usize, ch: char) -> Option<[u8; 3]> {
    Some(match ch {
        '.' => return None,
        's' => SKIN[f],
        'c' => CLOTH[f],
        'm' => ARMOR[f],
        'h' => HAIR[f],
        'l' => BOOT[f],
        'e' => EYE,
        'k' => BONE,
        'g' => GOLD,
        'r' => PLUME,
        _ => return None,
    })
}

/// 受击闪色：用暗红而不是纯白。纯白整体染色在成群挨打时会像渲染白帧。
fn mix_white(c: [u8; 3]) -> [u8; 3] {
    [
        ((c[0] as u16 * 3 + 255) / 4) as u8,
        ((c[1] as u16 + 40) / 2) as u8,
        ((c[2] as u16 + 40) / 2) as u8,
    ]
}

fn art_parts(f: usize, rows: &[&str], y0: i32, flash: bool) -> Vec<Part> {
    let mut out = Vec::with_capacity(32);
    for (y, row) in rows.iter().enumerate() {
        let chars: Vec<char> = row.chars().collect();
        let mut x = 0usize;
        while x < chars.len() {
            let ch = chars[x];
            if ch == '.' {
                x += 1;
                continue;
            }
            let mut w = 1usize;
            while x + w < chars.len() && chars[x + w] == ch {
                w += 1;
            }
            if let Some(mut c) = slot(f, ch) {
                if flash {
                    // 和工具部件一样用暗红提亮。整片纯白在成群挨打时会像渲染白帧。
                    c = mix_white(c);
                }
                out.push(p(x as i32, y as i32 + y0, w as i32, 1, c));
            }
            x += w;
        }
    }
    out
}

fn tool_parts(f: usize, job: Job, kind: UnitKind, pose: u8, flash: bool) -> Vec<Part> {
    let w = |c: [u8; 3]| if flash { mix_white(c) } else { c };
    let mut v: Vec<Part> = Vec::with_capacity(6);
    match job {
        Job::Warrior => match kind {
            UnitKind::Ranged => {
                // 短弓 + 箭
                if pose == 2 {
                    v.push(p(9, 7, 3, 1, w(WOOD)));
                    v.push(p(11, 5, 1, 3, w([0xd8, 0xd8, 0xc8])));
                } else {
                    v.push(p(10, 5, 1, 6, w(WOOD)));
                    v.push(p(11, 6, 1, 4, w([0xd8, 0xd8, 0xc8])));
                }
            }
            UnitKind::Heavy => {
                // 双手斧
                if pose == 2 {
                    v.push(p(9, 9, 4, 1, w(WOOD)));
                    v.push(p(11, 7, 2, 3, w(STEEL)));
                } else {
                    let dy = if pose == 1 { -1 } else { 0 };
                    v.push(p(10, 3 + dy, 1, 8, w(WOOD)));
                    v.push(p(8, 2 + dy, 4, 2, w(STEEL)));
                }
            }
            UnitKind::Melee => match f {
                0 => {
                    if pose == 2 {
                        v.push(p(10, 8, 4, 1, w(STEEL)));
                        v.push(p(9, 8, 1, 3, w(GOLD)));
                    } else {
                        let dy = if pose == 1 { -1 } else { 0 };
                        v.push(p(10, 3 + dy, 1, 7, w(STEEL)));
                        v.push(p(9, 9 + dy, 3, 1, w(GOLD)));
                    }
                }
                1 => {
                    if pose == 2 {
                        v.push(p(9, 9, 4, 1, w(WOOD)));
                        v.push(p(11, 6, 2, 3, w(STEEL)));
                    } else {
                        let dy = if pose == 1 { -1 } else { 0 };
                        v.push(p(11, 4 + dy, 1, 8, w(WOOD)));
                        v.push(p(9, 2 + dy, 3, 3, w(STEEL)));
                    }
                }
                _ => {
                    v.push(p(11, 3, 1, 9, w(WOOD)));
                    v.push(p(10, 5, 1, 5, w([0xd8, 0xd8, 0xc8])));
                    if pose >= 1 {
                        v.push(p(9, 6, 2, 1, w(WOOD)));
                    }
                }
            },
        },
        Job::Builder => {
            if pose == 2 {
                v.push(p(9, 10, 3, 1, w(WOOD)));
                v.push(p(11, 8, 2, 2, w(STEEL)));
            } else {
                let dy = if pose == 1 { -1 } else { 0 };
                v.push(p(10, 5 + dy, 1, 6, w(WOOD)));
                v.push(p(9, 4 + dy, 3, 2, w(STEEL)));
            }
        }
        Job::Scout => {
            // 短弓
            v.push(p(10, 6, 1, 5, w(WOOD)));
            v.push(p(11, 7, 1, 3, w([0xd8, 0xd8, 0xc8])));
        }
        Job::Leader => {
            // 权杖
            v.push(p(10, 3, 1, 9, w(GOLD)));
            v.push(p(9, 2, 3, 2, w([0xff, 0xd8, 0x60])));
        }
        Job::Villager => match pose {
            2..=3 => {
                // 挥锄
                v.push(p(9, 9, 3, 1, w(WOOD)));
                v.push(p(11, 7, 2, 2, w(STEEL)));
            }
            1 => v.push(p(9, 8, 3, 1, w(WOOD))),
            _ => {}
        },
    }
    v
}

fn body_rows(f: usize, step: usize) -> (Vec<&'static str>, Vec<&'static str>) {
    let (body, legs_a, legs_b) = match f {
        0 => (&HUMAN_BODY[..], &HUMAN_LEGS_A[..], &HUMAN_LEGS_B[..]),
        1 => (&ORC_BODY[..], &ORC_LEGS_A[..], &ORC_LEGS_B[..]),
        _ => (&ELF_BODY[..], &ELF_LEGS_A[..], &ELF_LEGS_B[..]),
    };
    let legs: &[&str] = if step == 0 { legs_a } else { legs_b };
    (body.to_vec(), legs.to_vec())
}

impl Frame {
    pub fn new() -> Self {
        // 暗角档位表：k = 1 - min(dx,dy)*STRENGTH，量化到 32 档
        let mut vig_idx = vec![0u8; (SW * SH) as usize];
        for y in 0..SH {
            let dy = (y.min(SH - 1 - y)).min(VIG_EDGE) as f32 / VIG_EDGE as f32;
            for x in 0..SW {
                let dx = (x.min(SW - 1 - x)).min(VIG_EDGE) as f32 / VIG_EDGE as f32;
                let k = 1.0 - (dx.min(dy) * VIG_STRENGTH);
                let q = ((1.0 - k) / VIG_STRENGTH * 31.0).round().clamp(0.0, 31.0) as u8;
                vig_idx[(y * SW + x) as usize] = q;
            }
        }
        let mut vig_k = [256u16; 32];
        for (i, e) in vig_k.iter_mut().enumerate() {
            let k = 1.0 - (i as f32 / 31.0) * VIG_STRENGTH;
            *e = (k * 256.0).round() as u16;
        }
        Frame {
            buf: vec![0; (SW * SH * 4) as usize],
            world: vec![0; (VW * VH * 4) as usize],
            mini: vec![0; W * H * 3],
            show_minimap: true,
            vig_idx,
            vig_k,
        }
    }

    /* ---------------- 世界贴图 ---------------- */

    fn paint_tile(&mut self, w: &World, x: usize, y: usize) {
        let t = w.tile(x, y);
        let h = hash2(x as i32 + 11, y as i32 + 7);
        let pal = palette(t);
        let s = noise2(x as f32 * 0.34 + 3.0, y as f32 * 0.34 + 7.0);
        let mut base = if s > 0.58 { pal[2] } else if s > 0.42 { pal[1] } else { pal[0] };

        // 冬天：草地和森林发白
        if w.season() == Season::Winter {
            let k = if t == Terrain::Grass || t == Terrain::Forest { 0.45 } else { 0.0 };
            if k > 0.0 {
                let snow = [0xd8, 0xe2, 0xea];
                base = [
                    (base[0] as f32 * (1.0 - k) + snow[0] as f32 * k) as u8,
                    (base[1] as f32 * (1.0 - k) + snow[1] as f32 * k) as u8,
                    (base[2] as f32 * (1.0 - k) + snow[2] as f32 * k) as u8,
                ];
            }
        }

        let px = x as i32 * TILE;
        let py = y as i32 * TILE;
        for yy in 0..TILE {
            let row = ((py + yy) as usize * VW as usize + px as usize) * 4;
            for xx in 0..TILE {
                let o = row + xx as usize * 4;
                self.world[o] = base[0];
                self.world[o + 1] = base[1];
                self.world[o + 2] = base[2];
                self.world[o + 3] = 255;
            }
        }

        let mut put = |dx: i32, dy: i32, cw: i32, ch: i32, col: [u8; 3]| {
            for yy in 0..ch {
                let py2 = py + dy + yy;
                if py2 < 0 || py2 >= VH {
                    continue;
                }
                for xx in 0..cw {
                    let px2 = px + dx + xx;
                    if px2 < 0 || px2 >= VW {
                        continue;
                    }
                    let o = ((py2 as usize * VW as usize) + px2 as usize) * 4;
                    self.world[o] = col[0];
                    self.world[o + 1] = col[1];
                    self.world[o + 2] = col[2];
                }
            }
        };

        match t {
            Terrain::Forest => {
                let c = hash2(y as i32 + 3, x as i32 + 5);
                let ox = 1 + (c * 3.0) as i32;
                let oy = 1 + (hash2(x as i32 + 1, y as i32 + 9) * 2.0) as i32;
                // 树的右/下描边用和单位、建筑同一个 OUTLINE 色：
                // 原来是一片偏绿的深色，树看起来比建筑"平"，三类物体不像同一套画法。
                put(ox, oy + 1, 4, 4, OUTLINE);
                put(ox, oy, 3, 3, [0x3c, 0x8a, 0x32]);
                put(ox, oy, 1, 1, [0x63, 0xb3, 0x52]);
            }
            Terrain::Farm => {
                // 垄沟 + 作物
                let crop = if w.season() == Season::Winter {
                    [0x8a, 0x92, 0x7a]
                } else {
                    [0xc8, 0xc0, 0x5a]
                };
                for r in 0..3 {
                    put(1, 1 + r * 2, 5, 1, crop);
                    put(1, 2 + r * 2, 5, 1, [0x4a, 0x6a, 0x2a]);
                }
            }
            Terrain::Road => {
                // 踩实的土路：碎石 + 两道车辙
                put(1, 2, 5, 1, [0x9c, 0x80, 0x5a]);
                put(1, 4, 5, 1, [0x9c, 0x80, 0x5a]);
                if h > 0.55 {
                    put(2 + (h * 41.0) as i32 % 3, 3, 1, 1, [0xca, 0xae, 0x84]);
                }
                if h < 0.22 {
                    put(4, 1, 1, 1, [0x86, 0x6c, 0x48]);
                }
            }
            Terrain::Water => {
                if h > 0.72 {
                    put(1 + (h * 97.0) as i32 % 3, 3, 3, 1, [0x3b, 0x74, 0xad]);
                }
            }
            Terrain::Grass => {
                if h > 0.68 && w.season() != Season::Winter {
                    put(2 + (h * 53.0) as i32 % 3, 2, 1, 2, [0x5d, 0xa3, 0x4c]);
                }
            }
            Terrain::Rock => {
                if h > 0.60 {
                    put(2, 2, 3, 2, [0x7c, 0x7c, 0x8a]);
                }
                if h > 0.86 {
                    put(1, 5, 4, 1, [0x4a, 0x4a, 0x55]);
                }
            }
            Terrain::Sand => {
                if h > 0.80 {
                    put(3, 3, 1, 1, [0xe8, 0xd6, 0x9a]);
                }
            }
            Terrain::Snow => {
                if h > 0.74 {
                    put(3, 4, 1, 1, [0xff, 0xff, 0xff]);
                }
            }
            Terrain::Ash => {
                if h > 0.55 {
                    put(2, 2, 2, 1, [0x4a, 0x4a, 0x52]);
                }
            }
        }

        let m = (y * W + x) * 3;
        self.mini[m] = base[0];
        self.mini[m + 1] = base[1];
        self.mini[m + 2] = base[2];
    }

    fn refresh(&mut self, w: &mut World) {
        if w.dirty_all {
            w.dirty_all = false;
            for y in 0..H {
                for x in 0..W {
                    self.paint_tile(w, x, y);
                }
            }
            w.dirty.clear();
        } else if !w.dirty.is_empty() {
            let list = std::mem::take(&mut w.dirty);
            for i in list {
                self.paint_tile(w, i % W, i / W);
            }
        }
    }

    /* ---------------- 基础绘制 ---------------- */

    #[inline]
    pub fn put(&mut self, x: i32, y: i32, c: [u8; 3]) {
        if x < 0 || y < 0 || x >= SW || y >= SH {
            return;
        }
        let o = ((y * SW + x) * 4) as usize;
        self.buf[o] = c[0];
        self.buf[o + 1] = c[1];
        self.buf[o + 2] = c[2];
        self.buf[o + 3] = 255;
    }

    pub fn fill_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3]) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(SW);
        let y1 = (y + h).min(SH);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        for yy in y0..y1 {
            let start = ((yy * SW + x0) * 4) as usize;
            let end = start + ((x1 - x0) * 4) as usize;
            for px in self.buf[start..end].chunks_exact_mut(4) {
                px[0] = c[0];
                px[1] = c[1];
                px[2] = c[2];
                px[3] = 255;
            }
        }
    }

    fn blend_all(&mut self, c: [u8; 3], a: f32) {
        if a <= 0.002 {
            return;
        }
        // 全屏混合每帧要跑 50 万像素（夜晚 + 晨昏 + 天气 + 闪光最多叠加 3 次），
        // 换成 8.8 定点整数乘加，省掉每像素 6 次浮点乘。
        let ia = (((1.0 - a) * 256.0).round() as u16).min(256);
        let fa = ((a * 256.0).round() as u16).min(256);
        let (r, g, b) = (c[0] as u16 * fa, c[1] as u16 * fa, c[2] as u16 * fa);
        for px in self.buf.chunks_exact_mut(4) {
            px[0] = ((px[0] as u16 * ia + r) >> 8).min(255) as u8;
            px[1] = ((px[1] as u16 * ia + g) >> 8).min(255) as u8;
            px[2] = ((px[2] as u16 * ia + b) >> 8).min(255) as u8;
        }
    }

    fn blit_world(&mut self, cam: &Cam) {
        let mut cols = [0i32; SW as usize];
        for sx in 0..SW {
            cols[sx as usize] = (cam.x + sx as f32 / cam.z) as i32;
        }
        for sy in 0..SH {
            let wy = (cam.y + sy as f32 / cam.z) as i32;
            if wy < 0 || wy >= VH {
                continue;
            }
            let wrow = (wy as usize) * VW as usize;
            let drow = (sy * SW) as usize * 4;
            for sx in 0..SW {
                let wx = cols[sx as usize];
                if wx < 0 || wx >= VW {
                    continue;
                }
                let s = (wrow + wx as usize) * 4;
                let d = drow + sx as usize * 4;
                self.buf[d..d + 3].copy_from_slice(&self.world[s..s + 3]);
            }
        }
    }

    /* ---------------- 单位 ---------------- */

    fn draw_sprite(&mut self, parts: &[Part], ox: f32, oy: f32, z: f32) {
        for part in parts {
            let x = (ox + (part.x - 1) as f32 * z).round() as i32;
            let y = (oy + (part.y - 1) as f32 * z).round() as i32;
            let w = ((part.w as f32 + 2.0) * z).round().max(1.0) as i32;
            let h = ((part.h as f32 + 2.0) * z).round().max(1.0) as i32;
            self.fill_rect(x, y, w, h, OUTLINE);
        }
        for part in parts {
            let x = (ox + part.x as f32 * z).round() as i32;
            let y = (oy + part.y as f32 * z).round() as i32;
            let w = (part.w as f32 * z).round().max(1.0) as i32;
            let h = (part.h as f32 * z).round().max(1.0) as i32;
            self.fill_rect(x, y, w, h, part.c);
        }
    }

    fn draw_unit(&mut self, u: &Unit, t: f32, cam: &Cam) {
        let wx = u.x * TILE as f32;
        let wy = u.y * TILE as f32;
        let sx = (wx - cam.x) * cam.z - 6.0 * cam.z;
        let sy = (wy - cam.y) * cam.z - 15.0 * cam.z;
        if sx < -40.0 || sy < -60.0 || sx > SW as f32 + 20.0 || sy > SH as f32 + 20.0 {
            return;
        }
        if cam.z < 0.55 {
            let c = FACTION_BODY[(u.f as usize).min(2)];
            self.fill_rect(sx.round() as i32, (sy + 8.0 * cam.z).round() as i32, 2, 2, c);
            return;
        }

        let f = (u.f as usize).min(2);
        // 朝向由模拟层带滞回地记住，渲染只读结果
        let flip = u.face < 0;
        let flash = u.flash > 0.0;

        // 脚下投影：单位不再像贴纸浮在地面上
        let z = cam.z;
        let sw = (9.0 * z).round().max(1.0) as i32;
        let sh = (2.0 * z).round().max(1.0) as i32;
        self.fill_rect(
            (sx + 2.0 * z).round() as i32,
            (sy + 14.0 * z).round() as i32,
            sw,
            sh,
            [0x14, 0x16, 0x12],
        );

        // 四帧行走：中-左-中-右，配合 1px 上下起伏。
        // 相位用模拟层累积的实际位移（walk_t），不用世界坐标：单位停下腿就停。
        let (phase, bob) = match u.act {
            Act::Walk | Act::Flee => {
                let p = ((u.walk_t * 2.6) as i32).rem_euclid(4);
                (p as usize, if p % 2 == 1 { -1 } else { 0 })
            }
            Act::Gather | Act::Farm | Act::Mine | Act::Build => {
                let p = ((u.act_t * 5.0) as i32).rem_euclid(4) as usize;
                (p, if p == 2 { 1 } else { 0 })
            }
            Act::Fight => (0, if (u.act_t * 6.0) as i32 % 2 == 0 { -1 } else { 1 }),
            Act::Rest => (0, 2),
            _ => {
                // 待机：缓慢呼吸。相位按 id 错开，整村人不会整齐划一地一起起伏
                let p = ((t * 0.9 + (u.id % 97) as f32 * 0.37) as i32).rem_euclid(4);
                (0, if p == 0 { -1 } else { 0 })
            }
        };

        let (body, legs_a) = body_rows(f, 0);
        let (_, legs_b) = body_rows(f, 1);

        let mut parts = art_parts(f, &body, 0, flash);
        let leg_rows: &[&str] = if phase == 1 || phase == 3 { &legs_b } else { &legs_a };
        let mut leg_parts = art_parts(f, leg_rows, 12, flash);
        if phase == 3 {
            // 第三帧用镜像的迈步腿，形成左右交替
            for part in leg_parts.iter_mut() {
                part.x = 12 - (part.x + part.w - 1);
            }
        }
        parts.extend(leg_parts);

        let pose: u8 = match u.act {
            Act::Fight => {
                if (u.act_t * 5.0) as i32 % 2 == 0 {
                    2
                } else {
                    1
                }
            }
            Act::Gather | Act::Farm | Act::Mine | Act::Build => match phase {
                1 => 1,
                2 => 2,
                _ => 0,
            },
            _ => 0,
        };
        // 职业外观：农夫草帽、战士头盔、工匠便帽、斥候兜帽、首领王冠
        let straw = [0xd8, 0xc0, 0x78];
        let capc = [0x8a, 0x5a, 0x3a];
        let hoodc = if f == 2 { [0x2f, 0x6a, 0x50] } else { [0x35, 0x35, 0x44] };
        match u.job {
            Job::Villager => {
                parts.push(p(3, 0, 7, 1, straw));
                parts.push(p(5, -1, 3, 1, straw));
            }
            Job::Warrior => {
                parts.push(p(4, 0, 5, 2, ARMOR[f]));
                parts.push(p(5, -1, 3, 1, PLUME));
            }
            Job::Builder => {
                parts.push(p(3, 0, 7, 1, capc));
                parts.push(p(4, -1, 5, 1, capc));
            }
            Job::Scout => {
                parts.push(p(3, 0, 7, 2, hoodc));
                parts.push(p(3, 2, 1, 2, hoodc));
                parts.push(p(9, 2, 1, 2, hoodc));
            }
            Job::Leader => {
                parts.push(p(4, 0, 5, 1, GOLD));
                parts.push(p(4, -1, 1, 1, GOLD));
                parts.push(p(6, -1, 1, 1, GOLD));
                parts.push(p(8, -1, 1, 1, GOLD));
            }
        }

        parts.extend(tool_parts(f, u.job, u.kind, pose, flash));

        // 英雄：背后一片披风（先画，压在身体下面）
        if u.hero && !flash {
            let cape = [
                (CLOTH[f][0] as f32 * 0.55) as u8,
                (CLOTH[f][1] as f32 * 0.5) as u8,
                (CLOTH[f][2] as f32 * 0.5) as u8,
            ];
            // 披风下摆跟着步态往后甩 1px，站着时垂下来
            let sway = if matches!(u.act, Act::Walk | Act::Flee) {
                if ((u.walk_t * 2.6) as i32).rem_euclid(2) == 0 { -1 } else { 0 }
            } else {
                0
            };
            parts.insert(0, p(1 + sway, 5, 2, 8, cape));
            parts.insert(0, p(2 + sway, 4, 3, 1, [0x9a, 0x7a, 0x30]));
        }

        // 同族也有深浅差异，避免整片一模一样。
        // 必须按 id 取：旧版按世界坐标取，单位一走动就会在两种深浅之间来回闪。
        let variant = (u.id.wrapping_mul(2_654_435_761) >> 16) & 1;
        if variant == 1 && !flash {
            for part in parts.iter_mut() {
                part.c = [
                    (part.c[0] as f32 * 0.86) as u8,
                    (part.c[1] as f32 * 0.86) as u8,
                    (part.c[2] as f32 * 0.86) as u8,
                ];
            }
        }

        for part in parts.iter_mut() {
            part.y += bob;
        }
        if u.act == Act::Rest {
            for part in parts.iter_mut() {
                part.y += 2;
            }
        }
        if flip {
            for part in parts.iter_mut() {
                part.x = 12 - (part.x + part.w - 1);
            }
        }

        // 出招/挥工具的那一帧整个身体朝面向方向探出 1px（配合工具姿势形成"前冲"）
        let lunge: i32 = match u.act {
            Act::Fight => {
                if (u.act_t * 6.0) as i32 % 2 == 0 {
                    1
                } else {
                    0
                }
            }
            Act::Gather | Act::Farm | Act::Mine | Act::Build => {
                if phase == 2 {
                    1
                } else {
                    0
                }
            }
            _ => 0,
        };
        let sxo = (sx + if flip { -lunge as f32 } else { lunge as f32 } * cam.z).round();
        let syo = sy.round();
        self.fill_rect(
            sxo as i32 + 2,
            (sy + 15.0 * cam.z).round() as i32,
            8,
            2,
            [0x0d, 0x0f, 0x15],
        );
        self.draw_sprite(&parts, sxo, syo, cam.z);

        // 溃逃 / 目睹神迹
        if cam.z >= 0.7 {
            let ix = sxo as i32 + 6;
            let iy = (syo - 7.0 * cam.z) as i32;
            if u.rout_t > 0.0 {
                self.fill_rect(ix, iy, 1, 3, [0xff, 0x54, 0x44]);
                self.fill_rect(ix, iy + 4, 1, 1, [0xff, 0x54, 0x44]);
            } else if u.awe_t > 0.0 {
                let pulse = if (u.awe_t * 6.0) as i32 % 2 == 0 { 1 } else { 0 };
                self.fill_rect(ix + pulse, iy + 1, 2, 1, [0xff, 0xe0, 0x80]);
                self.fill_rect(ix + pulse + 0, iy, 1, 3, [0xff, 0xe0, 0x80]);
            }
        }

        // 状态小图标
        if cam.z >= 0.8 {
            let ix = sxo as i32 + 6;
            let iy = (syo - 6.0 * cam.z) as i32;
            match u.act {
                Act::Rest => {
                    self.fill_rect(ix, iy, 2, 1, [0x8a, 0xa8, 0xd8]);
                    self.fill_rect(ix + 1, iy + 2, 2, 1, [0x8a, 0xa8, 0xd8]);
                }
                Act::Fight => {
                    self.fill_rect(ix, iy, 1, 3, [0xff, 0x6a, 0x52]);
                    self.fill_rect(ix, iy + 4, 1, 1, [0xff, 0x6a, 0x52]);
                }
                Act::Gather | Act::Farm | Act::Mine | Act::Build => {
                    if (u.act_t * 3.0) as i32 % 3 == 0 {
                        self.fill_rect(ix, iy, 2, 2, [0x9a, 0xd0, 0x6a]);
                    }
                }
                _ => {}
            }
        }

        // 英雄金色光环
        if u.hero && cam.z >= 0.7 {
            let cx = sxo as i32 + (6.5 * cam.z) as i32;
            let cy = syo as i32 + (14.0 * cam.z) as i32;
            for a in 0..10 {
                let ang = a as f32 / 10.0 * std::f32::consts::TAU;
                self.put(
                    cx + (ang.cos() * 9.0 * cam.z) as i32,
                    cy + (ang.sin() * 3.0 * cam.z) as i32,
                    [0xff, 0xc8, 0x40],
                );
            }
        } else if u.level > 1 && cam.z >= 0.8 {
            for k in 0..(u.level - 1) as i32 {
                self.fill_rect(
                    sxo as i32 + 1 + k * 3,
                    (syo - 3.0 * cam.z) as i32,
                    2,
                    2,
                    [0xff, 0xd1, 0x5c],
                );
            }
        }
    }

    /* ---------------- 建筑 ---------------- */

    fn draw_building(&mut self, b: &Building, cam: &Cam, time: f32, night: f32) {
        let wx = b.x * TILE as f32;
        let wy = b.y * TILE as f32;
        let sx = (wx - cam.x) * cam.z;
        let sy = (wy - cam.y) * cam.z;
        if sx < -80.0 || sy < -110.0 || sx > SW as f32 + 80.0 || sy > SH as f32 + 80.0 {
            return;
        }
        let z = cam.z;
        let f = (b.f as usize).min(2);
        let flag = FACTION_BODY[f];

        // 远景 LOD：缩得很小时建筑退化成族色块，和单位在 z<0.55 时的画法保持一致
        if z < 0.55 {
            let c = match b.kind {
                Kind::Wonder => GOLD,
                Kind::Shrine => [0xb0, 0xd8, 0xff],
                _ => flag,
            };
            self.fill_rect(
                (sx - 3.0 * z).round() as i32,
                (sy - 6.0 * z).round() as i32,
                (6.0 * z).round().max(2.0) as i32,
                (8.0 * z).round().max(2.0) as i32,
                c,
            );
            return;
        }

        // 建筑和单位用同一套描边语言：先画一遍扩 1px 的深色外框，再画填充。
        // 只给"块面"（面积够大）描边，窗棂、砖缝这类细节不描，否则会糊成一片黑。
        let mut rects: Vec<(i32, i32, i32, i32, [u8; 3])> = Vec::with_capacity(96);
        macro_rules! r {
            ($x:expr, $y:expr, $w:expr, $h:expr, $c:expr) => {{
                let rw = ($w * z).round().max(1.0) as i32;
                let rh = ($h * z).round().max(1.0) as i32;
                rects.push((
                    (sx + $x * z).round() as i32,
                    (sy + $y * z).round() as i32,
                    rw,
                    rh,
                    $c,
                ));
            }};
        }

        // 半透明叠加层（烟、神光、奇观光晕）统一排在填充之后画，
        // 否则会被后面的墙体/屋顶盖掉。
        let mut overlays: Vec<(i32, i32, i32, i32, [u8; 3], f32)> = Vec::with_capacity(8);
        macro_rules! ov {
            ($x:expr, $y:expr, $w:expr, $h:expr, $c:expr, $a:expr) => {
                overlays.push((
                    (sx + $x * z) as i32,
                    (sy + $y * z) as i32,
                    ($w * z).max(1.0) as i32,
                    ($h * z).max(1.0) as i32,
                    $c,
                    $a,
                ))
            };
        }
        macro_rules! flush {
            () => {
                for &(x, y, w, h, _) in &rects {
                    if w * h >= 6 {
                        self.fill_rect(x - 1, y - 1, w + 2, h + 2, OUTLINE);
                    }
                }
                for &(x, y, w, h, c) in &rects {
                    self.fill_rect(x, y, w, h, c);
                }
                for &(x, y, w, h, c, a) in &overlays {
                    self.blend_rect(x, y, w, h, c, a);
                }
            };
        }

        // 施工中：脚手架 + 半截墙 + 进度条
        if b.build < 1.0 {
            let hw = 13.0;
            for i in 0..5 {
                let x = -hw + i as f32 * (hw * 2.0 / 4.0);
                r!(x, -12.0, 0.6, 20.0, [0x9a, 0x7a, 0x50]);
            }
            r!(-hw, -12.0, hw * 2.0, 0.8, [0x9a, 0x7a, 0x50]);
            r!(-hw + 1.0, 4.0, hw * 2.0 - 2.0, 6.0, [0x6a, 0x5e, 0x4a]);
            let done = b.build.clamp(0.0, 1.0);
            r!(-hw + 1.0, 4.0, (hw * 2.0 - 2.0) * done, 6.0, [0x8a, 0x82, 0x6e]);
            r!(-hw, -16.0, hw * 2.0, 2.0, [0x22, 0x22, 0x2a]);
            r!(-hw, -16.0, hw * 2.0 * done, 2.0, [0x9a, 0xd0, 0x6a]);
            // 料堆
            r!(-16.0, 7.0, 4.0, 3.0, [0x7a, 0x5a, 0x34]);
            r!(-15.0, 5.0, 3.0, 2.0, [0x8a, 0x6a, 0x40]);
            flush!();
            return;
        }

        // 地面投影
        r!(-13.0, 7.0, 26.0, 2.4, [0x14, 0x18, 0x14]);
        // 窗户亮度跟着夜色渐变：旧版是 night>0.35 的硬阈值，入夜那一帧全村窗户会同时"啪"地亮起
        let glow = ((night - 0.22) / 0.38).clamp(0.0, 1.0);
        let win = [
            (0x6a as f32 + (0xff - 0x6a) as f32 * glow) as u8,
            (0x7e as f32 + (0xd8 - 0x7e) as f32 * glow) as u8,
            (0x8a as f32 + (0x7a - 0x8a) as f32 * glow) as u8,
        ];

        match b.kind {
            Kind::House => {
                // 墙
                r!(-10.0, -1.0, 20.0, 12.0, [0xa8, 0x88, 0x5e]);
                r!(-10.0, -1.0, 2.0, 12.0, [0x8e, 0x72, 0x4c]);
                r!(8.0, -1.0, 2.0, 12.0, [0x92, 0x76, 0x50]);
                for i in 0..3 {
                    r!(-9.0, 2.0 + i as f32 * 3.0, 18.0, 0.5, [0x8a, 0x70, 0x4a]);
                }
                // 屋顶（三层叠色 + 出檐）
                r!(-11.5, -2.0, 23.0, 2.4, [0x6e, 0x32, 0x22]);
                r!(-10.5, -4.2, 21.0, 2.4, [0x8a, 0x42, 0x2c]);
                r!(-8.0, -7.0, 16.0, 3.0, [0xa0, 0x50, 0x34]);
                r!(-5.0, -9.6, 10.0, 2.8, [0xb8, 0x60, 0x3c]);
                r!(-5.0, -10.2, 10.0, 0.8, [0xd8, 0x84, 0x54]);
                // 烟囱与烟
                r!(5.0, -11.0, 2.6, 6.0, [0x7a, 0x72, 0x68]);
                r!(5.0, -11.6, 2.6, 1.0, [0x96, 0x8e, 0x82]);
                for k in 0..3 {
                    let ph = ((time * 0.45) + k as f32 * 0.34).fract();
                    let py = -12.0 - ph * 9.0;
                    let pxx = 6.3 + (ph * 6.0).sin() * 1.6;
                    let w = 1.6 + ph * 1.8;
                    ov!(pxx - w * 0.5, py, w, w, [0xd8, 0xd8, 0xdc], (1.0 - ph) * 0.35);
                }
                // 门窗
                r!(-2.0, 3.0, 4.0, 8.0, [0x3a, 0x2c, 0x20]);
                r!(-2.0, 3.0, 4.0, 0.8, [0x5a, 0x44, 0x30]);
                r!(-7.5, 1.5, 2.4, 2.4, win);
                r!(5.0, 1.5, 2.4, 2.4, win);
                r!(-7.5, 1.5, 2.4, 0.6, [0x8a, 0x70, 0x4a]);
                r!(5.0, 1.5, 2.4, 0.6, [0x8a, 0x70, 0x4a]);
            }
            Kind::Granary => {
                r!(-9.0, 5.0, 18.0, 3.0, [0x6e, 0x66, 0x5a]);
                r!(-8.0, -7.0, 16.0, 13.0, [0xc4, 0xac, 0x7c]);
                r!(-8.0, -7.0, 2.0, 13.0, [0xa8, 0x92, 0x66]);
                r!(6.0, -7.0, 2.0, 13.0, [0xb0, 0x9a, 0x6c]);
                for i in 0..4 {
                    r!(-6.0 + i as f32 * 4.0, -7.0, 0.5, 13.0, [0xb0, 0x98, 0x6a]);
                }
                r!(-8.0, -1.0, 16.0, 1.0, [0x8a, 0x6a, 0x40]);
                r!(-8.0, 3.0, 16.0, 0.8, [0x8a, 0x6a, 0x40]);
                // 圆顶
                r!(-9.5, -9.0, 19.0, 2.6, [0x7a, 0x5a, 0x36]);
                r!(-7.5, -12.0, 15.0, 3.2, [0x9a, 0x74, 0x46]);
                r!(-4.5, -14.5, 9.0, 2.8, [0xb8, 0x8e, 0x58]);
                r!(-1.5, -16.0, 3.0, 1.8, [0xd0, 0xa6, 0x6a]);
                // 门与麻袋
                r!(-3.0, 5.0, 6.0, 4.0, [0x4a, 0x36, 0x22]);
                r!(-7.0, 6.0, 2.6, 2.6, [0xa8, 0x94, 0x6a]);
                r!(5.0, 6.2, 2.2, 2.2, [0x9c, 0x88, 0x62]);
            }
            Kind::Barracks => {
                r!(-12.0, -2.0, 24.0, 14.0, [0x8a, 0x86, 0x7a]);
                r!(-12.0, -2.0, 2.0, 14.0, [0x72, 0x6e, 0x64]);
                r!(10.0, -2.0, 2.0, 14.0, [0x78, 0x74, 0x6a]);
                for i in 0..3 {
                    r!(-11.0, 1.0 + i as f32 * 4.0, 22.0, 0.5, [0x6e, 0x6a, 0x60]);
                }
                // 石顶
                r!(-13.5, -5.0, 27.0, 3.2, [0x4a, 0x4c, 0x56]);
                r!(-12.0, -7.4, 24.0, 2.6, [0x5c, 0x5e, 0x68]);
                r!(-12.0, -7.8, 24.0, 0.7, [0x74, 0x76, 0x82]);
                // 雉堞
                for i in 0..5 {
                    r!(-12.5 + i as f32 * 5.4, -9.4, 3.0, 2.2, [0x6a, 0x6c, 0x76]);
                }
                // 门与箭窗
                r!(-3.5, 3.0, 7.0, 9.0, [0x2e, 0x2a, 0x24]);
                r!(-3.5, 3.0, 7.0, 1.0, [0x4a, 0x44, 0x38]);
                r!(-9.0, 2.0, 2.0, 4.0, [0x2a, 0x2a, 0x30]);
                r!(7.0, 2.0, 2.0, 4.0, [0x2a, 0x2a, 0x30]);
                // 军旗
                r!(12.0, -17.0, 0.9, 15.0, [0x5a, 0x44, 0x30]);
                r!(12.6, -17.0, 5.0, 3.4, flag);
                r!(12.6, -13.4, 3.6, 2.6, [flag[0], flag[1], flag[2]]);
                // 武器架
                for i in 0..3 {
                    r!(-16.0 + i as f32 * 2.4, -6.0, 0.7, 9.0, [0x6a, 0x62, 0x54]);
                    r!(-16.2 + i as f32 * 2.4, -7.4, 1.2, 1.6, [0xb8, 0xb8, 0xc0]);
                }
            }
            Kind::Shrine => {
                // 台阶
                r!(-9.0, 5.0, 18.0, 3.0, [0x6e, 0x6c, 0x76]);
                r!(-7.0, 3.0, 14.0, 2.2, [0x7e, 0x7c, 0x86]);
                // 柱身
                r!(-6.0, -8.0, 12.0, 11.0, [0x92, 0x90, 0x9c]);
                r!(-6.0, -8.0, 1.6, 11.0, [0xb4, 0xb2, 0xbe]);
                r!(4.4, -8.0, 1.6, 11.0, [0x74, 0x72, 0x7e]);
                // 屋顶
                r!(-8.0, -10.0, 16.0, 2.4, [0xa8, 0xa6, 0xb2]);
                r!(-6.0, -12.4, 12.0, 2.6, [0xc0, 0xbe, 0xca]);
                r!(-3.0, -14.2, 6.0, 2.0, [0xd8, 0xd6, 0xe2]);
                // 神光
                let pulse = 0.5 + 0.5 * (time * 1.6).sin();
                let orb = [
                    (140.0 + 90.0 * pulse) as u8,
                    (205.0 + 40.0 * pulse) as u8,
                    255,
                ];
                r!(-1.6, -18.0, 3.2, 3.2, orb);
                ov!(-4.0, -19.0, 8.0, 6.0, [0xb0, 0xd8, 0xff], 0.16 * pulse);
            }
            Kind::Tower => {
                // 塔身（上窄下宽）
                r!(-7.0, 6.0, 14.0, 3.0, [0x62, 0x62, 0x6c]);
                r!(-6.0, -14.0, 12.0, 20.0, [0x86, 0x84, 0x90]);
                r!(-6.0, -14.0, 1.6, 20.0, [0xa4, 0xa2, 0xae]);
                r!(4.4, -14.0, 1.6, 20.0, [0x6c, 0x6a, 0x76]);
                for i in 0..4 {
                    r!(-6.0, -11.0 + i as f32 * 5.0, 12.0, 0.6, [0x74, 0x72, 0x7e]);
                }
                // 塔顶雉堞
                r!(-7.6, -16.0, 15.2, 2.4, [0x5a, 0x5a, 0x66]);
                for i in 0..4 {
                    r!(-7.4 + i as f32 * 3.7, -18.6, 2.6, 2.8, [0x6e, 0x6e, 0x7a]);
                }
                // 箭窗与门
                r!(-1.2, -10.0, 2.4, 4.0, [0x24, 0x22, 0x28]);
                r!(-2.4, 2.0, 4.8, 6.0, [0x28, 0x26, 0x2c]);
                // 旗
                r!(7.0, -20.0, 0.8, 9.0, [0x5a, 0x44, 0x30]);
                r!(7.6, -20.0, 4.0, 2.8, flag);
            }
            Kind::Market => {
                // 集市：木棚 + 摊位 + 彩布
                r!(-14.0, 4.0, 28.0, 3.0, [0x6e, 0x5a, 0x40]);
                r!(-12.0, -4.0, 24.0, 8.0, [0xb8, 0x9a, 0x6a]);
                r!(-13.0, -7.0, 26.0, 3.0, [0x8a, 0x3a, 0x32]);
                for i in 0..3 {
                    r!(-12.0 + i as f32 * 8.0, -7.0, 0.6, 11.0, [0x5a, 0x44, 0x2e]);
                }
                // 摊位上的货筐
                r!(-10.0, 0.0, 4.0, 3.0, [0xc8, 0xaa, 0x62]);
                r!(-2.0, 0.0, 4.0, 3.0, [0x8a, 0x5a, 0x32]);
                r!(6.0, 0.0, 4.0, 3.0, [0x6a, 0x8a, 0x4a]);
                // 布幡
                r!(12.0, -14.0, 0.8, 12.0, [0x5a, 0x44, 0x30]);
                r!(12.6, -14.0, 4.0, 3.0, [0xd8, 0x8a, 0x3a]);
            }
            Kind::Wall => {
                // 城墙段：石基 + 雉堞
                r!(-18.0, -2.0, 36.0, 12.0, [0x7a, 0x76, 0x6e]);
                r!(-18.0, -2.0, 36.0, 1.2, [0x9a, 0x96, 0x8c]);
                for i in 0..9 {
                    r!(-18.0 + i as f32 * 4.0, 0.0, 0.5, 10.0, [0x66, 0x62, 0x5a]);
                }
                for i in 0..6 {
                    r!(-18.0 + i as f32 * 6.2, -6.0, 3.6, 4.2, [0x8a, 0x86, 0x7c]);
                }
                r!(-18.0, -6.0, 36.0, 1.2, [0x6a, 0x66, 0x5e]);
            }
            Kind::Wonder => {
                // 三层台基
                r!(-15.0, 4.0, 30.0, 5.0, [0xc8, 0xc0, 0xa2]);
                r!(-15.0, 4.0, 30.0, 1.0, [0xe8, 0xe0, 0xc2]);
                r!(-11.0, -2.0, 22.0, 6.0, [0xd2, 0xca, 0xac]);
                r!(-11.0, -2.0, 22.0, 1.0, [0xf0, 0xe8, 0xcc]);
                r!(-7.0, -8.0, 14.0, 6.0, [0xda, 0xd2, 0xb4]);
                r!(-7.0, -8.0, 14.0, 1.0, [0xf6, 0xee, 0xd4]);
                // 柱子
                for i in 0..5 {
                    let x = -13.0 + i as f32 * 6.5;
                    r!(x, -2.0, 1.6, 6.0, [0xb4, 0xac, 0x90]);
                }
                // 门洞
                r!(-3.0, 5.0, 6.0, 4.0, [0x3a, 0x30, 0x22]);
                // 金顶
                r!(-2.6, -18.0, 5.2, 10.0, GOLD);
                r!(-1.4, -24.0, 2.8, 6.4, [0xff, 0xe0, 0x80]);
                let pulse = 0.5 + 0.5 * (time * 1.1).sin();
                r!(-1.0, -28.0, 2.0, 2.0, [0xff, 0xf4, 0xc0]);
                ov!(-10.0, -28.0, 20.0, 24.0, [0xff, 0xe8, 0x9a], 0.10 + 0.10 * pulse);
            }
        }

        // 战损：裂纹
        let frac = b.hp / 160.0;
        if frac < 0.6 {
            r!(-5.0, 1.0, 1.0, 6.0, [0x2a, 0x24, 0x1e]);
            r!(-4.0, 4.0, 3.0, 1.0, [0x2a, 0x24, 0x1e]);
            if frac < 0.3 {
                r!(2.0, -2.0, 1.0, 8.0, [0x2a, 0x24, 0x1e]);
                r!(-1.0, 2.0, 4.0, 1.0, [0x2a, 0x24, 0x1e]);
                r!(0.0, 6.0, 3.0, 2.0, [0x14, 0x12, 0x10]);
            }
        }
        flush!();
    }

    fn draw_animal(&mut self, a: &Animal, cam: &Cam) {
        let sx = ((a.x * TILE as f32) - cam.x) * cam.z - 4.0 * cam.z;
        let sy = ((a.y * TILE as f32) - cam.y) * cam.z - 6.0 * cam.z;
        if sx < -20.0 || sy < -20.0 || sx > SW as f32 + 20.0 || sy > SH as f32 + 20.0 {
            return;
        }
        if cam.z < 0.55 {
            return;
        }
        let z = cam.z;
        let mut r = |x: f32, y: f32, w: f32, h: f32, c: [u8; 3]| {
            self.fill_rect(
                (sx + x * z).round() as i32,
                (sy + y * z).round() as i32,
                (w * z).round().max(1.0) as i32,
                (h * z).round().max(1.0) as i32,
                c,
            );
        };
        match a.kind {
            AnimalKind::Deer => {
                r(0.0, 2.0, 7.0, 4.0, [0x9a, 0x6a, 0x3a]);
                r(5.0, 0.0, 3.0, 3.0, [0xa8, 0x7a, 0x48]);
                r(6.0, -2.0, 1.0, 2.0, [0xd8, 0xcc, 0xa8]);
                r(8.0, -2.0, 1.0, 2.0, [0xd8, 0xcc, 0xa8]);
                r(1.0, 6.0, 1.0, 2.0, [0x6a, 0x4a, 0x28]);
                r(4.0, 6.0, 1.0, 2.0, [0x6a, 0x4a, 0x28]);
            }
            AnimalKind::Wolf => {
                r(0.0, 2.0, 8.0, 3.0, [0x6a, 0x6a, 0x72]);
                r(6.0, 0.0, 3.0, 3.0, [0x7a, 0x7a, 0x84]);
                r(8.0, 0.0, 1.0, 1.0, [0xd0, 0x30, 0x30]);
                r(1.0, 5.0, 1.0, 2.0, [0x4a, 0x4a, 0x52]);
                r(5.0, 5.0, 1.0, 2.0, [0x4a, 0x4a, 0x52]);
            }
        }
    }

    /* ---------------- 主绘制 ---------------- */

    pub fn draw(&mut self, w: &mut World, cam: &Cam, hover: Option<(i32, i32)>, tool: Tool) {
        self.refresh(w);
        for px in self.buf.chunks_exact_mut(4) {
            px[0] = 0x0b;
            px[1] = 0x0b;
            px[2] = 0x12;
            px[3] = 255;
        }
        self.blit_world(cam);
        self.draw_land(w, cam);

        for (&i, _) in w.burning.iter() {
            let x = (i % W) as f32 * TILE as f32;
            let y = (i / W) as f32 * TILE as f32;
            let sx = ((x - cam.x) * cam.z).round() as i32;
            let sy = ((y - cam.y) * cam.z).round() as i32;
            let s = (cam.z.max(0.6) * 7.0) as i32;
            if sx < -s || sy < -s || sx > SW || sy > SH {
                continue;
            }
            let fh = hash2(i as i32 % W as i32, (i / W) as i32);
            self.fill_rect(sx, sy, s, s, [0x3a, 0x1d, 0x0c]);
            self.fill_rect(sx + s / 4, sy + s / 3, (s / 2).max(1), (s / 2).max(1), [0xc9, 0x42, 0x0f]);
            self.fill_rect(
                sx + s / 4 + (fh * 2.0) as i32,
                sy + s / 4,
                (s / 3).max(1),
                (s / 3).max(1),
                [0xff, 0xc9, 0x4a],
            );
        }

        // 建筑 / 动物 / 单位一起按 y 排序
        let t = w.age;
        let mut order: Vec<(f32, u8, usize)> =
            Vec::with_capacity(w.units.len() + w.buildings.len() + w.animals.len());
        for (i, b) in w.buildings.iter().enumerate() {
            order.push((b.y, 0, i));
        }
        for (i, a) in w.animals.iter().enumerate() {
            order.push((a.y, 1, i));
        }
        for (i, u) in w.units.iter().enumerate() {
            if !u.dead {
                order.push((u.y, 2, i));
            }
        }
        order.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
        for (_, kind, idx) in order {
            match kind {
                0 => {
                    let b = w.buildings[idx];
                    self.draw_building(&b, cam, w.age, w.night());
                }
                1 => {
                    let a = w.animals[idx];
                    self.draw_animal(&a, cam);
                }
                _ => {
                    let u = w.units[idx];
                    self.draw_unit(&u, t, cam);
                }
            }
        }

        for pa in &w.particles {
            let sx = ((pa.x * TILE as f32 - cam.x) * cam.z).round() as i32;
            let sy = ((pa.y * TILE as f32 - cam.y) * cam.z).round() as i32;
            if sx < 0 || sy < 0 || sx >= SW || sy >= SH {
                continue;
            }
            let s = ((pa.size as f32 * cam.z).round() as i32).max(1);
            self.fill_rect(sx, sy, s, s, pa.color);
        }

        let dk = w.night();
        let sun = (w.age / 90.0 * std::f32::consts::TAU).sin();
        if dk > 0.01 {
            self.blend_all([0x0a, 0x0e, 0x2c], dk * 0.20);
        }
        // 清晨/黄昏：太阳低的时候加一层暖光
        if sun.abs() < 0.45 && dk < 0.55 {
            let warm = (1.0 - sun.abs() / 0.45) * 0.12;
            self.blend_all([0xff, 0x9a, 0x50], warm);
        }
        // 暗角
        self.vignette();
        if w.flash > 0.01 {
            self.blend_all([0xff, 0xf6, 0xd6], w.flash * 0.45);
        }

        if let Some((mx, my)) = hover {
            if mx >= 0 && my >= 0 && mx < W as i32 && my < H as i32 {
                let sx = ((mx as f32 * TILE as f32 - cam.x) * cam.z).round() as i32;
                let sy = ((my as f32 * TILE as f32 - cam.y) * cam.z).round() as i32;
                let s = (TILE as f32 * cam.z).round().max(2.0) as i32;
                let c = [0xff, 0xd1, 0x5c];
                self.fill_rect(sx, sy, s, 1, c);
                self.fill_rect(sx, sy + s - 1, s, 1, c);
                self.fill_rect(sx, sy, 1, s, c);
                self.fill_rect(sx + s - 1, sy, 1, s, c);
                if matches!(tool, Tool::Bolt | Tool::Bless) {
                    let r = if matches!(tool, Tool::Bolt) { 3.2 } else { 3.6 } * TILE as f32 * cam.z;
                    let (cx, cy) = (sx as f32 + s as f32 * 0.5, sy as f32 + s as f32 * 0.5);
                    for a in 0..64 {
                        let ang = a as f32 / 64.0 * std::f32::consts::TAU;
                        self.put((cx + ang.cos() * r) as i32, (cy + ang.sin() * r) as i32, [0x8a, 0x74, 0x36]);
                    }
                }
            }
        }

        self.draw_weather(w);

        if self.show_minimap {
            self.draw_minimap(w, cam);
        }
    }

    /// 雨 / 雪：全屏程序化粒子，不需要任何状态
    fn draw_weather(&mut self, w: &World) {
        match w.weather {
            1 => {
                let t = w.age;
                for i in 0..200 {
                    let h = hash2(i * 13 + 1, 7);
                    let x = (h * SW as f32 + (t * 30.0).sin() * 6.0) as i32;
                    let sp = 760.0 + h * 320.0;
                    let y = (t * sp + h * 1400.0).rem_euclid(SH as f32) as i32;
                    self.fill_rect(x, y, 1, 6, [0x8a, 0xaa, 0xd0]);
                }
                self.blend_all([0x18, 0x28, 0x48], 0.07);
            }
            2 => {
                let t = w.age;
                // 三层雪：远处细密、近处大而虚
                for i in 0..230 {
                    let h = hash2(i * 7 + 3, 11);
                    let d = hash2(i * 3 + 5, 17);
                    let size = if d > 0.78 { 2 } else { 1 };
                    let speed = 24.0 + d * 46.0;
                    let drift = (t * 0.7 + h * std::f32::consts::TAU).sin() * (3.0 + d * 7.0);
                    let x = (h * SW as f32 + drift) as i32;
                    let y = (t * speed + d * 1400.0).rem_euclid(SH as f32) as i32;
                    let c = if d > 0.78 {
                        [255, 255, 255]
                    } else {
                        [224, 234, 246]
                    };
                    self.fill_rect(x, y, size, size, c);
                }
                // 近景大雪花
                for i in 0..22 {
                    let h = hash2(i * 19 + 7, 29);
                    let drift = (t * 1.25 + h * std::f32::consts::TAU).sin() * 13.0;
                    let x = (h * SW as f32 + drift) as i32;
                    let y = (t * 72.0 + h * 900.0).rem_euclid(SH as f32) as i32;
                    self.blend_rect(x, y, 3, 3, [255, 255, 255], 0.5);
                    self.blend_rect(x, y, 1, 1, [255, 255, 255], 0.85);
                }
                self.blend_all([0xe6, 0xf0, 0xff], 0.06);
            }
            _ => {}
        }
    }

    fn blend_rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: [u8; 3], a: f32) {
        let x0 = x.max(0);
        let y0 = y.max(0);
        let x1 = (x + w).min(SW as i32);
        let y1 = (y + h).min(SH as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let ia = 1.0 - a;
        for py in y0..y1 {
            let row = py as usize * SW as usize;
            for px in x0..x1 {
                let o = (row + px as usize) * 4;
                self.buf[o] = (self.buf[o] as f32 * ia + c[0] as f32 * a) as u8;
                self.buf[o + 1] = (self.buf[o + 1] as f32 * ia + c[1] as f32 * a) as u8;
                self.buf[o + 2] = (self.buf[o + 2] as f32 * ia + c[2] as f32 * a) as u8;
            }
        }
    }

    /// 土路与势力范围：只画视野内的地块
    fn draw_land(&mut self, w: &World, cam: &Cam) {
        let tz = TILE as f32 * cam.z;
        if tz < 2.0 {
            return;
        }
        // 远景下道路只剩贴图里的两三个像素，路网基本读不出来（只有农田条纹还看得清）。
        // 按缩放给路块叠一层提亮：拉得越远越明显，镜头拉近后淡出，交给贴图里的车辙细节。
        let road_a = ((6.0 - tz) / 3.0).clamp(0.0, 1.0) * 0.55;
        let tx0 = (cam.x / TILE as f32).floor().max(0.0) as i32;
        let ty0 = (cam.y / TILE as f32).floor().max(0.0) as i32;
        let tx1 = (((cam.x + SW as f32 / cam.z) / TILE as f32).ceil() as i32).min(crate::sim::W as i32);
        let ty1 = (((cam.y + SH as f32 / cam.z) / TILE as f32).ceil() as i32).min(crate::sim::H as i32);
        let s = tz.ceil() as i32;
        for ty in ty0..ty1 {
            for tx in tx0..tx1 {
                let i = ty as usize * crate::sim::W + tx as usize;
                let sx = (tx as f32 * TILE as f32 - cam.x) * cam.z;
                let sy = (ty as f32 * TILE as f32 - cam.y) * cam.z;
                if sx < -tz || sy < -tz || sx > SW as f32 || sy > SH as f32 {
                    continue;
                }
                if w.road[i] != 0 {
                    if road_a > 0.01 {
                        self.blend_rect(sx as i32, sy as i32, s, s, [0xea, 0xd4, 0xa6], road_a);
                    }
                } else if w.owner[i] != 255 {
                    let c = crate::sim::FACTION_BODY[w.owner[i] as usize];
                    self.blend_rect(sx as i32, sy as i32, s, s, c, 0.09);
                }
                // 势力边界
                if w.owner[i] != 255 {
                    let own = w.owner[i];
                    let c = crate::sim::FACTION_BODY[own as usize];
                    if tx > 0 && w.owner[i - 1] != own {
                        self.blend_rect(sx as i32, sy as i32, 1, s, c, 0.5);
                    }
                    if ty > 0 && w.owner[i - crate::sim::W] != own {
                        self.blend_rect(sx as i32, sy as i32, s, 1, c, 0.5);
                    }
                }
            }
        }
    }

    fn vignette(&mut self) {
        // 形状在 Frame::new 里就量化好了，这里只剩一次整数乘加
        for (px, &q) in self.buf.chunks_exact_mut(4).zip(self.vig_idx.iter()) {
            let k = self.vig_k[q as usize];
            if k >= 256 {
                continue;
            }
            px[0] = ((px[0] as u16 * k) >> 8) as u8;
            px[1] = ((px[1] as u16 * k) >> 8) as u8;
            px[2] = ((px[2] as u16 * k) >> 8) as u8;
        }
    }

    fn draw_minimap(&mut self, w: &World, cam: &Cam) {
        let mw = 150i32;
        let mh = 94i32;
        let ox = 8;
        let oy = SH - mh - 8;
        self.fill_rect(ox - 1, oy - 1, mw + 2, mh + 2, [0x12, 0x14, 0x1c]);

        for y in 0..mh {
            let ty = (y as f32 / mh as f32 * H as f32) as usize;
            for x in 0..mw {
                let tx = (x as f32 / mw as f32 * W as f32) as usize;
                let m = (ty.min(H - 1) * W + tx.min(W - 1)) * 3;
                let d = (((oy + y) * SW + ox + x) * 4) as usize;
                self.buf[d] = (self.mini[m] as f32 * 0.85) as u8;
                self.buf[d + 1] = (self.mini[m + 1] as f32 * 0.85) as u8;
                self.buf[d + 2] = (self.mini[m + 2] as f32 * 0.85) as u8;
            }
        }

        for b in &w.buildings {
            let x = ox + (b.x / W as f32 * mw as f32) as i32;
            let y = oy + (b.y / H as f32 * mh as f32) as i32;
            let c = if b.build < 1.0 {
                [0x90, 0x80, 0x60]
            } else if b.kind == Kind::Shrine {
                [0xff, 0xe0, 0x70]
            } else {
                [0xf0, 0xe0, 0xb0]
            };
            self.fill_rect(x, y, 2, 2, c);
        }

        for u in &w.units {
            if u.dead {
                continue;
            }
            let x = ox + (u.x / W as f32 * mw as f32) as i32;
            let y = oy + (u.y / H as f32 * mh as f32) as i32;
            self.put(x, y, FACTION_BODY[(u.f as usize).min(2)]);
        }

        let vx = ox + (cam.x / VW as f32 * mw as f32) as i32;
        let vy = oy + (cam.y / VH as f32 * mh as f32) as i32;
        let vw = ((SW as f32 / cam.z) / VW as f32 * mw as f32).max(4.0) as i32;
        let vh = ((SH as f32 / cam.z) / VH as f32 * mh as f32).max(4.0) as i32;
        let c = [0xff, 0xd1, 0x5c];
        self.fill_rect(vx, vy, vw, 1, c);
        self.fill_rect(vx, vy + vh - 1, vw, 1, c);
        self.fill_rect(vx, vy, 1, vh, c);
        self.fill_rect(vx + vw - 1, vy, 1, vh, c);
    }

    pub fn write_ppm(&self, path: &str) -> std::io::Result<()> {
        use std::io::Write;
        let mut out: Vec<u8> = Vec::with_capacity((SW * SH * 3 + 32) as usize);
        out.extend_from_slice(format!("P6\n{} {}\n255\n", SW, SH).as_bytes());
        for px in self.buf.chunks_exact(4) {
            out.push(px[0]);
            out.push(px[1]);
            out.push(px[2]);
        }
        let mut f = std::fs::File::create(path)?;
        f.write_all(&out)
    }
}
