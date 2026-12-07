#![windows_subsystem = "windows"]

//! PIXEL GENESIS —— 用 macroquad（纯 Rust 游戏引擎）写的像素上帝模拟器。

mod render;
mod sim;
mod sound;

use macroquad::prelude::*;
use render::{Cam, Frame, SH, SW};
use sound::Sfx;
use sim::{Outcome, Tool, World, VH, VW};

/* ---------------- 布局常量 ---------------- */
const TOP_H: f32 = 42.0;
const STRIP_H: f32 = 18.0;
const BOT_H: f32 = 58.0;
const PANEL_W: f32 = 190.0;
const M: f32 = 8.0;

/* ---------------- 配色 ---------------- */
const BG: Color = Color::new(0.050, 0.050, 0.070, 1.0);
const CHROME: Color = Color::new(0.070, 0.070, 0.098, 1.0);
const EDGE: Color = Color::new(0.145, 0.145, 0.190, 1.0);
const GOLD: Color = Color::new(0.949, 0.753, 0.290, 1.0);
const TEXT: Color = Color::new(0.902, 0.902, 0.941, 1.0);
const DIM: Color = Color::new(0.541, 0.541, 0.620, 1.0);
const GOOD: Color = Color::new(0.561, 0.855, 0.580, 1.0);
const BAD: Color = Color::new(0.969, 0.600, 0.549, 1.0);

const ZOOMS: [f32; 6] = [0.5, 0.75, 1.0, 1.5, 2.0, 3.0];

fn window_conf() -> Conf {
    Conf {
        window_title: "像素创世 · PIXEL GENESIS".to_owned(),
        window_width: 1180,
        window_height: 860,
        high_dpi: true,
        window_resizable: true,
        sample_count: 1,
        ..Default::default()
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let arg = |name: &str| -> Option<String> {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
    };

    if args.iter().any(|a| a == "--dump") {
        dump(&args);
        return;
    }

    let seed: u64 = arg("--seed").and_then(|s| s.parse().ok()).unwrap_or_else(seed_from_clock);

    if let Some(path) = arg("--shot") {
        let after: f32 = arg("--after").and_then(|s| s.parse().ok()).unwrap_or(3.0);
        let pre: f32 = arg("--pre").and_then(|s| s.parse().ok()).unwrap_or(0.0);
        let zoom: f32 = arg("--zoom").and_then(|s| s.parse().ok()).unwrap_or(1.0);
        let focus: usize = arg("--focus").and_then(|s| s.parse().ok()).unwrap_or(0);
        let force_weather: Option<u8> = arg("--weather").and_then(|s| s.parse().ok());
        macroquad::Window::from_config(
            window_conf(),
            game(seed, Some((path, after)), pre, zoom, focus, force_weather),
        );
        return;
    }

    macroquad::Window::from_config(window_conf(), game(seed, None, 0.0, 1.0, 0, None));
}

fn seed_from_clock() -> u64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    (t.as_nanos() as u64) | 1
}

/* ------------------------------------------------------------------ */
/* 中文界面                                                            */
/* ------------------------------------------------------------------ */

fn load_cjk() -> Option<Font> {
    const CANDIDATES: [&str; 6] = [
        "C:/Windows/Fonts/simhei.ttf",
        "C:/Windows/Fonts/msyh.ttc",
        "C:/Windows/Fonts/msyhbd.ttc",
        "C:/Windows/Fonts/Deng.ttf",
        "C:/Windows/Fonts/simsun.ttc",
        "C:/Windows/Fonts/msyh.ttf",
    ];
    for path in CANDIDATES {
        let Ok(bytes) = std::fs::read(path) else { continue };
        if bytes.len() < 16 {
            continue;
        }
        let tag = &bytes[0..4];
        let plausible =
            tag == [0x00, 0x01, 0x00, 0x00] || tag == b"ttcf" || tag == b"OTTO" || tag == b"true";
        if !plausible {
            continue;
        }
        let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            load_ttf_font_from_bytes(&bytes)
        }));
        if let Ok(Ok(font)) = parsed {
            return Some(font);
        }
    }
    None
}

struct Ui {
    font: Option<Font>,
}

impl Ui {
    fn new() -> Self {
        Ui { font: load_cjk() }
    }
    fn width(&self, s: &str, size: f32) -> f32 {
        measure_text(s, self.font.as_ref(), size as u16, 1.0).width
    }
    fn draw(&self, s: &str, x: f32, top: f32, size: f32, color: Color) {
        draw_text_ex(
            s,
            x,
            top + size * 0.82,
            TextParams {
                font: self.font.as_ref(),
                font_size: size as u16,
                font_scale: 1.0,
                color,
                ..Default::default()
            },
        );
    }
    fn mid(&self, s: &str, x: f32, cy: f32, size: f32, color: Color) {
        self.draw(s, x, cy - size * 0.5, size, color);
    }
    fn right(&self, s: &str, right: f32, cy: f32, size: f32, color: Color) {
        let w = self.width(s, size);
        self.mid(s, right - w, cy, size, color);
    }
    fn centered(&self, s: &str, cx: f32, cy: f32, size: f32, color: Color) {
        let w = self.width(s, size);
        self.mid(s, cx - w * 0.5, cy, size, color);
    }
    /// 按显示宽度折行（中英混排安全），最多 max_lines 行，末行超长时补省略号。
    fn wrap(&self, s: &str, size: f32, max_w: f32, max_lines: usize) -> Vec<String> {
        if s.is_empty() || max_lines == 0 {
            return Vec::new();
        }
        if self.width(s, size) <= max_w {
            return vec![s.to_string()];
        }
        let mut lines: Vec<String> = Vec::new();
        let mut cur = String::new();
        for ch in s.chars() {
            let mut test = cur.clone();
            test.push(ch);
            if !cur.is_empty() && self.width(&test, size) > max_w {
                lines.push(std::mem::take(&mut cur));
            }
            cur.push(ch);
        }
        if !cur.is_empty() {
            lines.push(cur);
        }
        // 别让「。」这类收尾标点单独占一行：并回上一行（面板右侧还有余量）
        let is_punct = |c: char| "。，、；：！？）】」』…".contains(c);
        let mut i = 1;
        while i < lines.len() {
            if lines[i].chars().all(is_punct) {
                let tail = lines.remove(i);
                lines[i - 1].push_str(&tail);
            } else {
                i += 1;
            }
        }
        if lines.len() > max_lines {
            lines.truncate(max_lines);
            let last = lines.last_mut().unwrap();
            while !last.is_empty() && self.width(&format!("{last}…"), size) > max_w {
                last.pop();
            }
            last.push('…');
        }
        lines
    }
}

fn tool_name(t: Tool) -> &'static str {
    match t {
        Tool::Raise => "抬升",
        Tool::Lower => "下沉",
        Tool::Fire => "火焰",
        Tool::Bolt => "天雷",
        Tool::Human => "人类",
        Tool::Orc => "兽人",
        Tool::Elf => "精灵",
        Tool::Bless => "祝福",
    }
}

fn tool_cost(t: Tool) -> &'static str {
    match t {
        Tool::Raise | Tool::Lower => "0.6",
        Tool::Fire => "8",
        Tool::Bolt => "30",
        Tool::Bless => "18",
        _ => "12",
    }
}

/// 神力的真实消耗（和 tool_cost 的展示文案保持一致，底栏用它判断够不够放）
fn tool_price(t: Tool) -> f32 {
    match t {
        Tool::Raise | Tool::Lower => 0.6,
        Tool::Fire => 8.0,
        Tool::Bolt => 30.0,
        Tool::Bless => 18.0,
        _ => 12.0,
    }
}

fn tool_desc(t: Tool) -> &'static str {
    match t {
        Tool::Raise => "抬升地形，拖拽可连续改造",
        Tool::Lower => "下沉地形，挖湖造海",
        Tool::Fire => "烧草地/森林/农田，会掉信仰",
        Tool::Bolt => "重创半径 3 格，误伤自己人会掉信仰",
        Tool::Human => "降下一名人类村民",
        Tool::Orc => "降下一名兽人村民",
        Tool::Elf => "降下一名精灵村民",
        Tool::Bless => "治疗并提升他们的信仰",
    }
}

struct Toast {
    msg: String,
    t: f32,
}

impl Toast {
    fn new() -> Self {
        Toast { msg: String::new(), t: 0.0 }
    }
    fn set(&mut self, m: &str) {
        self.msg = m.to_string();
        self.t = 1.6;
    }
}

