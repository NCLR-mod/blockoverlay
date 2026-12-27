//! Block Overlay 4.0.3 的设置表。

use crate::menu::{Def, Kind, Row, Section};

pub const MOD_ID: &str = "blockoverlay";
pub const TITLE: &str = "方块描边";

const T: Kind = Kind::Toggle;
const C: Kind = Kind::Color;
const fn r(min: f64, max: f64, step: f64) -> Kind {
    Kind::Range { min, max, step }
}

/// 渲染模式：和原版模组同一组名字。
pub const MODES: &[&str] = &["隐藏原版", "原版描边", "侧面覆盖", "实心填充"];
/// 颜色模式。
pub const COLOR_MODES: &[&str] = &["静态", "上下渐变", "呼吸", "彩虹"];

pub const ROWS: &[Row] = &[
    Row { key: "menukey", name: "菜单按键", kind: Kind::Key, def: Def::Choice(0) },
    Row { key: "enabled", name: "启用方块描边", kind: T, def: Def::Bool(true) },
    Row { key: "mode", name: "渲染模式", kind: Kind::Choice(MODES), def: Def::Choice(2) },
    Row { key: "colormode", name: "颜色模式", kind: Kind::Choice(COLOR_MODES), def: Def::Choice(0) },
    Row { key: "color1", name: "主颜色", kind: C, def: Def::Color(0xFFFFFF) },
    Row { key: "color2", name: "次颜色（渐变/彩虹底）", kind: C, def: Def::Color(0x55FFFF) },
    Row { key: "opacity", name: "不透明度", kind: r(0.0, 1.0, 0.05), def: Def::Num(0.2) },
    Row { key: "thickness", name: "描边粗细（像素）", kind: r(0.5, 5.0, 0.5), def: Def::Num(2.0) },
    Row { key: "depthless", name: "穿墙可见", kind: T, def: Def::Bool(true) },
    Row { key: "hideplants", name: "跳过花草等植物", kind: T, def: Def::Bool(true) },
    Row { key: "barriers", name: "屏障/光源也描边", kind: T, def: Def::Bool(false) },
    Row { key: "showshape", name: "按真实形状（台阶/楼梯）", kind: T, def: Def::Bool(true) },
];

pub const SECTIONS: &[Section] = &[
    Section { name: "按键", start: 0, len: 1 },
    Section { name: "显示", start: 1, len: 3 },
    Section { name: "外观", start: 4, len: 4 },
    Section { name: "其它", start: 8, len: 4 },
];
