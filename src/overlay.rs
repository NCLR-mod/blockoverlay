//! 选中方块的描边 / 覆盖：每 tick 记住准星指着的方块，`submit_custom_geometry`
//! 里用世界空间线段和四边形画出来（原版模组是直接改 RenderGlobal 的绘制）。
//!
//! 形状按方块 id + 方块状态属性算：台阶、楼梯、地毯、雪层、耕地这些和原版
//! `BlockOverlay` 的 `StairsUtils` 一个意思，其它一律按整方块。

use std::sync::Mutex;

use mod_api::{
    BlockPos, ClientHost, CrosshairTarget, SubmitCustomGeometryEvent, WorldDepth, WorldLine,
    WorldQuad,
};

use crate::menu_data::MOD_ID;

#[derive(Clone)]
struct Target {
    pos: BlockPos,
    boxes: Vec<[f64; 6]>,
}

static TARGET: Mutex<Option<Target>> = Mutex::new(None);

/// 读设置（每帧读一次，值不多）。
struct Cfg {
    mode: u32,
    color_mode: u32,
    color1: u32,
    color2: u32,
    opacity: f32,
    thickness: f32,
    depthless: bool,
    hide_plants: bool,
    barriers: bool,
    shape: bool,
}

fn cfg(host: &dyn ClientHost) -> Cfg {
    Cfg {
        mode: host.setting_choice("mode").unwrap_or(2).min(3),
        color_mode: host.setting_choice("colormode").unwrap_or(0).min(3),
        color1: host.setting_color("color1").unwrap_or(0xFFFFFF),
        color2: host.setting_color("color2").unwrap_or(0x55FFFF),
        opacity: host.setting_f64("opacity").unwrap_or(0.2).clamp(0.0, 1.0) as f32,
        thickness: host.setting_f64("thickness").unwrap_or(2.0).clamp(0.5, 5.0) as f32,
        depthless: host.setting_bool("depthless").unwrap_or(true),
        hide_plants: host.setting_bool("hideplants").unwrap_or(true),
        barriers: host.setting_bool("barriers").unwrap_or(false),
        shape: host.setting_bool("showshape").unwrap_or(true),
    }
}

/// 真正的花草植物：按方块 id 精确匹配，不能用子串判断 ——
/// `grass_block`（草方块）、`bamboo_block`、`azalea_leaves`、`flowering_azalea_leaves`
/// 这些都含有植物词，但都是完整方块，必须照常描边。
const PLANTS: &[&str] = &[
    "short_grass", "tall_grass", "fern", "large_fern",
    "dandelion", "poppy", "blue_orchid", "allium", "azure_bluet", "red_tulip",
    "orange_tulip", "white_tulip", "pink_tulip", "oxeye_daisy", "cornflower",
    "lily_of_the_valley", "wither_rose", "torchflower", "torchflower_crop",
    "closed_eyeblossom", "open_eyeblossom", "pitcher_plant", "pitcher_crop",
    "sunflower", "lilac", "rose_bush", "peony", "pink_petals", "wildflowers",
    "vine", "glow_lichen", "lily_pad", "seagrass", "tall_seagrass", "kelp", "kelp_plant",
    "sugar_cane", "dead_bush", "short_dry_grass", "tall_dry_grass", "bush", "leaf_litter",
    "wheat", "carrots", "potatoes", "beetroots",
    "pumpkin_stem", "attached_pumpkin_stem", "melon_stem", "attached_melon_stem",
    "sweet_berry_bush", "cave_vines", "cave_vines_plant", "twisting_vines", "twisting_vines_plant",
    "weeping_vines", "weeping_vines_plant", "bamboo", "bamboo_sapling", "cocoa",
    "brown_mushroom", "red_mushroom", "crimson_fungus", "warped_fungus",
    "crimson_roots", "warped_roots", "nether_sprouts", "hanging_roots",
    "small_dripleaf", "big_dripleaf", "big_dripleaf_stem", "spore_blossom",
];

fn is_plant(name: &str) -> bool {
    let short = name.strip_prefix("minecraft:").unwrap_or(name);
    PLANTS.contains(&short)
        || short.ends_with("_sapling")
        || short.ends_with("_propagule")
        || short.ends_with("_tulip")
}

fn prop<'a>(props: &'a str, key: &str) -> Option<&'a str> {
    props.split(',').find_map(|kv| {
        let (k, v) = kv.split_once('=')?;
        if k.trim() == key { Some(v.trim()) } else { None }
    })
}

