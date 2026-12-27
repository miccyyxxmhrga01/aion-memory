use std::collections::{BTreeMap, BTreeSet};

use aion_core::MemoryNode;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    #[inline]
    pub fn dist_sq(self, other: Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }

    #[inline]
    pub fn len_sq(self) -> f32 {
        self.x * self.x + self.y * self.y
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    #[inline]
    pub fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn dist(self, other: Self) -> f32 {
        self.dist_sq(other).sqrt()
    }

    #[inline]
    pub fn dist_sq(self, other: Self) -> f32 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        dx * dx + dy * dy + dz * dz
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    Brain,
    Spine,
    Nerve,
}

pub struct Thread {
    pub region: Region,
    pub color: usize,
    pub weight: f32,
    pub points: Vec<Vec3>,
    pub fibers: Vec<Vec<Vec3>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrainPalette {
    Spectrum,
    Rose,
    Ocean,
    Amber,
}

impl BrainPalette {
    pub const ALL: [Self; 4] = [Self::Spectrum, Self::Rose, Self::Ocean, Self::Amber];

    pub fn name(self) -> &'static str {
        match self {
            Self::Spectrum => "Spectrum",
            Self::Rose => "Rose",
            Self::Ocean => "Ocean",
            Self::Amber => "Amber",
        }
    }

    pub fn from_key(key: &str) -> Self {
        match key {
            "rose" => Self::Rose,
            "ocean" => Self::Ocean,
            "amber" => Self::Amber,
            _ => Self::Spectrum,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Spectrum => "spectrum",
            Self::Rose => "rose",
            Self::Ocean => "ocean",
            Self::Amber => "amber",
        }
    }

    pub fn colors(self) -> [[f32; 3]; 8] {
        let hex: [&str; 8] = match self {
            Self::Spectrum => [
                "#d5ff37", "#fff044", "#ffa93c", "#ff3943", "#ff6b44", "#adff38", "#3dffb4",
                "#ff3649",
            ],
            Self::Rose => [
                "#9a89ff", "#ca80fd", "#f982eb", "#ff749a", "#ffc08c", "#83c8ff", "#ffb2df",
                "#c291fe",
            ],
            Self::Ocean => [
                "#80fff0", "#66daff", "#5795ff", "#977aff", "#81afff", "#57ffcf", "#82f6ff",
                "#6d9cff",
            ],
            Self::Amber => [
                "#ffdf84", "#fff091", "#ffb24f", "#ff7156", "#f79676", "#ffc78d", "#ffe6a0",
                "#ff9750",
            ],
        };
        hex.map(parse_hex_rgb)
    }
}

fn parse_hex_rgb(s: &str) -> [f32; 3] {
    let h = s.trim_start_matches('#');
    let r = u8::from_str_radix(&h[0..2], 16).unwrap_or(255) as f32 / 255.0;
    let g = u8::from_str_radix(&h[2..4], 16).unwrap_or(255) as f32 / 255.0;
    let b = u8::from_str_radix(&h[4..6], 16).unwrap_or(255) as f32 / 255.0;
    [r, g, b]
}