fn dump(args: &[String]) {
    let mut secs = 90.0f32;
    let mut out = "dump.ppm".to_string();
    let mut seed: u64 = 0x5eed_1234_abcd;
    let mut zoom: Option<f32> = None;
    let mut focus: Option<usize> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dump" if i + 1 < args.len() => {
                secs = args[i + 1].parse().unwrap_or(90.0);
                i += 1;
            }
            "--out" if i + 1 < args.len() => {
                out = args[i + 1].clone();
                i += 1;
            }
            "--seed" if i + 1 < args.len() => {
                seed = args[i + 1].parse().unwrap_or(seed);
                i += 1;
            }
            // 近景截图：--zoom 2 --focus 1 可以把镜头怼到兽人首都，用来检查人物/建筑细节
            "--zoom" if i + 1 < args.len() => {
                zoom = args[i + 1].parse().ok();
                i += 1;
            }
            "--focus" if i + 1 < args.len() => {
                focus = args[i + 1].parse().ok();
                i += 1;
            }
            _ => {}
        }
        i += 1;
    }
    let mut world = World::new(seed);
    for _ in 0..((secs / sim::TICK) as usize) {
        world.tick(sim::TICK);
    }
    let mut frame = Frame::new();
    frame.show_minimap = false;
    let cam = match (zoom, focus) {
        (None, None) => Cam { x: 0.0, y: 0.0, z: SW as f32 / VW as f32 },
        _ => {
            let z = zoom.unwrap_or(2.0).clamp(0.25, 6.0);
            let (fx, fy) = match focus {
                Some(f) if f < 3 => (world.factions[f].cx, world.factions[f].cy),
                _ => (VW as f32 / sim::TILE as f32 * 0.5, VH as f32 / sim::TILE as f32 * 0.5),
            };
            Cam {
                x: fx * sim::TILE as f32 - SW as f32 / z * 0.5,
                y: fy * sim::TILE as f32 - SH as f32 / z * 0.5,
                z,
            }
        }
    };
    frame.draw(&mut world, &cam, None, Tool::Raise);
    println!(
        "pop {} / {} / {}   faith {:.0}/{:.0}/{:.0}   food {:.0}/{:.0}/{:.0}   wood {:.0}/{:.0}/{:.0}   stone {:.0}/{:.0}/{:.0}   year {}",
        world.counts[0],
        world.counts[1],
        world.counts[2],
        world.factions[0].faith,
        world.factions[1].faith,
        world.factions[2].faith,
        world.factions[0].food,
        world.factions[1].food,
        world.factions[2].food,
        world.factions[0].wood,
        world.factions[1].wood,
        world.factions[2].wood,
        world.factions[0].stone,
        world.factions[1].stone,
        world.factions[2].stone,
        world.year()
    );
    for e in world.log.iter().rev().take(8) {
        println!("  {}年 {}", e.year, e.text);
    }
    // ---- 系统体检 ----
    {
        let rout = world.units.iter().filter(|u| u.rout_t > 0.0).count();
        let awe = world.units.iter().filter(|u| u.awe_t > 0.0).count();
        let roads = world.road.iter().filter(|v| **v != 0).count();
        let owners = world.owner.iter().filter(|v| **v != 255).count();
        let burn = world.burning.len();
        let morale: f32 = {
            let v: Vec<f32> = world.units.iter().filter(|u| !u.dead).map(|u| u.morale).collect();
            if v.is_empty() { 0.0 } else { v.iter().sum::<f32>() / v.len() as f32 }
        };
        let ally = world.alliance[0][1] as u8 + world.alliance[0][2] as u8 + world.alliance[1][2] as u8;
        println!(
            "chk rout={} awe={} roads={} owned={} burning={} morale={:.0} ally={} fallen={:?} rel={:?}",
            rout, awe, roads, owners, burn, morale, ally, world.fallen,
            [
                (world.factions[0].rel[1] as i32, world.factions[0].rel[2] as i32),
                (world.factions[1].rel[0] as i32, world.factions[1].rel[2] as i32),
                (world.factions[2].rel[0] as i32, world.factions[2].rel[1] as i32),
            ]
        );
    }
    let mut jobs = [0usize; 5];
    for u in world.units.iter() { if u.dead { continue; } match u.job {
        sim::Job::Villager => jobs[0] += 1, sim::Job::Warrior => jobs[1] += 1,
        sim::Job::Builder => jobs[2] += 1, sim::Job::Scout => jobs[3] += 1, _ => jobs[4] += 1 } }
    let fcount: Vec<usize> = (0..3).map(|f| world.units.iter().filter(|u| !u.dead && u.f as usize == f && u.job == sim::Job::Villager).count()).collect();
    println!("jobs 农/战/工/斥/首 = {:?}   各族农夫={:?}", jobs, fcount);
    let army: Vec<usize> = (0..3).map(|f| world.units.iter().filter(|u| !u.dead && u.f as usize == f && u.job == sim::Job::Warrior).count()).collect();
    let farms: Vec<usize> = (0..3).map(|f| world.stats[f].farms).collect();
    // 连片度：每块田平均有几个同族的相邻田
    let mut adj_sum = 0usize;
    let mut adj_n = 0usize;
    for y in 1..sim::H - 1 {
        for x in 1..sim::W - 1 {
            let i = y * sim::W + x;
            if world.terrain[i] != sim::Terrain::Farm { continue; }
            let o = world.farm_owner[i];
            if o == 0 { continue; }
            adj_n += 1;
            for (nx, ny) in [(x+1,y),(x-1,y),(x,y+1),(x,y-1)] {
                let j = ny * sim::W + nx;
                if world.terrain[j] == sim::Terrain::Farm && world.farm_owner[j] == o { adj_sum += 1; }
            }
        }
    }
    if adj_n > 0 { println!("farm_adj={:.2}", adj_sum as f32 / adj_n as f32); }
    // 最近同族邻居的平均距离
    let mut nn_sum = 0.0f32; let mut nn_n = 0usize;
    for a in world.units.iter() {
        if a.dead { continue; }
        let mut best = f32::MAX;
        for b in world.units.iter() {
            if b.dead || b.f != a.f || std::ptr::eq(a, b) { continue; }
            let d = (a.x-b.x).hypot(a.y-b.y);
            if d < best { best = d; }
        }
        if best < f32::MAX { nn_sum += best; nn_n += 1; }
    }
    if nn_n > 0 { println!("nn_dist={:.2}", nn_sum / nn_n as f32); }
    // 拥挤度：身边 1.5 格内同族邻居 ≥3 个就算"扎堆"，另外统计几乎完全重叠的对数
    {
        let live: Vec<&sim::Unit> = world.units.iter().filter(|u| !u.dead).collect();
        let mut dense = 0usize;
        let mut overlap = 0usize;
        let mut worst = 0usize;
        // 扎堆单位按「职业+行为」分类，用来判断是哪一类人在挤
        let mut by_job = [0usize; 5];
        let mut by_act = [0usize; 6];
        let mut dsum = 0.0f32;
        for a in &live {
            let mut n = 0usize;
            for b in &live {
                if a.f != b.f || std::ptr::eq(*a, *b) { continue; }
                let d = (a.x - b.x).hypot(a.y - b.y);
                if d < 1.5 { n += 1; }
                if d < 0.6 { overlap += 1; }
            }
            worst = worst.max(n);
            if n >= 3 {
                dense += 1;
                by_job[match a.job {
                    sim::Job::Villager => 0, sim::Job::Warrior => 1, sim::Job::Builder => 2,
                    sim::Job::Scout => 3, _ => 4 }] += 1;
                by_act[match a.act {
                    sim::Act::Idle => 0, sim::Act::Walk => 1, sim::Act::Fight => 2,
                    sim::Act::Flee => 3, sim::Act::Rest => 4, _ => 5 }] += 1;
                let f = a.f as usize;
                dsum += (a.x - world.factions[f].cx).hypot(a.y - world.factions[f].cy);
            }
        }
        println!(
            "crowd dense={} overlap_pairs={} worst_neighbors={} of {}  by_job(农战工斥首)={:?} by_act(闲走战逃休*)={:?} avg_dist_to_capital={:.1}",
            dense, overlap / 2, worst, live.len(), by_job, by_act,
            if dense > 0 { dsum / dense as f32 } else { 0.0 }
        );
        // 画面重叠：人物精灵约 7×16 像素、格子 7 像素，也就是一个人占 1 格宽、2.3 格高。
        // 逻辑上"没撞"的两个人，精灵可能已经叠在一起——这才是截图里糊成一片的原因。
        let mut vis = 0usize;
        let mut vis_pairs = 0usize;
        let mut worst_vis = 0usize;
        let mut vjob = [0usize; 5];
        let mut vact = [0usize; 6];
        // 严重重叠：精灵大面积叠在一起（糊成一片的那种）
        let mut bad = 0usize;
        let mut bad_pairs = 0usize;
        let mut bjob = [0usize; 5];
        let mut bact = [0usize; 6];
        for a in &live {
            let mut n = 0usize;
            for b in &live {
                if a.f != b.f || std::ptr::eq(*a, *b) { continue; }
                let (dx, dy) = ((a.x - b.x).abs(), (a.y - b.y).abs());
                if dx < 1.0 && dy < 2.2 {
                    n += 1;
                    vis_pairs += 1;
                    if dx < 0.7 && dy < 1.6 {
                        bad_pairs += 1;
                    }
                }
            }
            worst_vis = worst_vis.max(n);
            if n >= 2 {
                vis += 1;
                vjob[match a.job {
                    sim::Job::Villager => 0, sim::Job::Warrior => 1, sim::Job::Builder => 2,
                    sim::Job::Scout => 3, _ => 4 }] += 1;
                vact[match a.act {
                    sim::Act::Idle => 0, sim::Act::Walk => 1, sim::Act::Fight => 2,
                    sim::Act::Flee => 3, sim::Act::Rest => 4, _ => 5 }] += 1;
            }
            let mut nb = 0usize;
            for b in &live {
                if a.f != b.f || std::ptr::eq(*a, *b) { continue; }
                if (a.x - b.x).abs() < 0.7 && (a.y - b.y).abs() < 1.6 {
                    nb += 1;
                }
            }
            if nb >= 1 {
                bad += 1;
                bjob[match a.job {
                    sim::Job::Villager => 0, sim::Job::Warrior => 1, sim::Job::Builder => 2,
                    sim::Job::Scout => 3, _ => 4 }] += 1;
                bact[match a.act {
                    sim::Act::Idle => 0, sim::Act::Walk => 1, sim::Act::Fight => 2,
                    sim::Act::Flee => 3, sim::Act::Rest => 4, _ => 5 }] += 1;
            }
        }
        println!(
            "visual touched_units={} touched_pairs={} worst_stack={}  by_job(农战工斥首)={:?} by_act(闲走战逃休*)={:?}",
            vis, vis_pairs / 2, worst_vis, vjob, vact
        );
        println!(
            "overlap bad_units={} bad_pairs={} of {} ({:.1}%)  by_job(农战工斥首)={:?} by_act(闲走战逃休*)={:?}",
            bad, bad_pairs / 2, live.len(),
            if live.is_empty() { 0.0 } else { bad as f32 * 100.0 / live.len() as f32 },
            bjob, bact
        );
    }
    println!("warriors={:?} farms={:?}", army, farms);
    // 建筑构成：按族统计六类建筑（含在建），并标出奇观开工/进度
    {
        let names = ["房", "仓", "兵", "龛", "塔", "奇", "市", "墙"];
        let mut line = String::from("buildings");
        for f in 0..3 {
            let mut n = [0usize; 8];
            let mut wb = 0.0f32;
            for b in world.buildings.iter().filter(|b| b.f as usize == f) {
                let k = match b.kind {
                    sim::Kind::House => 0,
                    sim::Kind::Granary => 1,
                    sim::Kind::Barracks => 2,
                    sim::Kind::Shrine => 3,
                    sim::Kind::Tower => 4,
                    sim::Kind::Wonder => {
                        wb = b.build;
                        5
                    }
                    sim::Kind::Market => 6,
                    sim::Kind::Wall => 7,
                };
                n[k] += 1;
            }
            line.push_str(&format!("  {}:", sim::FACTION_CN[f]));
            for (k, name) in names.iter().enumerate() {
                if n[k] > 0 {
                    line.push_str(&format!("{}{}", name, n[k]));
                }
            }
            line.push_str(&format!("[{}]", n.iter().sum::<usize>()));
            if wb > 0.0 {
                line.push_str(&format!("(奇观{:.0}%)", wb * 100.0));
            }
        }
        println!("{line}");
    }
    println!(
        "wonder={} fallen={:?} ally={:?} wars={:?} known={:?} targeting={:?}",
        world.wonder_owner,
        world.fallen,
        [world.alliance[0][1], world.alliance[0][2], world.alliance[1][2]],
        world.wars,
        world.known.iter().map(|k| k.len()).collect::<Vec<_>>(),
        world.war_target
    );
    println!(
        "ambition={:?} war_t={:?} wp={:?} army={:?}",
        world.ambition,
        world.war_t,
        world.army_wp,
        world.army_size
    );
    println!(
        "era={:?} outposts={:?} patron={} trade={:?} exhaust={:?}",
        world.era,
        world.outposts.iter().map(|v| v.len()).collect::<Vec<_>>(),
        world.patron,
        world.trade,
        world.war_exhaust
    );
    {
        let deer = world.animals.iter().filter(|a| a.kind == sim::AnimalKind::Deer).count();
        let wolves = world.animals.iter().filter(|a| a.kind == sim::AnimalKind::Wolf).count();
        println!("wild deer={deer} wolves={wolves} doctrine={:?}", world.doctrine);
        let mut kinds = [[0usize; 3]; 3];
        for u in world.units.iter().filter(|u| !u.dead && u.job == sim::Job::Warrior) {
            let k = match u.kind {
                sim::UnitKind::Melee => 0,
                sim::UnitKind::Ranged => 1,
                sim::UnitKind::Heavy => 2,
            };
            kinds[u.f as usize][k] += 1;
        }
        println!("tech={:?} kinds={:?}", world.tech, kinds);
    }
    {
        let dist: Vec<Option<f32>> = (0..3)
            .map(|f| {
                world.war_target[f].map(|t| {
                    ((world.army_pos[f].0 - t.0).powi(2) + (world.army_pos[f].1 - t.1).powi(2)).sqrt()
                })
            })
            .collect();
        println!(
            "war fights={} deaths={} army_hp={:?} dist={:?}",
            world.fights, world.deaths, world.army_hp, dist
        );
        let mut wet_units = 0;
        let mut out_units = 0;
        for u in world.units.iter().filter(|u| !u.dead) {
            if u.x < 0.0 || u.y < 0.0 || u.x >= sim::W as f32 || u.y >= sim::H as f32 {
                out_units += 1;
                continue;
            }
            let t = world.terrain[(u.y as usize) * sim::W + u.x as usize];
            if !t.passable() {
                wet_units += 1;
            }
        }
        let wet_buildings = world
            .buildings
            .iter()
            .filter(|b| {
                let t = world.terrain[(b.y as usize).min(sim::H - 1) * sim::W + (b.x as usize).min(sim::W - 1)];
                !t.passable()
            })
            .count();
        if wet_buildings > 0 {
            // 建筑泡在水/岩里多半是地形被改过（陨石、下沉、河流改道）留下的，
            // 打出来才知道是哪一族哪种建筑，方便定位
            for b in world.buildings.iter().filter(|b| {
                let t = world.terrain[(b.y as usize).min(sim::H - 1) * sim::W + (b.x as usize).min(sim::W - 1)];
                !t.passable()
            }) {
                let i = (b.y as usize).min(sim::H - 1) * sim::W + (b.x as usize).min(sim::W - 1);
                println!(
                    "  wet building: {} {} at ({:.1},{:.1}) terrain={:?} build={:.2} hp={:.0}",
                    sim::FACTION_CN[b.f as usize],
                    b.kind.name(),
                    b.x,
                    b.y,
                    world.terrain[i],
                    b.build,
                    b.hp
                );
            }
        }
        println!(
            "invalid wet_units={wet_units} out_units={out_units} wet_buildings={wet_buildings}"
        );
        let fighting = world.units.iter().filter(|u| !u.dead && u.act == sim::Act::Fight).count();
        let mut min_foe = f32::MAX;
        for a in world.units.iter().filter(|u| !u.dead) {
            for b in world.units.iter().filter(|u| !u.dead) {
                if a.f == b.f {
                    continue;
                }
                min_foe = min_foe.min((a.x - b.x).hypot(a.y - b.y));
            }
        }
        println!("combat fighting={fighting} min_enemy_dist={min_foe:.2}");
    }
    let stuck = world.units.iter().filter(|u| u.stuck_t > 0.8).count();
    let walking = world.units.iter().filter(|u| u.act == sim::Act::Walk).count();
    let frozen = world.units.iter().filter(|u| u.still_t > 1.2).count();
    println!("stuck={} frozen={} walking={}", stuck, frozen, walking);
    {
        // 全员行为分布：用来确认"大部分人在干什么"
        let mut acts = [0usize; 6];
        for u in world.units.iter().filter(|u| !u.dead) {
            acts[match u.act {
                sim::Act::Idle => 0, sim::Act::Walk => 1, sim::Act::Fight => 2,
                sim::Act::Flee => 3, sim::Act::Rest => 4, _ => 5 }] += 1;
        }
        println!("acts(闲走战逃休*)={:?}", acts);
    }
    match frame.write_ppm(&out) {
        Ok(()) => println!("wrote {out}"),
        Err(e) => eprintln!("write failed: {e}"),
    }
}