/// 方块状态 → 方块内的若干包围盒（0..1 本地坐标）。
pub fn boxes_for(full_id: &str, by_shape: bool) -> Vec<[f64; 6]> {
    let full = [0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
    if !by_shape {
        return vec![full];
    }
    let (name, props) = match full_id.split_once('[') {
        Some((n, rest)) => (n, rest.trim_end_matches(']')),
        None => (full_id, ""),
    };
    let short = name.strip_prefix("minecraft:").unwrap_or(name);

    if short.ends_with("_slab") {
        return match prop(props, "type") {
            Some("top") => vec![[0.0, 0.5, 0.0, 1.0, 1.0, 1.0]],
            Some("double") => vec![full],
            _ => vec![[0.0, 0.0, 0.0, 1.0, 0.5, 1.0]],
        };
    }
    if short.ends_with("_stairs") {
        let top = prop(props, "half") == Some("top");
        let facing = prop(props, "facing").unwrap_or("north");
        // 底座占一半，台阶（另一半）立在 facing 那一侧。
        let (base, step_y) = if top {
            ([0.0, 0.5, 0.0, 1.0, 1.0, 1.0], [0.0, 0.0])
        } else {
            ([0.0, 0.0, 0.0, 1.0, 0.5, 1.0], [0.5, 0.5])
        };
        let step = match facing {
            "east" => [0.5, step_y[0], 0.0, 1.0, step_y[1], 1.0],
            "west" => [0.0, step_y[0], 0.0, 0.5, step_y[1], 1.0],
            "south" => [0.0, step_y[0], 0.5, 1.0, step_y[1], 1.0],
            _ => [0.0, step_y[0], 0.0, 1.0, step_y[1], 0.5],
        };
        let _ = base;
        let slab = if top {
            [0.0, 0.5, 0.0, 1.0, 1.0, 1.0]
        } else {
            [0.0, 0.0, 0.0, 1.0, 0.5, 1.0]
        };
        return vec![slab, step];
    }
    if short.ends_with("carpet") || short.ends_with("_carpet") {
        return vec![[0.0, 0.0, 0.0, 1.0, 0.0625, 1.0]];
    }
    if short == "snow" {
        let layers = prop(props, "layers").and_then(|v| v.parse::<f64>().ok()).unwrap_or(1.0);
        let h = (layers / 8.0).clamp(0.125, 1.0);
        return vec![[0.0, 0.0, 0.0, 1.0, h, 1.0]];
    }
    if short == "farmland" || short == "dirt_path" || short == "soul_sand" {
        let h = if short == "soul_sand" { 1.0 } else { 0.9375 };
        return vec![[0.0, 0.0, 0.0, 1.0, h, 1.0]];
    }
    if short.ends_with("_pressure_plate") || short.ends_with("_button") {
        return vec![[0.0, 0.0, 0.0, 1.0, 0.0625, 1.0]];
    }
    if short == "lectern" || short == "stonecutter" {
        return vec![[0.0, 0.0, 0.0, 1.0, 0.5625, 1.0]];
    }
    vec![full]
}

/// 每 tick 更新一次准星目标（渲染钩子里不吃世界读，只吃这份缓存）。
pub fn update(host: &mut dyn ClientHost) {
    let mut slot = TARGET.lock().unwrap_or_else(|e| e.into_inner());
    if !host.on(MOD_ID) || !host.setting_bool("enabled").unwrap_or(true) {
        *slot = None;
        return;
    }
    let hide_plants = host.setting_bool("hideplants").unwrap_or(true);
    let barriers = host.setting_bool("barriers").unwrap_or(false);
    let shape = host.setting_bool("showshape").unwrap_or(true);

    let Some(target) = host.crosshair_target() else {
        *slot = None;
        return;
    };
    let CrosshairTarget::Block { pos, state, .. } = target else {
        *slot = None;
        return;
    };
    let Some(id) = host.block_state_string(state) else {
        *slot = None;
        return;
    };
    let short = id.strip_prefix("minecraft:").unwrap_or(&id);
    let short = short.split('[').next().unwrap_or(short);
    if short == "air" || short == "cave_air" || short == "void_air" {
        *slot = None;
        return;
    }
    if short == "barrier" || short == "light" {
        if !barriers {
            *slot = None;
            return;
        }
    }
    if hide_plants && is_plant(short) {
        *slot = None;
        return;
    }
    let boxes = boxes_for(&id, shape);
    *slot = Some(Target { pos, boxes });
}

fn lerp(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |shift: u32| {
        let x = ((a >> shift) & 0xFF) as f32;
        let y = ((b >> shift) & 0xFF) as f32;
        ((x + (y - x) * t) as u32) & 0xFF
    };
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}

fn hsv(h: f32) -> u32 {
    let c = 1.0f32;
    let x = 1.0 - ((h / 60.0) % 2.0 - 1.0).abs();
    let (r, g, b) = match (h as i32) / 60 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let f = |v: f32| (v * 255.0) as u32;
    (f(r) << 16) | (f(g) << 8) | f(b)
}

/// 一处几何的颜色：本地 y（0 底 1 顶）决定渐变，时间决定呼吸和彩虹。
fn color_of(cfg: &Cfg, local_y: f32, now: u64) -> u32 {
    let mut alpha = cfg.opacity;
    let rgb = match cfg.color_mode {
        1 => lerp(cfg.color1, cfg.color2, local_y),
        2 => {
            let phase = (now % 2000) as f32 / 2000.0 * std::f32::consts::TAU;
            alpha *= 0.55 + 0.45 * phase.sin();
            cfg.color1
        }
        3 => hsv(((now % 3000) as f32 / 3000.0 * 360.0 + local_y * 90.0) % 360.0),
        _ => cfg.color1,
    };
    let a = (alpha.clamp(0.0, 1.0) * 255.0) as u32;
    (a << 24) | rgb
}

fn box_edges(b: [f64; 6]) -> [[f64; 6]; 12] {
    let [x0, y0, z0, x1, y1, z1] = b;
    [
        [x0, y0, z0, x1, y0, z0],
        [x1, y0, z0, x1, y0, z1],
        [x1, y0, z1, x0, y0, z1],
        [x0, y0, z1, x0, y0, z0],
        [x0, y1, z0, x1, y1, z0],
        [x1, y1, z0, x1, y1, z1],
        [x1, y1, z1, x0, y1, z1],
        [x0, y1, z1, x0, y1, z0],
        [x0, y0, z0, x0, y1, z0],
        [x1, y0, z0, x1, y1, z0],
        [x1, y0, z1, x1, y1, z1],
        [x0, y0, z1, x0, y1, z1],
    ]
}

fn faces(b: [f64; 6]) -> [[[f64; 3]; 4]; 6] {
    let [x0, y0, z0, x1, y1, z1] = b;
    [
        // 下、上
        [[x0, y0, z0], [x0, y0, z1], [x1, y0, z1], [x1, y0, z0]],
        [[x0, y1, z0], [x1, y1, z0], [x1, y1, z1], [x0, y1, z1]],
        // 北、南
        [[x0, y0, z0], [x1, y0, z0], [x1, y1, z0], [x0, y1, z0]],
        [[x0, y0, z1], [x0, y1, z1], [x1, y1, z1], [x1, y0, z1]],
        // 西、东
        [[x0, y0, z0], [x0, y1, z0], [x0, y1, z1], [x0, y0, z1]],
        [[x1, y0, z0], [x1, y0, z1], [x1, y1, z1], [x1, y1, z0]],
    ]
}

pub fn draw(host: &dyn ClientHost, event: &mut SubmitCustomGeometryEvent<'_>) {
    if !host.on(MOD_ID) {
        return;
    }
    let cfg = cfg(host);
    // 模式 1 是「原版描边」：不取消原版，也不画自己的。
    if cfg.mode == 1 || cfg.mode == 0 {
        return;
    }
    let Some(target) = (match TARGET.lock() {
        Ok(g) => g.clone(),
        Err(e) => e.into_inner().clone(),
    }) else {
        return;
    };
    let depth = if cfg.depthless {
        WorldDepth::ThroughWalls
    } else {
        WorldDepth::Tested
    };
    let now = host.millis();
    let ox = target.pos.x as f64;
    let oy = target.pos.y as f64;
    let oz = target.pos.z as f64;
    const EPS: f64 = 0.002;

    let mut quads: Vec<WorldQuad> = Vec::with_capacity(target.boxes.len() * 6);
    let mut lines: Vec<WorldLine> = Vec::with_capacity(target.boxes.len() * 12);

    for b in &target.boxes {
        let grown = [
            b[0] - EPS,
            b[1] - EPS,
            b[2] - EPS,
            b[3] + EPS,
            b[4] + EPS,
            b[5] + EPS,
        ];
        for quad in faces(grown) {
            let mid_y = ((quad[0][1] + quad[2][1]) * 0.5) as f32;
            let color = color_of(&cfg, mid_y, now);
            let mut corners = [[0.0f64; 3]; 4];
            for (i, c) in quad.iter().enumerate() {
                corners[i] = [ox + c[0], oy + c[1], oz + c[2]];
            }
            quads.push(WorldQuad::new(corners, color, depth));
        }
        if cfg.mode == 3 {
            for e in box_edges(*b) {
                let mid_y = ((e[1] + e[4]) * 0.5) as f32;
                let color = color_of(&cfg, mid_y, now);
                lines.push(WorldLine::new(
                    [ox + e[0], oy + e[1], oz + e[2]],
                    [ox + e[3], oy + e[4], oz + e[5]],
                    color,
                    cfg.thickness,
                    depth,
                ));
            }
        }
    }

    if !quads.is_empty() {
        let _ = event.draw.quads(&quads);
    }
    if !lines.is_empty() {
        let _ = event.draw.lines(&lines);
    }
}

/// 模式 1（原版）之外的都取消原版高亮，免得两套框叠在一起。
pub fn cancels_vanilla(host: &dyn ClientHost) -> bool {
    host.on(MOD_ID)
        && host.setting_bool("enabled").unwrap_or(true)
        && host.setting_choice("mode").unwrap_or(2).min(3) != 1
}