// Non-uniform cubic Catmull-Rom interpolation matching Three.js CatmullRomCurve3 (centripetal).
fn catmull_rom_points(ctrl: &[Vec3], divisions: usize) -> Vec<Vec3> {
    let l = ctrl.len();
    if l == 0 {
        return Vec::new();
    }
    if l == 1 || divisions == 0 {
        return vec![ctrl[0]; divisions + 1];
    }
    let mut out = Vec::with_capacity(divisions + 1);
    for d in 0..=divisions {
        let t = d as f32 / divisions as f32;
        let p = (l - 1) as f32 * t;
        let mut int_pt = p.floor() as usize;
        let mut weight = p - int_pt as f32;
        if weight == 0.0 && int_pt == l - 1 {
            int_pt = l - 2;
            weight = 1.0;
        }
        let p0 = if int_pt > 0 {
            ctrl[int_pt - 1]
        } else {
            Vec3::new(
                ctrl[0].x - (ctrl[1].x - ctrl[0].x),
                ctrl[0].y - (ctrl[1].y - ctrl[0].y),
                ctrl[0].z - (ctrl[1].z - ctrl[0].z),
            )
        };
        let p1 = ctrl[int_pt];
        let p2 = ctrl[int_pt + 1];
        let p3 = if int_pt + 2 < l {
            ctrl[int_pt + 2]
        } else {
            Vec3::new(
                ctrl[l - 1].x - (ctrl[l - 2].x - ctrl[l - 1].x),
                ctrl[l - 1].y - (ctrl[l - 2].y - ctrl[l - 1].y),
                ctrl[l - 1].z - (ctrl[l - 2].z - ctrl[l - 1].z),
            )
        };

        out.push(Vec3::new(
            interp_centripetal(p0.x, p1.x, p2.x, p3.x, p0, p1, p2, p3, weight),
            interp_centripetal(p0.y, p1.y, p2.y, p3.y, p0, p1, p2, p3, weight),
            interp_centripetal(p0.z, p1.z, p2.z, p3.z, p0, p1, p2, p3, weight),
        ));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn interp_centripetal(
    x0: f32,
    x1: f32,
    x2: f32,
    x3: f32,
    p0: Vec3,
    p1: Vec3,
    p2: Vec3,
    p3: Vec3,
    t: f32,
) -> f32 {
    let mut dt0 = p0.dist_sq(p1).powf(0.25);
    let mut dt1 = p1.dist_sq(p2).powf(0.25);
    let mut dt2 = p2.dist_sq(p3).powf(0.25);
    if dt1 < 1e-4 {
        dt1 = 1.0;
    }
    if dt0 < 1e-4 {
        dt0 = dt1;
    }
    if dt2 < 1e-4 {
        dt2 = dt1;
    }
    let mut t1 = (x1 - x0) / dt0 - (x2 - x0) / (dt0 + dt1) + (x2 - x1) / dt1;
    let mut t2 = (x2 - x1) / dt1 - (x3 - x1) / (dt1 + dt2) + (x3 - x2) / dt2;
    t1 *= dt1;
    t2 *= dt1;

    let c0 = x1;
    let c1 = t1;
    let c2 = -3.0 * x1 + 3.0 * x2 - 2.0 * t1 - t2;
    let c3 = 2.0 * x1 - 2.0 * x2 + t1 + t2;
    let t2s = t * t;
    let t3s = t2s * t;
    c0 + c1 * t + c2 * t2s + c3 * t3s
}

const FOLDS: &[(usize, &[(f32, f32)])] = &[
    (0, &[(32.,267.),(25.,224.),(42.,180.),(70.,140.),(115.,103.),(157.,87.),(205.,59.),(247.,58.)]),
    (1, &[(247.,58.),(289.,40.),(331.,43.),(368.,31.),(411.,37.),(453.,47.),(494.,67.)]),
    (2, &[(494.,67.),(539.,78.),(585.,110.),(619.,154.),(637.,190.)]),
    (3, &[(637.,190.),(663.,231.),(671.,276.),(657.,310.),(632.,350.),(586.,367.),(533.,362.)]),
    (4, &[(533.,362.),(490.,382.),(442.,380.),(408.,392.),(360.,400.)]),
    (5, &[(360.,400.),(313.,420.),(261.,411.),(232.,388.),(221.,356.),(233.,314.),(274.,272.),(318.,256.)]),
    (0, &[(233.,314.),(198.,299.),(146.,312.),(108.,301.),(67.,300.),(32.,267.)]),
    (0, &[(42.,180.),(97.,166.),(130.,132.),(179.,134.),(209.,114.),(205.,59.)]),
    (0, &[(32.,267.),(82.,232.),(121.,244.),(160.,225.),(184.,193.),(222.,195.),(246.,178.)]),
    (1, &[(97.,166.),(128.,195.),(160.,225.),(173.,272.),(198.,299.)]),
    (0, &[(108.,301.),(121.,244.),(109.,215.),(128.,195.)]),
    (1, &[(247.,58.),(264.,99.),(246.,138.),(246.,178.),(273.,207.),(274.,272.)]),
    (1, &[(179.,134.),(184.,193.),(209.,223.),(244.,231.),(274.,272.)]),
    (1, &[(331.,43.),(313.,87.),(327.,130.),(306.,169.),(319.,210.),(318.,256.)]),
    (1, &[(209.,114.),(264.,99.),(313.,87.),(363.,103.),(400.,88.),(411.,37.)]),
    (2, &[(494.,67.),(449.,104.),(415.,146.),(425.,187.),(386.,217.),(353.,253.),(318.,256.)]),
    (1, &[(246.,138.),(306.,169.),(367.,154.),(415.,146.)]),
    (1, &[(363.,103.),(367.,154.),(352.,183.),(386.,217.)]),
    (2, &[(539.,78.),(532.,134.),(502.,159.),(473.,182.),(474.,227.),(448.,263.)]),
    (2, &[(449.,104.),(483.,125.),(532.,134.),(566.,168.),(619.,154.)]),
    (3, &[(637.,190.),(588.,213.),(554.,201.),(520.,227.),(474.,227.),(425.,187.)]),
    (3, &[(671.,276.),(627.,288.),(582.,264.),(546.,286.),(505.,266.),(448.,263.)]),
    (3, &[(566.,168.),(554.,201.),(582.,264.),(588.,319.),(632.,350.)]),
    (3, &[(533.,362.),(524.,324.),(546.,286.),(520.,227.)]),
    (5, &[(233.,314.),(286.,318.),(339.,295.),(385.,301.),(448.,263.),(470.,323.),(524.,324.)]),
    (5, &[(261.,411.),(288.,371.),(286.,318.),(318.,256.)]),
    (5, &[(313.,420.),(350.,362.),(339.,295.),(353.,253.)]),
    (5, &[(221.,356.),(288.,371.),(350.,362.),(401.,346.),(470.,323.),(490.,382.)]),
    (4, &[(408.,392.),(401.,346.),(385.,301.),(353.,253.)]),
];

const CEREBELLUM: &[&[(f32, f32)]] = &[
    &[(376.,390.),(419.,372.),(471.,363.),(536.,362.),(583.,383.),(600.,422.),(586.,460.),(549.,487.),(501.,493.),(452.,479.),(416.,445.),(376.,390.)],
    &[(376.,390.),(437.,411.),(499.,400.),(552.,395.),(600.,422.)],
    &[(416.,445.),(463.,436.),(525.,442.),(569.,433.),(600.,422.)],
    &[(452.,479.),(507.,464.),(549.,487.)],
    &[(471.,363.),(499.,400.),(525.,442.),(507.,464.)],
    &[(536.,362.),(552.,395.),(569.,433.),(586.,460.)],
];

fn skull_depth(x: f32, y: f32, lower: bool) -> f32 {
    let r = if lower {
        ((x - 493.0) / 117.0).powi(2) + ((y - 424.0) / 68.0).powi(2)
    } else {
        ((x - 350.0) / 325.0).powi(2) + ((y - 225.0) / 196.0).powi(2)
    };
    26.0 + if lower { 118.0 } else { 192.0 } * (1.0 - r).max(0.0).sqrt()
}

fn weave(points: &[Vec3], region: Region, noise: &mut impl FnMut() -> f32) -> Vec<Vec<Vec3>> {
    let cord = region == Region::Spine;
    let nerve = region == Region::Nerve;
    let count = if nerve { 9 } else if cord { 10 } else { 12 };
    let last = points.len().saturating_sub(1);
    let steps = (last + 1) / 2;
    (0..count)
        .map(|j| {
            let offset = j as f32 * 2.399963 + if cord { 0.0 } else { noise() };
            let twist = (if nerve { 0.14 } else { 0.26 } + noise() * 0.2)
                * if j % 2 == 1 { -1.0 } else { 1.0 };
            let radius = (0.27 + 0.73 * j as f32 / count as f32)
                * if nerve { 30.0 } else if cord { 14.0 } else { 27.0 };
            (0..=steps)
                .map(|k| {
                    let t = k as f32 / steps.max(1) as f32;
                    let index = (t * last as f32).round() as usize;
                    let p = points[index.min(last)];
                    let phase = if cord {
                        p.y * (0.026 + j as f32 * 0.004)
                    } else {
                        index as f32 * twist
                    };
                    let a = phase + offset;
                    let spread = if cord {
                        ((455.0 - p.y) / 104.0).min(1.0)
                    } else if nerve {
                        t.sqrt()
                    } else {
                        0.45 + 0.55 * (t * std::f32::consts::PI).sin()
                    };
                    let r = radius * spread * (1.0 + 0.23 * (phase * 2.2 + offset).sin());
                    Vec3::new(
                        p.x + r * (a.cos() + 0.26 * (2.4 * a).sin()),
                        p.y + if cord {
                            (p.y - 386.0).max(0.0) * 0.13 * offset.cos()
                        } else {
                            r * ((0.79 * phase + offset).sin() + 0.18 * (a * 2.9).sin())
                        },
                        p.z + r * a.sin(),
                    )
                })
                .collect()
        })
        .collect()
}

fn peripheral_fibers(points: &[Vec3]) -> Vec<Vec<Vec3>> {
    let last = points.len() - 1;
    let start = points[0];
    let end = points[last];
    let side = (end.x - start.x).signum();
    let length = start.dist(end);
    let reach = 68.0_f32.min(length * 0.36);
    let seed = start.y * 0.13 + end.z * 0.09;
    let trunk = length > 150.0;
    let count = if trunk { 32 } else { 13 };
    let rise = (reach * 0.65).min((end.y + 54.0).max(0.0));
    let drop = (reach * 1.3).min(398.0 - end.y);
    let steps = 6_usize.max((last + 2) / 3);
    (0..count)
        .map(|j| {
            let phase = seed + j as f32 * 2.399963;
            let inner = trunk && j % 3 == 0;
            let fork = if inner {
                0
            } else {
                (last as f32 * (j % 5) as f32 * if trunk { 0.04 } else { 0.09 }).floor() as usize
            };
            let outward = 0.38 * phase.sin() - 0.12;
            let descent = (drop + rise) * (0.5 + 0.5 * phase.cos()) - rise;
            let depth = (phase * 1.7).sin() * reach;
            (0..=steps)
                .map(|k| {
                    let t = k as f32 / steps as f32;
                    let idx = fork + ((last - fork) as f32 * t).round() as usize;
                    let p = points[idx.min(last)];
                    let arc = (t * std::f32::consts::PI).sin() * reach;
                    let turn = phase + t * (3.0 + (j % 4) as f32);
                    let inward = if inner {
                        (0.76 - 0.38 * t) * (p.x - start.x)
                    } else {
                        0.0
                    };
                    Vec3::new(
                        p.x - inward + side * (t * reach * outward + 0.23 * arc * turn.sin()),
                        p.y + t * descent + 0.18 * arc * turn.cos(),
                        p.z + t * depth + 0.42 * arc * (turn * 0.8).sin(),
                    )
                })
                .collect()
        })
        .collect()
}

fn cord_point(t: f32, phase: f32) -> Vec3 {
    let radius = 42.0 * (1.0 - t).powi(5) + 19.0 * (std::f32::consts::PI * t.powf(1.65)).sin().powi(2);
    let turn = phase + t * 5.5 + 0.33 * (12.0 * t + phase).sin();
    Vec3::new(
        317.0 + t * 62.0 + 44.0 * (std::f32::consts::PI * t.powf(1.65)).sin() + radius * turn.cos(),
        228.0 + 668.0 * t + 9.0 * t.powi(12) * phase.cos(),
        30.0 * (t * 6.0).sin() + radius * turn.sin(),
    )
}

pub fn make_sculpture() -> Vec<Thread> {
    let mut threads = Vec::new();
    let mut seed: u64 = 3357;
    let mut noise = || {
        seed = (seed * 16807) % 2147483647;
        seed as f32 / 2147483647.0 - 0.5
    };

    let mut add = |region: Region, color: usize, weight: f32, path: Vec<Vec3>| {
        let divs = path.len().saturating_sub(1) * 7;
        let mut points = catmull_rom_points(&path, divs);
        for p in &mut points {
            if region == Region::Brain {
                p.x = 318.0 + (p.x - 350.0) * 0.565;
                p.y = 29.0 + p.y * 0.615;
                p.z *= 0.59;
            }
            p.x -= 350.0;
            p.y -= 455.0;
        }
        let mut fibers = weave(&points, region, &mut noise);
        if region == Region::Nerve {
            fibers.extend(peripheral_fibers(&points));
        }
        threads.push(Thread {
            region,
            color,
            weight,
            points,
            fibers,
        });
    };

    for side in [1.0_f32, -1.0_f32] {
        for (i, &(color, profile)) in FOLDS.iter().enumerate() {
            let path = profile
                .iter()
                .map(|&(x, y)| Vec3::new(x, y, side * skull_depth(x, y, false)))
                .collect();
            let c = if i == 2 || i == 19 { 3 } else { color };
            let w = if i < 7 { 1.24 } else { 0.9 };
            add(Region::Brain, c, w, path);
        }
        for (i, &profile) in CEREBELLUM.iter().enumerate() {
            let path = profile
                .iter()
                .map(|&(x, y)| Vec3::new(x, y, side * skull_depth(x, y, true)))
                .collect();
            add(Region::Brain, if i == 3 { 5 } else { 4 }, 0.95, path);
        }
        add(
            Region::Brain,
            6,
            0.9,
            [(238.,316.),(285.,292.),(333.,297.),(409.,266.)]
                .into_iter()
                .map(|(x, y)| Vec3::new(x, y, side * skull_depth(x, y, false)))
                .collect(),
        );
        add(
            Region::Brain,
            4,
            0.8,
            [(118.,353.),(152.,390.),(196.,402.),(240.,382.),(289.,368.)]
                .into_iter()
                .map(|(x, y)| Vec3::new(x, y, side * skull_depth(x, y, false)))
                .collect(),
        );
    }

    for (x, y, color) in [
        (70.,140.,0), (157.,87.,0), (247.,58.,0), (331.,43.,1),
        (411.,37.,1), (494.,67.,2), (585.,110.,3), (637.,190.,3),
    ] {
        let z = skull_depth(x, y + 100.0, false);
        let ridge: Vec<Vec3> = (0..13)
            .map(|i| {
                let a = (i as f32 - 6.0) * std::f32::consts::PI / 12.0;
                Vec3::new(
                    x + 8.0 * (3.0 * a).cos(),
                    y + 106.0 * (1.0 - a.cos()) + 14.0 * (-a * a * 12.0).exp(),
                    z * a.sin(),
                )
            })
            .collect();
        add(Region::Brain, color, 0.64, ridge);
    }

    // Spinal cord braids & peripheral nerve roots.
    let stops = [0, 4, 7, 13, 18, 26, 36];
    let colors = [5, 0, 1, 2, 3, 7];
    for j in 0..12 {
        let phase = j as f32 * std::f32::consts::TAU / 12.0;
        for (k, &color) in colors.iter().enumerate() {
            let path: Vec<Vec3> = (0..=stops[k + 1] - stops[k])
                .map(|i| cord_point((stops[k] + i) as f32 / 36.0, phase))
                .collect();
            let shade = if j % 4 == 0 {
                colors[k.saturating_sub(1)]
            } else {
                color
            };
            let weight = if j % 2 == 1 { 0.77 } else { 1.0 } * if k == 5 { 0.58 } else { 1.0 };
            add(Region::Spine, if k > 0 && j % 4 == 1 { 4 } else { shade }, weight, path);
        }
    }

    for side in [-1.0_f32, 1.0_f32] {
        let origin = cord_point(
            if side > 0.0 { 8.0 } else { 7.0 } / 36.0,
            if side > 0.0 { 0.0 } else { std::f32::consts::PI },
        );
        let branch = |x: f32, y: f32, z: f32| {
            Vec3::new(origin.x + x * side, origin.y + y + 0.08 * x * side, origin.z + z * side)
        };
        let fork = branch(109., 26., 40.);
        let tip = branch(171., 21., 8.);
        add(Region::Nerve, 2, 1.0, vec![origin, branch(51.,21.,10.), fork, tip, branch(206.,27.,-14.), branch(233.,7.,-38.)]);
        add(Region::Nerve, 4, 0.9, vec![fork, branch(145.,48.,59.), branch(183.,71.,50.)]);
        add(Region::Nerve, 2, 0.9, vec![tip, branch(206.,36.,2.), branch(248.,63.,25.)]);
    }

    for i in 0..11 {
        let t = (9 + 2 * i) as f32 / 36.0;
        for side in [-1.0_f32, 1.0_f32] {
            let phase = if side < 0.0 { std::f32::consts::PI } else { 0.0 };
            let origin = cord_point(t, phase);
            let reach = (78.0 + 150.0 * (std::f32::consts::PI * (i + 1) as f32 / 12.0).sin())
                * if side > 0.0 { 0.78 } else { 1.0 };
            let depth = 142.0 * (i as f32 * 2.4 + side).sin();
            let drop = (873.0 - origin.y)
                .min(96.0 + 92.0 * (std::f32::consts::PI * i as f32 / 11.0).sin() + 19.0 * side);
            let p = |x: f32, y: f32, z: f32| {
                Vec3::new(origin.x + side * x * reach, origin.y + y * drop, origin.z + depth * x + z)
            };
            let joint = p(0.34, 0.22, 12.0);
            let split = p(0.72, 0.49, -11.0);
            let color = if i < 2 { 2 } else if i < 5 { 3 } else { 7 };
            let bend = 0.052 * (5.0 * i as f32 + side).sin();
            add(Region::Nerve, color, 0.78, vec![
                origin, p(0.15,0.13,0.), joint, p(0.53,0.37+bend,0.), split,
                p(0.9,0.68,0.), p(0.96+bend,0.84,0.), p(1.0,1.0,0.),
            ]);
            add(Region::Nerve, color, 0.52, vec![
                joint, p(0.51,0.43,35.), p(0.54+bend,0.67,66.), p(0.71,0.93,93.),
            ]);
            if i % 2 == 1 {
                add(Region::Nerve, color, 0.48, vec![split, p(0.88,0.56,-39.), p(1.13,0.81,-78.)]);
            }
        }
    }

    threads
}

#[derive(Clone, Debug)]
pub struct PlacedNode {
    pub path: String,
    pub title: String,
    pub thread_idx: usize,
    pub tip: Vec3,
    pub color_idx: usize,
    pub links: Vec<String>,
    pub cluster_label: Option<String>,
    pub is_source: bool,
    pub pulse_phase: f32,
}

#[derive(Clone, Copy)]
struct Site {
    thread_idx: usize,
    tip: Vec3,
    color_idx: usize,
    gap: f32,
}

const SITE_ORDER: [Region; 15] = [
    Region::Brain, Region::Nerve, Region::Spine, Region::Brain, Region::Brain,
    Region::Nerve, Region::Brain, Region::Brain, Region::Brain, Region::Nerve,
    Region::Brain, Region::Spine, Region::Brain, Region::Brain, Region::Nerve,
];

pub fn place_nodes(
    threads: &[Thread],
    nodes: &[MemoryNode],
    source_threads: &[(String, String)],
    grouped: bool,
) -> Vec<PlacedNode> {
    let mut brain_pool = Vec::new();
    let mut spine_pool = Vec::new();
    let mut nerve_pool = Vec::new();
    let mut source_pool = Vec::new();

    for (ti, thread) in threads.iter().enumerate() {
        let len = thread.points.len();
        if len < 5 {
            continue;
        }
        let stride = (len / 12).max(1);
        let mut i = 2;
        while i < len - 2 {
            let tip = thread.points[i];
            let keep = match thread.region {
                Region::Brain => {
                    let cortex = ((tip.x + 32.0) / 164.0).powi(2) + ((tip.y + 287.0) / 105.0).powi(2);
                    let cereb = ((tip.x - 49.0) / 48.0).powi(2) + ((tip.y + 165.0) / 30.0).powi(2);
                    cortex.min(cereb) <= 1.0 && tip.x.abs() <= 265.0
                }
                Region::Spine => tip.y >= -122.0 && tip.y <= 390.0 && tip.x.abs() <= 265.0,
                Region::Nerve => (tip.x - 41.0).abs() >= 51.0 && tip.y <= 383.0 && tip.x.abs() <= 265.0,
            };
            if keep {
                let is_distal_source = thread.region == Region::Nerve && i > (len * 2) / 3;
                let (sx, sy) = match (thread.region, is_distal_source) {
                    (Region::Brain, _) => (-138.0_f32, -290.0_f32),
                    (Region::Spine, _) => (21.0_f32, 72.0_f32),
                    (Region::Nerve, false) => (-110.0_f32, 212.0_f32),
                    (Region::Nerve, true) => (151.0_f32, 202.0_f32),
                };
                let gap = 1e7 / (1.0 + (tip.x - sx).hypot(tip.y - sy));
                let site = Site {
                    thread_idx: ti,
                    tip,
                    color_idx: thread.color,
                    gap,
                };
                match (thread.region, is_distal_source) {
                    (Region::Brain, _) => brain_pool.push(site),
                    (Region::Spine, _) => spine_pool.push(site),
                    (Region::Nerve, false) => nerve_pool.push(site),
                    (Region::Nerve, true) => source_pool.push(site),
                }
            }
            i += stride;
        }
    }

    // Assign optional cluster IDs by project or first tag.
    let mut group_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut group_counts: BTreeMap<String, usize> = BTreeMap::new();
    if grouped {
        for n in nodes {
            if let Some(label) = n.project.clone().or_else(|| n.tags.first().cloned()) {
                *group_counts.entry(label).or_insert(0) += 1;
            }
        }
        let mut next_id = 1usize;
        for (label, count) in &group_counts {
            if *count >= 2 {
                group_map.insert(label.clone(), next_id);
                next_id += 1;
            }
        }
    }

    let mut placed = Vec::with_capacity(nodes.len() + source_threads.len());
    for (slot, node) in nodes.iter().enumerate() {
        let region = SITE_ORDER[slot % SITE_ORDER.len()];
        let pool = match region {
            Region::Brain => &mut brain_pool,
            Region::Spine => &mut spine_pool,
            Region::Nerve => &mut nerve_pool,
        };
        if pool.is_empty() {
            continue;
        }
        let mut best_idx = 0usize;
        let mut best_score = f32::NEG_INFINITY;
        for (idx, s) in pool.iter().enumerate() {
            let score = s.gap * (1.0 + s.tip.z / 380.0);
            if score > best_score {
                best_score = score;
                best_idx = idx;
            }
        }
        let chosen = pool[best_idx];
        let tip = chosen.tip;
        for s in pool.iter_mut() {
            let dz = s.tip.z - tip.z;
            let dx = s.tip.x - tip.x - 0.06 * dz;
            let dy = s.tip.y - tip.y - if region == Region::Brain { 0.05 * dz } else { 0.0 };
            s.gap = s.gap.min(dx * dx + dy * dy + 0.001 * dz * dz);
        }
        if pool.iter().all(|s| s.gap == 0.0) {
            for s in pool.iter_mut() {
                s.gap = 1.0;
            }
        }

        let label = if grouped {
            node.project
                .clone()
                .or_else(|| node.tags.first().cloned())
                .filter(|l| group_map.contains_key(l))
        } else {
            None
        };
        let cid = label.as_ref().and_then(|l| group_map.get(l).copied());

        placed.push(PlacedNode {
            path: node.path.clone(),
            title: node.title.clone(),
            thread_idx: chosen.thread_idx,
            tip: chosen.tip,
            color_idx: cid.map(|id| (id - 1) % 8).unwrap_or(chosen.color_idx),
            links: node.links.clone(),
            cluster_label: label,
            is_source: false,
            pulse_phase: (slot as f32 * 1.37) % 3.0,
        });
    }

    // Place archived source diamond markers on distal peripheral nerve forks.
    if !source_pool.is_empty() {
        for (slot, (sid, stitle)) in source_threads.iter().enumerate() {
            let mut best_idx = 0usize;
            let mut best_score = f32::NEG_INFINITY;
            for (idx, s) in source_pool.iter().enumerate() {
                let score = s.gap * (1.0 + s.tip.z / 380.0);
                if score > best_score {
                    best_score = score;
                    best_idx = idx;
                }
            }
            let chosen = source_pool[best_idx];
            let tip = chosen.tip;
            for s in source_pool.iter_mut() {
                let dz = s.tip.z - tip.z;
                let dx = s.tip.x - tip.x - 0.06 * dz;
                let dy = s.tip.y - tip.y;
                s.gap = s.gap.min(dx * dx + dy * dy + 0.001 * dz * dz);
            }
            if source_pool.iter().all(|s| s.gap == 0.0) {
                for s in source_pool.iter_mut() {
                    s.gap = 1.0;
                }
            }
            placed.push(PlacedNode {
                path: format!("source:{sid}"),
                title: stitle.clone(),
                thread_idx: chosen.thread_idx,
                tip,
                color_idx: 4,
                links: Vec::new(),
                cluster_label: None,
                is_source: true,
                pulse_phase: (slot as f32 * 1.73) % 3.0,
            });
        }
    }

    placed
}

// Unit mass, stiffness 100, damping 10.
pub fn spring_step(p: &mut Vec2, velocity: &mut Vec2, target: Vec2, mut dt: f32) {
    while dt > 0.0 {
        let step = dt.min(1.0 / 120.0);
        velocity.x += (100.0 * (target.x - p.x) - 10.0 * velocity.x) * step;
        velocity.y += (100.0 * (target.y - p.y) - 10.0 * velocity.y) * step;
        p.x += velocity.x * step;
        p.y += velocity.y * step;
        dt -= step;
    }
    if p.dist_sq(target) + velocity.len_sq() < 0.0001 {
        *p = target;
        *velocity = Vec2::ZERO;
    }
}

pub const START_YAW: f32 = -0.095;
pub const START_PITCH: f32 = 0.035;

pub struct CortexState {
    pub yaw: f32,
    pub pitch: f32,
    pub spin: f32,
    pub time: f32,
    pub zoom: f32,
    pub pan: Vec2,
    pub pull: Vec2,
    pub body: Vec2,
    pub pull_vel: Vec2,
    pub body_vel: Vec2,
    pub lag: Vec2,
    pub lag_vel: Vec2,
    pub drag_origin: Vec3,
    pub held_node: Option<usize>,
    pub hovered_node: Option<usize>,
    pub dragging_bg: bool,
    pub paused: bool,
    pub grouped: bool,
    pub palette: BrainPalette,
    pub highlighted_paths: BTreeSet<String>,
    pub focus_path: Option<String>,
}

impl Default for CortexState {
    fn default() -> Self {
        Self {
            yaw: START_YAW,
            pitch: START_PITCH,
            spin: 0.0,
            time: 0.0,
            zoom: 1.0,
            pan: Vec2::ZERO,
            pull: Vec2::ZERO,
            body: Vec2::ZERO,
            pull_vel: Vec2::ZERO,
            body_vel: Vec2::ZERO,
            lag: Vec2::ZERO,
            lag_vel: Vec2::ZERO,
            drag_origin: Vec3::default(),
            held_node: None,
            hovered_node: None,
            dragging_bg: false,
            paused: false,
            grouped: false,
            palette: BrainPalette::Spectrum,
            highlighted_paths: BTreeSet::new(),
            focus_path: None,
        }
    }
}

impl CortexState {
    pub fn reset(&mut self) {
        self.yaw = START_YAW;
        self.pitch = START_PITCH;
        self.time = 0.0;
        self.spin = 0.0;
        self.zoom = 1.0;
        self.pan = Vec2::ZERO;
        self.pull = Vec2::ZERO;
        self.body = Vec2::ZERO;
        self.pull_vel = Vec2::ZERO;
        self.body_vel = Vec2::ZERO;
        self.lag = Vec2::ZERO;
        self.lag_vel = Vec2::ZERO;
        self.held_node = None;
        self.dragging_bg = false;
    }

    pub fn is_settling(&self) -> bool {
        self.dragging_bg
            || self.held_node.is_some()
            || self.spin.abs() > 0.002
            || self.pull.len_sq() > 0.01
            || self.body.len_sq() > 0.01
            || self.lag.len_sq() > 0.01
            || self.pull_vel.len_sq() > 0.01
            || self.body_vel.len_sq() > 0.01
            || self.lag_vel.len_sq() > 0.01
    }

    pub fn step(&mut self, dt: f32) {
        let free = !self.dragging_bg && self.held_node.is_none() && self.hovered_node.is_none() && self.zoom <= 1.01;
        if !self.paused {
            if free {
                self.time += dt;
                self.yaw += self.spin * dt;
                self.spin *= (-9.0 * dt).exp();
            } else if !self.dragging_bg {
                self.spin = 0.0;
            }
            if self.held_node.is_none() {
                spring_step(&mut self.pull, &mut self.pull_vel, Vec2::ZERO, dt);
            }
            let target_body = if self.held_node.is_some() { self.pull } else { Vec2::ZERO };
            spring_step(&mut self.body, &mut self.body_vel, target_body, dt);
            spring_step(&mut self.lag, &mut self.lag_vel, Vec2::ZERO, dt);
        } else {
            if self.held_node.is_none() {
                self.pull = Vec2::ZERO;
            }
            self.body = self.pull;
            self.lag = Vec2::ZERO;
            self.pull_vel = Vec2::ZERO;
            self.body_vel = Vec2::ZERO;
            self.lag_vel = Vec2::ZERO;
            self.spin = 0.0;
        }
    }

    pub fn heading_pitch(&self) -> (f32, f32) {
        let heading = self.yaw + 0.14 * (0.49 * self.time).sin();
        let angle = self.pitch + 0.055 * (0.71 * self.time).sin();
        (heading, angle)
    }

    pub fn projector(&self, width: f32, height: f32) -> Projector {
        let unit = (height / 1000.0).min(width / 654.0).max(0.1);
        let (heading, angle) = self.heading_pitch();
        let (sin, cos) = heading.sin_cos();
        let (sx, cx) = angle.sin_cos();
        let float = 7.0 * (1.1 * self.time).sin();
        Projector {
            unit,
            zoom: self.zoom,
            pan: self.pan,
            sin,
            cos,
            sx,
            cx,
            float,
            time: self.time,
            pull: self.pull,
            body: self.body,
            lag: self.lag,
            origin: self.drag_origin,
            same_pull: self.pull == self.body,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Projector {
    pub unit: f32,
    pub zoom: f32,
    pub pan: Vec2,
    sin: f32,
    cos: f32,
    sx: f32,
    cx: f32,
    float: f32,
    time: f32,
    pull: Vec2,
    body: Vec2,
    lag: Vec2,
    origin: Vec3,
    same_pull: bool,
}

impl Projector {
    /// Returns coordinates relative to viewport center (+x right, +y down) with zoom & pan applied.
    #[inline]
    pub fn project(&self, p: Vec3) -> Vec3 {
        let flex = ((p.y + 220.0) / 455.0).clamp(0.0, 1.0);
        let x = self.cos * p.x + self.sin * p.z;
        let z = self.cos * p.z - self.sin * p.x;
        let depth = z + (z * (self.cx - 1.0) + (p.y + 286.0) * self.sx) * (1.0 - flex);
        let y = p.y + ((p.y + 286.0) * (self.cx - 1.0) - z * self.sx) * (1.0 - flex);
        let scale = (self.unit * 1750.0) / (1750.0 - depth).max(160.0);
        let falloff = if self.same_pull {
            0.0
        } else {
            (-p.dist_sq(self.origin) / 52000.0).exp()
        };
        let dx = self.body.x + (self.pull.x - self.body.x) * falloff;
        let dy = self.body.y + (self.pull.y - self.body.y) * falloff;
        let wave = flex * (1.25 * self.time - p.y * 0.009 + p.x * 0.002).sin();
        let sx = (x + 11.0 * wave + flex * self.lag.x) * scale + dx;
        let sy = (y + self.float + flex * self.lag.y + 4.0 * wave) * scale + dy;
        Vec3::new(
            sx * self.zoom + self.pan.x,
            sy * self.zoom + self.pan.y,
            depth,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sculpture_builds_brain_spine_and_nerve_threads() {
        let threads = make_sculpture();
        let brain = threads.iter().filter(|t| t.region == Region::Brain).count();
        let spine = threads.iter().filter(|t| t.region == Region::Spine).count();
        let nerve = threads.iter().filter(|t| t.region == Region::Nerve).count();
        assert!(brain > 60);
        assert_eq!(spine, 72);
        assert!(nerve > 40);
        assert!(threads.iter().all(|t| t.points.len() >= 2 && t.points.iter().all(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())));
    }
}