fn clamp_cam(cam: &mut Cam) {
    let vw = SW as f32 / cam.z;
    let vh = SH as f32 / cam.z;
    let over = 48.0;
    if vw >= VW as f32 {
        cam.x = (VW as f32 - vw) * 0.5;
    } else {
        cam.x = cam.x.clamp(-over, VW as f32 - vw + over);
    }
    if vh >= VH as f32 {
        cam.y = (VH as f32 - vh) * 0.5;
    } else {
        cam.y = cam.y.clamp(-over, VH as f32 - vh + over);
    }
}

fn center_on(cam: &mut Cam, x: f32, y: f32) {
    cam.x = x * sim::TILE as f32 - SW as f32 / cam.z * 0.5;
    cam.y = y * sim::TILE as f32 - SH as f32 / cam.z * 0.5;
    clamp_cam(cam);
}

/* ------------------------------------------------------------------ */

/// 一帧的界面布局：所有区域尺寸只在这里算一次
struct Layout {
    area: Rect,
    world: Rect,
    dock: Rect,
    scale: f32,
}

impl Layout {
    fn new(sw: f32, sh: f32, panel_open: bool) -> Layout {
        let panel_w = if panel_open { PANEL_W } else { 0.0 };
        let area = Rect::new(
            M,
            TOP_H + STRIP_H + M,
            (sw - M * 2.0 - panel_w).max(80.0),
            (sh - (TOP_H + STRIP_H + M) - BOT_H - M).max(80.0),
        );
        let scale = (area.w / SW as f32).min(area.h / SH as f32).max(0.2);
        let dw = SW as f32 * scale;
        let dh = SH as f32 * scale;
        let world = Rect::new(
            area.x + (area.w - dw) * 0.5,
            area.y + (area.h - dh) * 0.5,
            dw,
            dh,
        );
        let dock = Rect::new(0.0, sh - BOT_H, sw, BOT_H);
        Layout { area, world, dock, scale }
    }
}

async fn game(
    seed: u64,
    shot: Option<(String, f32)>,
    pre: f32,
    zoom0: f32,
    focus: usize,
    force_weather: Option<u8>,
) {
    let ui = Ui::new();
    let sfx = Sfx::load().await;
    let mut world = World::new(seed);
    if pre > 0.0 {
        for _ in 0..((pre / sim::TICK) as usize) {
            world.tick(sim::TICK);
        }
    }

    if let Some(w) = force_weather {
        world.weather = w;
        world.weather_t = 9999.0;
    }
    let mut cam = Cam { x: 0.0, y: 0.0, z: zoom0 };
    let f0 = focus.min(2);
    let (fx, fy) = if world.army_size[f0] > 3 {
        world.army_pos[f0]
    } else {
        (world.factions[f0].cx, world.factions[f0].cy)
    };
    center_on(&mut cam, fx, fy);

    let mut frame = Frame::new();
    let init = Image::gen_image_color(SW as u16, SH as u16, WHITE);
    let tex = Texture2D::from_image(&init);
    tex.set_filter(FilterMode::Nearest);

    let mut tool = Tool::Raise;
    let mut toast = Toast::new();
    let mut acc = 0.0f32;
    let mut last_tile: Option<(i32, i32)> = None;
    let mut dragging = false;
    let mut panning = false;
    let mut last_mouse = (0.0f32, 0.0f32);
    let mut show_panel = true;
    let mut paused = false;
    let mut speed = 1.0f32;
    let mut hand = true;
    let mut selected: Option<u32> = None;
    let mut holding = false;
    let mut pan_drag = false;
    let mut log_scroll: usize = 0;
    // 编年史折行缓存：(log_seq, scroll, 栏宽, [(折行结果, tone)])
    let mut log_cache: (u32, usize, f32, Vec<(Vec<String>, u8)>) = (u32::MAX, 0, 0.0, Vec::new());
    let mut frames = 0u32;
    let mut overlay: Option<String> = None;
    let mut detail: Option<usize> = std::env::args()
        .position(|a| a == "--detail")
        .and_then(|i| std::env::args().nth(i + 1))
        .and_then(|v| v.parse().ok());
    let mut victory_seen = shot.is_some();
    let mut timeout_seen = shot.is_some();
    let mut defeat_seen = shot.is_some();
    let mut alert: Option<(String, f32, u8)> = None;
    let mut alert_queue: std::collections::VecDeque<(String, u8)> = std::collections::VecDeque::new();
    let mut seen_seq = world.log_seq;
    let mut autosave_t = 60.0f32;
    let mut reforge_arm = 0.0f32;
    let mut tut_t = 0.0f32;
    let mut tut_done = shot.is_some();
    let save_path = "save.pgx";

    loop {
        /* ---------------- 时间 ---------------- */
        let dt = get_frame_time().min(0.1);
        if !paused {
            acc += dt * speed;
        }
        let mut guard = 0;
        while acc >= sim::TICK && guard < 12 {
            world.tick(sim::TICK);
            acc -= sim::TICK;
            guard += 1;
        }
        if guard == 12 {
            acc = 0.0;
        }
        toast.t -= dt;
        if reforge_arm > 0.0 {
            reforge_arm = (reforge_arm - dt).max(0.0);
        }
        autosave_t -= dt;
        if autosave_t <= 0.0 {
            autosave_t = 60.0;
            if let Err(e) = world.save_to("autosave.pgx") {
                // 磁盘满 / 无权限时静默失败会让人以为有自动存档
                toast.set(&format!("自动存档失败：{e}"));
            }
        }
        if !tut_done {
            tut_t += dt;
            // 拖地图也算"上手了"：旧版只有点中单位或放神力才算，拖了半天地图引导还在
            if tut_t > 15.0 || panning || pan_drag {
                tut_done = true;
            }
        }
        if world.log_seq != seen_seq {
            // 一个 tick 可能一口气产生好几条大事（宣战 + 盟友参战 + 首领战死）。
            // 旧版只取 log.last()，前面的全被吞掉，玩家只看到最后一条。
            let added = world.log_seq.wrapping_sub(seen_seq) as usize;
            seen_seq = world.log_seq;
            let take = added.min(world.log.len());
            let mut newest_first: Vec<(String, u8)> = world
                .log
                .iter()
                .rev()
                .take(take)
                .filter(|e| e.tone >= 1)
                .map(|e| (format!("{}年 {}", e.year, e.text), e.tone))
                .collect();
            newest_first.reverse();
            for (text, tone) in newest_first {
                alert_queue.push_back((text, tone));
            }
            if let Some((text, tone)) = alert_queue.back() {
                sfx.on_event(text, *tone);
            }
        }
        if alert.is_none() {
            if let Some((text, tone)) = alert_queue.pop_front() {
                alert = Some((text, 4.5, tone));
            }
        }
        if let Some((_, t, _)) = &mut alert {
            *t -= dt;
            if *t <= 0.0 {
                alert = None;
            }
        }

        /* ---------------- 布局 ---------------- */
        let sw = screen_width();
        let sh = screen_height();

        let lay = Layout::new(sw, sh, show_panel);
        let scale = lay.scale;
        let dw = lay.world.w;
        let dh = lay.world.h;
        let ox = lay.world.x;
        let oy = lay.world.y;

        let (mx, my) = mouse_position();
        let inside = mx >= ox && mx < ox + dw && my >= oy && my < oy + dh;
        let fbx = (mx - ox) / scale;
        let fby = (my - oy) / scale;

        /* ---------------- 摄像机 ---------------- */
        let wheel = mouse_wheel().1;
        let over_panel = show_panel
            && mx >= sw - PANEL_W
            && my >= TOP_H + STRIP_H
            && my < sh - BOT_H;
        if wheel != 0.0 && over_panel {
            // 侧栏滚轮翻更早的编年史，不再触发缩放
            if wheel > 0.0 {
                log_scroll = (log_scroll + 1).min(world.log.len().saturating_sub(1));
            } else {
                log_scroll = log_scroll.saturating_sub(1);
            }
        } else if wheel != 0.0 && !panning {
            let idx = ZOOMS.iter().position(|z| (*z - cam.z).abs() < 0.001).unwrap_or(2);
            let next = if wheel > 0.0 {
                (idx + 1).min(ZOOMS.len() - 1)
            } else {
                idx.saturating_sub(1)
            };
            if ZOOMS[next] != cam.z {
                let wx = cam.x + fbx / cam.z;
                let wy = cam.y + fby / cam.z;
                cam.z = ZOOMS[next];
                cam.x = wx - fbx / cam.z;
                cam.y = wy - fby / cam.z;
                clamp_cam(&mut cam);
            }
        }

        let mut pan = vec2(0.0, 0.0);
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Left) {
            pan.x -= 1.0;
        }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) {
            pan.x += 1.0;
        }
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Up) {
            pan.y -= 1.0;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) {
            pan.y += 1.0;
        }
        if pan != vec2(0.0, 0.0) {
            cam.x += pan.x * 420.0 * dt / cam.z;
            cam.y += pan.y * 420.0 * dt / cam.z;
            clamp_cam(&mut cam);
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            panning = true;
            last_mouse = (mx, my);
        }
        if panning {
            if is_mouse_button_down(MouseButton::Right) {
                cam.x -= (mx - last_mouse.0) / scale / cam.z;
                cam.y -= (my - last_mouse.1) / scale / cam.z;
                last_mouse = (mx, my);
                clamp_cam(&mut cam);
            } else {
                panning = false;
            }
        }

        /* ---------------- 按键 ---------------- */
        if is_key_pressed(KeyCode::Tab) {
            show_panel = !show_panel;
        }
        if is_mouse_button_pressed(MouseButton::Left) && my < TOP_H {
            let mut ccx = sw - M;
            for f in (0..3).rev() {
                let label = format!("{} {}", sim::FACTION_CN[f], world.counts[f]);
                let w = ui.width(&label, 12.0);
                let x = ccx - w;
                if mx >= x - 14.0 && mx <= x + w + 4.0 {
                    detail = if detail == Some(f) { None } else { Some(f) };
                }
                ccx = x - 26.0;
            }
        }
        if is_mouse_button_pressed(MouseButton::Right) {
            detail = None;
        }

        if is_key_pressed(KeyCode::F5) {
            // 覆盖前留一份上一版存档，手滑存错还能退回去
            if std::path::Path::new(save_path).exists() {
                let _ = std::fs::copy(save_path, format!("{save_path}.bak"));
            }
            match world.save_to(save_path) {
                Ok(()) => toast.set("已存档"),
                Err(e) => toast.set(&format!("存档失败：{e}")),
            }
        }
        if is_key_pressed(KeyCode::F9) {
            if let Some(nw) = World::load_from(save_path) {
                world = nw;
                let (fx, fy) = (world.factions[0].cx, world.factions[0].cy);
                center_on(&mut cam, fx, fy);
                // 读档换了一个世界：所有指向旧世界的 UI 状态都要清掉，
                // 否则会拿旧世界的选中单位 id 去新世界里找，还会把旧编年史当成新事件弹提示。
                selected = None;
                holding = false;
                dragging = false;
                pan_drag = false;
                last_tile = None;
                detail = None;
                alert = None;
                overlay = None;
                log_scroll = 0;
                seen_seq = world.log_seq;
                victory_seen = world.wonder_owner != 255;
                timeout_seen = world.year() > world.goal_year;
                defeat_seen = world.patron != 255 && world.fallen[world.patron as usize];
                toast.set("读档完成");
            } else {
                toast.set("没有可用的存档（缺失或已损坏）");
            }
        }
        if is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::P) {
            paused = !paused;
        }
        if is_key_pressed(KeyCode::Period) {
            speed = (speed * 2.0).min(4.0);
        }
        if is_key_pressed(KeyCode::Comma) {
            speed = (speed * 0.5).max(1.0);
        }
        let keys = [
            KeyCode::Key1,
            KeyCode::Key2,
            KeyCode::Key3,
            KeyCode::Key4,
            KeyCode::Key5,
            KeyCode::Key6,
            KeyCode::Key7,
            KeyCode::Key8,
        ];
        for (i, k) in keys.iter().enumerate() {
            if is_key_pressed(*k) {
                tool = Tool::ALL[i];
                hand = false;
            }
        }
        if is_key_pressed(KeyCode::Key0) || is_key_pressed(KeyCode::Escape) {
            hand = true;
            if is_key_pressed(KeyCode::Escape) {
                selected = None;
            }
        }

        /* ---------------- 世界坐标 ---------------- */
        let wx = cam.x + fbx / cam.z;
        let wy = cam.y + fby / cam.z;
        let hx = (wx / sim::TILE as f32).floor() as i32;
        let hy = (wy / sim::TILE as f32).floor() as i32;
        let hover = if inside { Some((hx, hy)) } else { None };
        let tx = wx / sim::TILE as f32;
        let ty = wy / sim::TILE as f32;

        /* ---------------- 小地图点击 ---------------- */
        let mm_x = 8.0;
        let mm_y = (SH - 102) as f32;
        let mm_w = 150.0;
        let mm_h = 94.0;
        let on_minimap = fbx >= mm_x && fbx < mm_x + mm_w && fby >= mm_y && fby < mm_y + mm_h;
        if is_mouse_button_pressed(MouseButton::Left) && on_minimap && inside {
            let nwx = (fbx - mm_x) / mm_w * VW as f32 / sim::TILE as f32;
            let nwy = (fby - mm_y) / mm_h * VH as f32 / sim::TILE as f32;
            center_on(&mut cam, nwx, nwy);
        }

        /* ---------------- 鼠标交互 ---------------- */
        let left_down = is_mouse_button_down(MouseButton::Left);
        let pressed = is_mouse_button_pressed(MouseButton::Left);

        let on_detail = if let Some(_) = detail {
            let pw = 250.0;
            let ph = 168.0;
            let dx = ox + dw - pw - 12.0;
            let dy = oy + 12.0;
            mx >= dx && mx <= dx + pw && my >= dy && my <= dy + ph
        } else {
            false
        };
        if pressed && inside && !on_minimap && !on_detail {
            if hand {
                // 手：点中单位就抓起来，点空地就拖地图
                let mut picked: Option<u32> = None;
                let mut best = 0.9f32;
                for u in &world.units {
                    if u.dead {
                        continue;
                    }
                    let d = ((u.x - tx).powi(2) + (u.y - ty).powi(2)).sqrt();
                    if d < best {
                        best = d;
                        picked = Some(u.id);
                    }
                }
                if let Some(id) = picked {
                    tut_done = true;
                    selected = Some(id);
                    holding = true;
                    world.spend_power(0.4);
                } else {
                    selected = None;
                    pan_drag = true;
                    last_mouse = (mx, my);
                }
            } else {
                tut_done = true;
                let r = world.apply(tool, tx, ty, true);
                if r == Outcome::NoPower {
                    toast.set("神力不足");
                } else if r == Outcome::Ignored
                    && matches!(tool, Tool::Human | Tool::Orc | Tool::Elf)
                {
                    toast.set("该族人口已满，先盖房子");
                } else if tool == Tool::Bolt {
                    sfx.boom();
                }
                last_tile = Some((hx, hy));
                dragging = true;
            }
        } else if dragging && left_down && inside && !hand {
            if let Some((lx, ly)) = last_tile {
                if (lx, ly) != (hx, hy) {
                    let (x0, y0) = (lx as f32 + 0.5, ly as f32 + 0.5);
                    let (x1, y1) = (hx as f32 + 0.5, hy as f32 + 0.5);
                    let dist = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();
                    let steps = (dist * 2.0).ceil().max(1.0) as i32;
                    for k in 1..=steps {
                        let t = k as f32 / steps as f32;
                        let r = world.apply(tool, x0 + (x1 - x0) * t, y0 + (y1 - y0) * t, false);
                        if r == Outcome::NoPower {
                            toast.set("神力不足");
                        }
                    }
                    last_tile = Some((hx, hy));
                }
            }
        }

        // 抓着单位拖
        if holding && left_down && inside {
            if let Some(id) = selected {
                if let Some(i) = world.find_unit(id) {
                    let nx = tx.clamp(0.6, sim::W as f32 - 0.6);
                    let ny = ty.clamp(0.6, sim::H as f32 - 0.6);
                    let passable = world.is_passable(nx, ny);
                    if passable {
                        world.units[i].x = nx;
                        world.units[i].y = ny;
                        world.units[i].act = sim::Act::Idle;
                        if (frames % 6) == 0 {
                            world.spark(nx, ny);
                        }
                    }
                } else {
                    selected = None;
                }
            }
        } else if pan_drag && left_down {
            cam.x -= (mx - last_mouse.0) / scale / cam.z;
            cam.y -= (my - last_mouse.1) / scale / cam.z;
            last_mouse = (mx, my);
            clamp_cam(&mut cam);
        }

        if !left_down {
            dragging = false;
            holding = false;
            pan_drag = false;
            last_tile = None;
        }

        /* ============================================================ */
        /*                          绘  制                              */
        /* ============================================================ */
        frame.draw(&mut world, &cam, hover, tool);
        tex.update_from_bytes(SW as u32, SH as u32, &frame.buf);

        clear_background(BG);
        // 世界区域底色用深海色，letterbox 也像海
        draw_rectangle(lay.area.x, lay.area.y, lay.area.w, lay.area.h, Color::new(0.043, 0.086, 0.145, 1.0));
        draw_texture_ex(
            &tex,
            ox,
            oy,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(dw, dh)),
                ..Default::default()
            },
        );
        draw_rectangle_lines(ox - 1.0, oy - 1.0, dw + 2.0, dh + 2.0, 1.0, EDGE);

        /* 大陆名字 */
        let name_alpha = (1.7 - cam.z * 0.9).clamp(0.0, 0.5);
        if name_alpha > 0.03 {
            for c in &world.continents {
                if c.area < 300 {
                    continue;
                }
                let px = ox + (c.x * sim::TILE as f32 - cam.x) * cam.z * scale;
                let py = oy + (c.y * sim::TILE as f32 - cam.y) * cam.z * scale;
                if px < ox || px > ox + dw || py < oy || py > oy + dh {
                    continue;
                }
                let tw = ui.width(&c.name, 22.0);
                if tw > dw - 16.0 {
                    continue;
                }
                // 贴着地图边缘时把名字往里收，避免被面板/边框切掉半个字
                let px = px.clamp(ox + 8.0 + tw * 0.5, ox + dw - 8.0 - tw * 0.5);
                ui.centered(&c.name, px, py, 22.0, Color::new(0.96, 0.92, 0.76, name_alpha));
            }
        }

        /* 聚落名字：放大到能看清村庄时显示 */
        if cam.z >= 0.65 {
            let a = ((cam.z - 0.6) * 1.6).clamp(0.0, 0.85);
            for f in 0..3 {
                let c = sim::FACTION_BODY[f];
                let col = Color::new(
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    a,
                );
                for o in &world.outposts[f] {
                    let px = ox + (o.x * sim::TILE as f32 - cam.x) * cam.z * scale;
                    let py = oy + (o.y * sim::TILE as f32 - cam.y) * cam.z * scale;
                    if px < ox + 20.0 || px > ox + dw - 20.0 || py < oy + 10.0 || py > oy + dh {
                        continue;
                    }
                    ui.centered(&o.name, px, py - 10.0, 10.0, col);
                }
            }
        }

        /* 悬停卡片 */
        if let Some((hx, hy)) = hover {
            let fx = hx as f32 + 0.5;
            let fy = hy as f32 + 0.5;
            let mut best: Option<(f32, usize)> = None;
            for (i, u) in world.units.iter().enumerate() {
                if u.dead {
                    continue;
                }
                let d = (u.x - fx).powi(2) + (u.y - fy).powi(2);
                if d < 1.1 && best.map(|(bd, _)| d < bd).unwrap_or(true) {
                    best = Some((d, i));
                }
            }
            let mut title = String::new();
            let mut sub = String::new();
            let mut bar: Option<f32> = None;
            if let Some((_, i)) = best {
                let u = &world.units[i];
                if u.hero {
                    title = format!("{} · {}", world.hero_title(u), u.level);
                } else {
                    title = format!("{} · {}  Lv{}", u.job.name(), u.kind.name(), u.level);
                }
                sub = format!("{}  击杀 {}", sim::FACTION_CN[u.f as usize], u.kills);
                bar = Some((u.hp / u.maxhp).clamp(0.0, 1.0));
            } else {
                for b in world.buildings.iter() {
                    if (b.x - fx).powi(2) + (b.y - fy).powi(2) < 2.6 {
                        if b.build < 1.0 {
                            title = format!("{} 施工中", b.kind.name());
                            sub = format!("{:.0}%", b.build * 100.0);
                        } else {
                            title = format!("{}{}", sim::FACTION_CN[b.f as usize], b.kind.name());
                            sub = "建筑".to_string();
                        }
                        bar = Some((b.hp / 120.0).clamp(0.0, 1.0));
                        break;
                    }
                }
            }
            if !title.is_empty() {
                let bw = (ui.width(&title, 12.0).max(ui.width(&sub, 10.0)) + 20.0).max(96.0);
                let bh = 56.0;
                let bx = (mx + 18.0).min(sw - bw - 6.0);
                let by = (my + 14.0).min(sh - bh - 6.0);
                draw_rectangle(bx, by, bw, bh, Color::new(0.04, 0.04, 0.06, 0.96));
                draw_rectangle_lines(bx, by, bw, bh, 1.0, EDGE);
                ui.draw(&title, bx + 10.0, by + 5.0, 12.0, TEXT);
                ui.draw(&sub, bx + 10.0, by + 20.0, 10.0, DIM);
                if let Some(v) = bar {
                    draw_rectangle(bx + 10.0, by + 34.0, bw - 20.0, 4.0, Color::new(0.16, 0.16, 0.2, 1.0));
                    draw_rectangle(bx + 10.0, by + 34.0, (bw - 20.0) * v, 4.0, Color::new(0.62, 0.82, 0.52, 1.0));
                }
                if let Some((_, i)) = best {
                    let mo = (world.units[i].morale / 100.0).clamp(0.0, 1.0);
                    draw_rectangle(bx + 10.0, by + 42.0, bw - 20.0, 4.0, Color::new(0.16, 0.16, 0.2, 1.0));
                    draw_rectangle(bx + 10.0, by + 42.0, (bw - 20.0) * mo, 4.0, Color::new(0.55, 0.68, 0.95, 1.0));
                }
            }
        }

        let by = lay.dock.y;
        /* 选中的单位：高亮框 + 固定卡片 */
        if let Some(id) = selected {
            match world.find_unit(id) {
                Some(i) => {
                    let u = world.units[i];
                    let px = ox + (u.x * sim::TILE as f32 - cam.x) * cam.z * scale;
                    let py = oy + (u.y * sim::TILE as f32 - cam.y) * cam.z * scale;
                    let rr = (9.0 * cam.z * scale).max(9.0);
                    let c = Color::new(0.55, 0.85, 0.95, 0.95);
                    draw_rectangle_lines(px - rr, py - rr, rr * 2.0, rr * 2.0, 1.0, c);
                    let bw2 = 196.0;
                    let bh2 = 84.0;
                    let bx2 = ox + 10.0;
                    let by2 = by - bh2 - 10.0;
                    draw_rectangle(bx2, by2, bw2, bh2, Color::new(0.04, 0.04, 0.06, 0.95));
                    draw_rectangle_lines(bx2, by2, bw2, bh2, 1.0, Color::new(0.22, 0.34, 0.40, 1.0));
                    let title = if u.hero {
                        format!("{} · Lv{}", world.hero_title(&u), u.level)
                    } else {
                        format!("{} · {}  Lv{}", u.job.name(), u.kind.name(), u.level)
                    };
                    ui.draw(&title, bx2 + 10.0, by2 + 7.0, 12.0, TEXT);
                    ui.draw(
                        &format!("{}  击杀 {}  经验 {:.0}", sim::FACTION_CN[u.f as usize], u.kills, u.xp),
                        bx2 + 10.0,
                        by2 + 23.0,
                        10.0,
                        DIM,
                    );
                    let v = (u.hp / u.maxhp).clamp(0.0, 1.0);
                    draw_rectangle(bx2 + 10.0, by2 + 38.0, bw2 - 20.0, 5.0, Color::new(0.14, 0.14, 0.18, 1.0));
                    draw_rectangle(
                        bx2 + 10.0,
                        by2 + 38.0,
                        (bw2 - 20.0) * v,
                        5.0,
                        Color::new(0.62, 0.82, 0.52, 1.0),
                    );
                    let mo = (u.morale / 100.0).clamp(0.0, 1.0);
                    draw_rectangle(bx2 + 10.0, by2 + 46.0, bw2 - 20.0, 4.0, Color::new(0.14, 0.14, 0.18, 1.0));
                    draw_rectangle(bx2 + 10.0, by2 + 46.0, (bw2 - 20.0) * mo, 4.0, Color::new(0.55, 0.68, 0.95, 1.0));
                    ui.draw("拖拽移动 · Esc 取消", bx2 + 10.0, by2 + 56.0, 9.0, Color::new(0.40, 0.44, 0.50, 1.0));
                }
                None => selected = None,
            }
        }

        /* ======================= 顶栏 ======================= */
        draw_rectangle(0.0, 0.0, sw, TOP_H, CHROME);
        draw_rectangle(0.0, TOP_H - 1.0, sw, 1.0, EDGE);

        ui.mid("像素创世", M, TOP_H * 0.5, 16.0, GOLD);
        let mut left = M + ui.width("像素创世", 16.0) + 12.0;
        draw_rectangle(left, TOP_H * 0.5 - 8.0, 1.0, 16.0, EDGE);
        left += 12.0;

        let season = world.season().name();
        let date = format!("第{}年 · {}", world.year(), season);
        ui.mid(&date, left, TOP_H * 0.5, 12.0, DIM);
        left += ui.width(&date, 12.0) + 14.0;

        let speed_label = if paused {
            "已暂停".to_string()
        } else if speed > 1.0 {
            format!("{}×", speed as i32)
        } else {
            "1×".to_string()
        };
        // 速度牌做成可点的：只有键盘能暂停/加速时，鼠标用户找不到入口
        let speed_w = ui.width(&speed_label, 11.0);
        let srect = Rect::new(left - 6.0, TOP_H * 0.5 - 9.0, speed_w + 12.0, 18.0);
        let speed_hov = srect.contains(vec2(mx, my));
        draw_rectangle(
            srect.x,
            srect.y,
            srect.w,
            srect.h,
            if speed_hov { Color::new(0.15, 0.15, 0.20, 1.0) } else { Color::new(0.09, 0.09, 0.13, 1.0) },
        );
        draw_rectangle_lines(
            srect.x,
            srect.y,
            srect.w,
            srect.h,
            1.0,
            if paused { BAD } else if speed_hov { GOLD } else { EDGE },
        );
        ui.mid(&speed_label, left, TOP_H * 0.5, 11.0, if paused { BAD } else { DIM });
        if speed_hov && is_mouse_button_pressed(MouseButton::Left) {
            paused = !paused;
            sfx.click();
        }
        left += speed_w + 18.0;
        if world.patron != 255 {
            let p = world.patron as usize;
            let label = format!("主保 {}", sim::FACTION_CN[p]);
            ui.mid(&label, left, TOP_H * 0.5, 10.0, GOLD);
            left += ui.width(&label, 10.0) + 16.0;
        }
        ui.mid(
            "空格暂停 · Tab 编年史",
            left,
            TOP_H * 0.5,
            10.0,
            Color::new(0.34, 0.34, 0.42, 1.0),
        );

        /* 三个阵营，右对齐 */
        let mut cx = sw - M;
        for f in (0..3).rev() {
            let dead = world.fallen[f];
            let label = if dead {
                format!("{} 灭亡", sim::FACTION_CN[f])
            } else {
                format!("{} {}", sim::FACTION_CN[f], world.counts[f])
            };
            let w = ui.width(&label, 12.0);
            let x = cx - w;
            let c = sim::FACTION_BODY[f];
            let col = Color::new(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0);
            draw_rectangle(x - 10.0, TOP_H * 0.5 - 11.0, 6.0, 6.0, col);
            ui.mid(&label, x, TOP_H * 0.5 - 4.0, 12.0, if dead { Color::new(0.55, 0.30, 0.30, 1.0) } else { TEXT });
            let faith = world.factions[f].faith / 100.0;
            draw_rectangle(x, TOP_H * 0.5 + 5.0, w, 3.0, Color::new(0.17, 0.17, 0.22, 1.0));
            draw_rectangle(x, TOP_H * 0.5 + 5.0, w * faith, 3.0, GOLD);
            cx = x - 26.0;
        }

        /* ======================= 神力条 ======================= */
        draw_rectangle(0.0, TOP_H, sw, STRIP_H, Color::new(0.055, 0.055, 0.078, 1.0));
        let pct = (world.power / sim::POWER_MAX).clamp(0.0, 1.0);
        let plabel = format!("神力 {:.0}", world.power);
        ui.mid(&plabel, M, TOP_H + STRIP_H * 0.5, 10.0, Color::new(0.78, 0.68, 0.42, 1.0));
        let bx0 = M + ui.width(&plabel, 10.0) + 10.0;
        let bw = (sw - bx0 - M).max(40.0);
        draw_rectangle(bx0, TOP_H + 6.0, bw, 6.0, Color::new(0.12, 0.12, 0.16, 1.0));
        draw_rectangle(bx0, TOP_H + 6.0, bw * pct, 6.0, GOLD);

        /* ======================= 底栏 ======================= */
        let by = lay.dock.y;
        draw_rectangle(0.0, by, sw, BOT_H, CHROME);
        draw_rectangle(0.0, by, sw, 1.0, EDGE);

        let btn_h = 36.0;
        let btn_y = by + 11.0;
        let gap = 4.0;
        let slots = 10.0;
        let bw = ((sw - M * 2.0 - gap * (slots - 1.0)) / slots).max(20.0);
        let mut bx = M;
        let mut hovered_tool: Option<Tool> = None;

        // 手：选中 / 拖动
        {
            let r = Rect::new(bx, btn_y, bw, btn_h);
            let hovered = r.contains(vec2(mx, my));
            let bg = if hand {
                Color::new(0.075, 0.125, 0.170, 1.0)
            } else if hovered {
                Color::new(0.12, 0.12, 0.16, 1.0)
            } else {
                Color::new(0.085, 0.085, 0.115, 1.0)
            };
            draw_rectangle(r.x, r.y, r.w, r.h, bg);
            draw_rectangle_lines(
                r.x + 0.5,
                r.y + 0.5,
                r.w - 1.0,
                r.h - 1.0,
                1.0,
                if hand { Color::new(0.42, 0.72, 0.86, 1.0) } else { EDGE },
            );
            ui.centered(
                "手",
                r.x + r.w * 0.5,
                r.y + 14.0,
                12.0,
                if hand { Color::new(0.62, 0.86, 0.96, 1.0) } else { TEXT },
            );
            ui.centered("选中", r.x + r.w * 0.5, r.y + 27.0, 9.0, Color::new(0.42, 0.52, 0.58, 1.0));
            if hovered && is_mouse_button_pressed(MouseButton::Left) {
                hand = true;
            }
            bx += bw + gap;
        }

        for t in Tool::ALL.iter() {
            let r = Rect::new(bx, btn_y, bw, btn_h);
            let active = !hand && *t == tool;
            let hovered = r.contains(vec2(mx, my));
            // 神力不够时按钮整块压暗：以前只有点下去才弹"神力不足"，看不出为什么放不出来
            let afford = world.power >= tool_price(*t);
            let bg = if active {
                Color::new(0.19, 0.16, 0.08, 1.0)
            } else if hovered {
                Color::new(0.12, 0.12, 0.16, 1.0)
            } else {
                Color::new(0.085, 0.085, 0.115, 1.0)
            };
            draw_rectangle(r.x, r.y, r.w, r.h, bg);
            draw_rectangle_lines(
                r.x + 0.5,
                r.y + 0.5,
                r.w - 1.0,
                r.h - 1.0,
                1.0,
                if active {
                    GOLD
                } else if !afford {
                    Color::new(0.11, 0.11, 0.14, 1.0)
                } else {
                    EDGE
                },
            );
            ui.centered(
                tool_name(*t),
                r.x + r.w * 0.5,
                r.y + 14.0,
                12.0,
                if active {
                    GOLD
                } else if afford {
                    TEXT
                } else {
                    Color::new(0.40, 0.40, 0.46, 1.0)
                },
            );
            ui.centered(
                tool_cost(*t),
                r.x + r.w * 0.5,
                r.y + 27.0,
                9.0,
                if afford {
                    Color::new(0.52, 0.46, 0.30, 1.0)
                } else {
                    Color::new(0.46, 0.24, 0.24, 1.0)
                },
            );
            if hovered {
                hovered_tool = Some(*t);
            }
            if hovered && is_mouse_button_pressed(MouseButton::Left) {
                tool = *t;
                hand = false;
                sfx.click();
                if !afford {
                    toast.set("神力不足，先等它回复或祝福信徒");
                }
            }
            bx += bw + gap;
        }

        // 重铸：先武装一次，再点一次才真的重开——误点一下就丢掉整局是不可接受的
        let rr = Rect::new(bx, btn_y, bw, btn_h);
        let rh = rr.contains(vec2(mx, my));
        let armed = reforge_arm > 0.0;
        draw_rectangle(
            rr.x,
            rr.y,
            rr.w,
            rr.h,
            if armed {
                Color::new(0.34, 0.10, 0.12, 1.0)
            } else if rh {
                Color::new(0.16, 0.09, 0.10, 1.0)
            } else {
                Color::new(0.10, 0.06, 0.07, 1.0)
            },
        );
        draw_rectangle_lines(
            rr.x + 0.5,
            rr.y + 0.5,
            rr.w - 1.0,
            rr.h - 1.0,
            1.0,
            if armed { BAD } else { Color::new(0.32, 0.16, 0.19, 1.0) },
        );
        ui.centered(
            if armed { "确认重铸?" } else { "重铸" },
            rr.x + rr.w * 0.5,
            rr.y + 14.0,
            11.0,
            if armed { Color::new(1.0, 0.80, 0.80, 1.0) } else { Color::new(0.90, 0.62, 0.62, 1.0) },
        );
        ui.centered(
            if armed { format!("{reforge_arm:.0} 秒") } else { "新世界".to_string() }.as_str(),
            rr.x + rr.w * 0.5,
            rr.y + 27.0,
            9.0,
            Color::new(0.52, 0.36, 0.38, 1.0),
        );
        if rh && is_mouse_button_pressed(MouseButton::Left) {
            if armed {
                reforge_arm = 0.0;
                world = World::new(seed_from_clock());
                let (fx, fy) = (world.factions[0].cx, world.factions[0].cy);
                center_on(&mut cam, fx, fy);
                // 换世界后同样要清掉所有指向旧世界的界面状态
                selected = None;
                holding = false;
                dragging = false;
                pan_drag = false;
                last_tile = None;
                detail = None;
                alert = None;
                overlay = None;
                log_scroll = 0;
                seen_seq = world.log_seq;
                victory_seen = false;
                timeout_seen = false;
                defeat_seen = false;
                autosave_t = 60.0;
                toast.set("世界重铸");
                sfx.chime();
            } else {
                reforge_arm = 4.0;
                toast.set("再点一次「重铸」确认，当前世界会被丢弃");
            }
        }

        /* 工具说明（悬停时浮在底栏上方） */
        let desc = if let Some(t) = hovered_tool {
            format!("{}  {}  ·  {}", tool_name(t), tool_cost(t), tool_desc(t))
        } else if hand {
            "手：点选单位，拖拽移动；拖空地平移视角；0 键回来".to_string()
        } else {
            format!("{}  ·  {}", tool_name(tool), tool_desc(tool))
        };
        let dwid = ui.width(&desc, 10.0);
        let dx = (sw - dwid) * 0.5;
        draw_rectangle(dx - 10.0, by - 22.0, dwid + 20.0, 18.0, Color::new(0.04, 0.04, 0.06, 0.92));
        draw_rectangle_lines(dx - 10.0, by - 22.0, dwid + 20.0, 18.0, 1.0, EDGE);
        ui.mid(&desc, dx, by - 13.0, 10.0, Color::new(0.72, 0.72, 0.80, 1.0));

        /* ======================= 侧栏 ======================= */
        if show_panel {
            let px = sw - PANEL_W;
            let py = TOP_H + STRIP_H;
            let ph = by - py;
            draw_rectangle(px, py, PANEL_W, ph, Color::new(0.055, 0.055, 0.076, 1.0));
            draw_rectangle(px, py, 1.0, ph, EDGE);

            ui.draw("编年史", px + 12.0, py + 8.0, 12.0, GOLD);
            let done = world.goals.iter().filter(|g| g.done).count();
            ui.right(&format!("计划 {}/{}", done, world.goals.len()), px + PANEL_W - 12.0, py + 14.0, 9.0, DIM);
            let goal_text = match world.goals.iter().find(|g| !g.done) {
                Some(g) => g.text.clone(),
                None => "全部计划已达成".to_string(),
            };
            let goal_lines = ui.wrap(&goal_text, 9.0, PANEL_W - 26.0, 1);
            if let Some(line) = goal_lines.first() {
                ui.draw(line, px + 12.0, py + 24.0, 9.0, Color::new(0.62, 0.58, 0.42, 1.0));
            }
            draw_rectangle(px + 12.0, py + 38.0, PANEL_W - 24.0, 1.0, EDGE);

            let list_top = py + 44.0;
            let graph_h = 84.0;
            let list_bottom = py + ph - graph_h - 30.0;
            let text_w = PANEL_W - 26.0;
            let line_h = 13.0;
            // 折行结果缓存：折行要逐字符 measure_text，160 条每帧重算在侧栏开着时
            // 是白烧 CPU。只在编年史内容、滚动位置或栏宽变化时重算。
            if log_cache.0 != world.log_seq || log_cache.1 != log_scroll || (log_cache.2 - text_w).abs() > 0.5 {
                log_cache.0 = world.log_seq;
                log_cache.1 = log_scroll;
                log_cache.2 = text_w;
                log_cache.3.clear();
                for e in world.log.iter().rev().skip(log_scroll) {
                    let text = format!("{}年 {}", e.year, e.text);
                    let lines = ui.wrap(&text, 10.0, text_w, 2);
                    log_cache.3.push((lines, e.tone));
                }
            }
            let mut ly = list_top;
            for (lines, tone) in &log_cache.3 {
                let c = match tone {
                    1 => GOOD,
                    2 => BAD,
                    _ => TEXT,
                };
                let h = lines.len() as f32 * line_h + 2.0;
                if ly + h > list_bottom {
                    break;
                }
                for (i, line) in lines.iter().enumerate() {
                    ui.draw(line, px + 12.0, ly + i as f32 * line_h, 10.0, c);
                }
                ly += h;
            }
            if log_scroll > 0 {
                ui.draw(
                    &format!("更早 {log_scroll} 条 · 滚轮下翻"),
                    px + 12.0,
                    list_bottom + 1.0,
                    8.0,
                    DIM,
                );
            } else if world.log.len() > 8 {
                ui.draw("滚轮翻看更早", px + 12.0, list_bottom + 1.0, 8.0, DIM);
            }

            /* 人口曲线 */
            let gy = py + ph - graph_h - 16.0;
            draw_rectangle(px + 12.0, gy, PANEL_W - 24.0, 1.0, EDGE);
            ui.draw("人口", px + 12.0, gy + 6.0, 10.0, DIM);
            let gw = PANEL_W - 24.0;
            let gtop = gy + 24.0;
            let gh = 44.0;
            if world.history.len() > 2 {
                let peak = world
                    .history
                    .iter()
                    .flat_map(|h| h.iter().copied())
                    .max()
                    .unwrap_or(0) as f32;
                // 曲线跟着实际人口缩放，人口上限降到 120 后旧版 220 的固定轴会把线压扁
                let gmax = ((peak.max(80.0) / 20.0).ceil() * 20.0).max(120.0);
                ui.right(
                    &format!("{}", gmax as i32),
                    px + PANEL_W - 12.0,
                    gy + 6.0,
                    8.0,
                    DIM,
                );
                draw_rectangle(
                    px + 12.0,
                    gtop + gh * 0.5,
                    gw,
                    1.0,
                    Color::new(0.12, 0.12, 0.16, 1.0),
                );
                let n = world.history.len();
                for f in 0..3 {
                    let c = sim::FACTION_BODY[f];
                    let col = Color::new(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0);
                    let mut prev: Option<(f32, f32)> = None;
                    for (i, h) in world.history.iter().enumerate() {
                        let v = h[f] as f32;
                        let x = px + 12.0 + (i as f32 / (n - 1) as f32) * gw;
                        let y = gtop + gh - (v / gmax).clamp(0.0, 1.0) * gh;
                        if let Some((px0, py0)) = prev {
                            let steps = ((x - px0).abs().max(1.0)) as i32;
                            for s in 0..steps {
                                let t = s as f32 / steps as f32;
                                draw_rectangle(px0 + (x - px0) * t, py0 + (y - py0) * t, 1.0, 1.0, col);
                            }
                        }
                        prev = Some((x, y));
                    }
                }
            }
        }

        /* 阵营详情 */
        if let Some(f) = detail {
            let pw = 250.0;
            let ph = 168.0;
            let dx = ox + dw - pw - 12.0;
            let dy = oy + 12.0;
            draw_rectangle(dx, dy, pw, ph, Color::new(0.05, 0.05, 0.075, 0.96));
            draw_rectangle_lines(dx, dy, pw, ph, 1.0, Color::new(0.24, 0.24, 0.32, 1.0));
            let c = sim::FACTION_BODY[f];
            let col = Color::new(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0);
            draw_rectangle(dx + 12.0, dy + 12.0, 8.0, 8.0, col);
            ui.draw(
                &format!(
                    "{}  人口 {} · 聚落 {} · {}",
                    sim::FACTION_CN[f],
                    world.counts[f],
                    world.outposts[f].len(),
                    match world.era[f] {
                        3 => "王国",
                        2 => "城邦",
                        _ => "氏族",
                    }
                ),
                dx + 26.0,
                dy + 8.0,
                13.0,
                TEXT,
            );
            let leader = world
                .units
                .iter()
                .find(|u| !u.dead && u.f as usize == f && u.job == sim::Job::Leader);
            let lname = match leader {
                Some(u) => format!("{} Lv{}", world.hero_title(u), u.level),
                None => "无首领".to_string(),
            };
            let doc = match world.doctrine[f] {
                1 => "农耕",
                2 => "军事",
                3 => "信仰",
                _ => "未定",
            };
            ui.draw(
                &format!("首领 {}  ·  {}  ·  科技 {}", lname, doc, world.tech[f].count_ones()),
                dx + 12.0,
                dy + 30.0,
                10.0,
                DIM,
            );
            let st = &world.stats[f];
            ui.draw(
                &format!(
                    "战士 {}   工匠 {}   农夫 {}   斥候 {}",
                    st.army, st.builders, st.farmers, st.scouts
                ),
                dx + 12.0,
                dy + 48.0,
                10.0,
                DIM,
            );
            let fa = &world.factions[f];
            ui.draw(
                &format!(
                    "信仰 {:.0}   粮 {:.0}   木 {:.0}   石 {:.0}",
                    fa.faith, fa.food, fa.wood, fa.stone
                ),
                dx + 12.0,
                dy + 66.0,
                10.0,
                DIM,
            );
            // 关系
            let mut yy = dy + 86.0;
            for g in 0..3 {
                if g == f {
                    continue;
                }
                let r = world.factions[f].rel[g].clamp(-100.0, 100.0);
                ui.draw(&format!("对{}", sim::FACTION_CN[g]), dx + 12.0, yy - 4.0, 9.0, DIM);
                let barx = dx + 70.0;
                let barw = pw - 90.0;
                draw_rectangle(barx, yy - 1.0, barw, 5.0, Color::new(0.14, 0.14, 0.18, 1.0));
                let mid = barx + barw * 0.5;
                draw_rectangle(mid, yy - 1.0, 1.0, 5.0, Color::new(0.3, 0.3, 0.36, 1.0));
                if r >= 0.0 {
                    draw_rectangle(mid, yy - 1.0, barw * 0.5 * (r / 100.0), 5.0, GOOD);
                } else {
                    draw_rectangle(mid + barw * 0.5 * (r / 100.0), yy - 1.0, -barw * 0.5 * (r / 100.0), 5.0, BAD);
                }
                yy += 16.0;
            }
            let at_war = world.war_target[f].is_some();
            let war = match world.war_target[f] {
                Some(_) => format!("出征中 {:.0} 秒", world.war_t[f]),
                None => "没有战事".to_string(),
            };
            ui.draw(&format!("状态  {}", war), dx + 12.0, yy, 10.0, if world.war_target[f].is_some() { BAD } else { DIM });
            let done = world.goals.iter().filter(|g| g.done).count();
            ui.draw(
                &format!("计划  {}/{}", done, world.goals.len()),
                dx + 12.0,
                yy + 18.0,
                10.0,
                DIM,
            );
            if at_war {
                let br = Rect::new(dx + 12.0, dy + ph - 26.0, 96.0, 18.0);
                let hov = br.contains(vec2(mx, my));
                draw_rectangle(br.x, br.y, br.w, br.h, if hov { Color::new(0.24, 0.16, 0.10, 1.0) } else { Color::new(0.14, 0.11, 0.09, 1.0) });
                draw_rectangle_lines(br.x, br.y, br.w, br.h, 1.0, if world.power >= 25.0 { GOLD } else { Color::new(0.3, 0.26, 0.2, 1.0) });
                ui.centered("调停 · 25 神力", br.x + br.w * 0.5, br.y + br.h * 0.5, 9.0, if world.power >= 25.0 { GOLD } else { DIM });
                if hov && is_mouse_button_pressed(MouseButton::Left) {
                    if world.mediate(f) {
                        sfx.chime();
                        toast.set("神谕已传达");
                    } else {
                        toast.set("神力不足");
                    }
                }
            }
            if world.fallen[f] {
                ui.draw("这个文明已经灭亡", dx + 12.0, dy + ph - 44.0, 10.0, BAD);
            }
            ui.draw("右键关闭", dx + pw - 52.0, dy + ph - 14.0, 9.0, Color::new(0.35, 0.35, 0.42, 1.0));
        }

        /* 提示气泡 */
        if toast.t > 0.0 {
            let w = ui.width(&toast.msg, 13.0);
            let cx = ox + dw * 0.5;
            let ty0 = oy + 16.0;
            draw_rectangle(cx - w * 0.5 - 12.0, ty0 - 6.0, w + 24.0, 26.0, Color::new(0.16, 0.09, 0.09, 0.94));
            draw_rectangle_lines(cx - w * 0.5 - 12.0, ty0 - 6.0, w + 24.0, 26.0, 1.0, Color::new(0.55, 0.24, 0.28, 1.0));
            ui.centered(&toast.msg, cx, ty0 + 7.0, 13.0, Color::new(1.0, 0.72, 0.72, 1.0));
        }

        let stats_line = format!(
            "\n\n人口 {}/{}/{}   ·   交战 {}   ·   阵亡 {}",
            world.counts[0], world.counts[1], world.counts[2], world.fights, world.deaths
        );
        if world.patron != 255 && world.fallen[world.patron as usize] && !defeat_seen {
            defeat_seen = true;
            let p = world.patron as usize;
            overlay = Some(format!(
                "★ 信仰断绝 ★\n你庇护的 {} 已经灭亡。\n众神沉默，世界继续转动。{stats_line}\n\n按 Enter 继续旁观",
                sim::FACTION_CN[p]
            ));
        } else if world.wonder_owner != 255 && !victory_seen {
            victory_seen = true;
            sfx.chime();
            let f = world.wonder_owner as usize;
            let body = if world.patron != 255 {
                let p = world.patron as usize;
                if p == f {
                    format!(
                        "★ 奇观落成 ★\n你的主保文明 {} 在 第{}年 建成了奇迹，\n世界从此归于你的信仰。\n\n按 Enter 继续旁观",
                        sim::FACTION_CN[f],
                        world.year()
                    )
                } else {
                    format!(
                        "★ 奇观落成 ★\n你的主保 {} 没能走到最后。\n{} 在 第{}年 抢先建成奇迹。\n\n按 Enter 继续旁观",
                        sim::FACTION_CN[p],
                        sim::FACTION_CN[f],
                        world.year()
                    )
                }
            } else {
                format!(
                    "★ 奇观落成 ★\n{} 在 第{}年 建成了奇迹，\n世界从此属于他们。\n\n按 Enter 继续旁观",
                    sim::FACTION_CN[f],
                    world.year()
                )
            };
            overlay = Some(format!("{body}{stats_line}"));
        } else if !timeout_seen && world.year() > world.goal_year && world.wonder_owner == 255 {
            timeout_seen = true;
            overlay = Some(format!(
                "时间到\n第{}年过去了，没有任何文明建成奇观。{stats_line}\n\n按 Enter 继续旁观",
                world.goal_year
            ));
        }
        if overlay.is_some() && (is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::KpEnter)) {
            overlay = None;
        }

        // 出征军团的血条
        for f in 0..3 {
            if world.war_t[f] <= 0.0 || world.army_size[f] < 4 || cam.z < 0.8 {
                continue;
            }
            let (ax, ay) = world.army_pos[f];
            let sx = ox + (ax * sim::TILE as f32 - cam.x) * cam.z * scale;
            let sy = oy + (ay * sim::TILE as f32 - cam.y) * cam.z * scale - 26.0;
            if sx < ox || sx > ox + dw || sy < oy || sy > oy + dh {
                continue;
            }
            let c = sim::FACTION_BODY[f];
            let col = Color::new(c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, 1.0);
            let bw = 46.0;
            draw_rectangle(sx - bw * 0.5, sy, bw, 5.0, Color::new(0.05, 0.05, 0.07, 0.85));
            draw_rectangle(sx - bw * 0.5, sy, bw * world.army_hp[f].clamp(0.0, 1.0), 5.0, col);
            draw_rectangle_lines(sx - bw * 0.5 - 1.0, sy - 1.0, bw + 2.0, 7.0, 1.0, Color::new(0.1, 0.1, 0.12, 0.9));
            let label = format!("{}军", sim::FACTION_CN[f]);
            ui.centered(&label, sx, sy - 6.0, 9.0, col);
        }

        // 神力反噬：画面四周泛红
        if world.backlash > 0.0 {
            let a = (world.backlash / 22.0).clamp(0.0, 0.7);
            let c = Color::new(0.85, 0.18, 0.15, a);
            draw_rectangle_lines(ox - 2.0, oy - 2.0, dw + 4.0, dh + 4.0, 5.0, c);
        }

        // 首次进入的引导
        if !tut_done && alert.is_none() && detail.is_none() {
            let tip = if tut_t < 5.0 {
                "按住左键拖动地图 · 滚轮缩放 · 右键也能拖"
            } else if tut_t < 10.0 {
                "底栏第一个「手」：点单位可以选中，按住拖就能挪走它"
            } else {
                "按 1-8 换神力，左键落在世界上；空格暂停"
            };
            let w = ui.width(tip, 11.0) + 26.0;
            let x = ox + dw * 0.5 - w * 0.5;
            let y = oy + 8.0;
            draw_rectangle(x, y, w, 22.0, Color::new(0.04, 0.04, 0.06, 0.88));
            draw_rectangle_lines(x, y, w, 22.0, 1.0, Color::new(0.30, 0.30, 0.40, 1.0));
            ui.centered(tip, ox + dw * 0.5, y + 11.0, 11.0, Color::new(0.85, 0.85, 0.92, 1.0));
        }

        if let Some((text, t, tone)) = &alert {
            let a = (t * 2.0).clamp(0.0, 1.0);
            let col = if *tone == 2 { BAD } else { GOOD };
            let w = ui.width(text, 11.0) + 24.0;
            let x = ox + dw * 0.5 - w * 0.5;
            let y = oy + 8.0;
            draw_rectangle(x, y, w, 22.0, Color::new(0.05, 0.05, 0.07, 0.92 * a));
            draw_rectangle_lines(x, y, w, 22.0, 1.0, Color::new(col.r, col.g, col.b, a));
            ui.centered(text, ox + dw * 0.5, y + 11.0, 11.0, Color::new(col.r, col.g, col.b, a));
        }

        if let Some(text) = &overlay {
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.02, 0.03, 0.72));
            let bw = (sw * 0.6).min(420.0);
            let lines: Vec<&str> = text.lines().collect();
            let bh = 40.0 + lines.len() as f32 * 20.0;
            let bx = (sw - bw) * 0.5;
            let by = (sh - bh) * 0.5;
            draw_rectangle(bx, by, bw, bh, Color::new(0.06, 0.06, 0.08, 0.98));
            draw_rectangle_lines(bx, by, bw, bh, 1.0, GOLD);
            for (i, line) in lines.iter().enumerate() {
                let c = if i == 0 { GOLD } else { TEXT };
                ui.centered(line, sw * 0.5, by + 22.0 + i as f32 * 20.0, if i == 0 { 16.0 } else { 12.0 }, c);
            }
        }

        frames += 1;
        if let Some((path, after)) = &shot {
            if world.age >= *after && frames >= 5 {
                get_screen_data().export_png(path);
                println!("screenshot -> {path}  fps={}", get_fps());
                std::process::exit(0);
            }
        }

        next_frame().await;
    }
}

