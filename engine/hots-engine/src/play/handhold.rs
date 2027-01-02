//! A shared contact in world space. Only the render thread reads visual addresses.
//! Keep preferences by unit tag so replacing a skin doesn't change the opt-in.
use super::*;
type V = [f32; 3];
const UP: V = [0., 0., 1.];
const PAIRS: [&str; 8] = [
    "maiev",
    "illidan",
    "malfurion",
    "tyrande",
    "jaina",
    "arthas",
    "auriel",
    "tyrael",
];
static ENABLED: Mutex<Vec<u32>> = Mutex::new(Vec::new());
pub fn enabled(tag: u32) -> bool {
    ENABLED.lock().unwrap().contains(&tag)
}
pub fn enable(tag: u32, on: bool) {
    let mut tags = ENABLED.lock().unwrap();
    tags.retain(|t| *t != tag);
    if on {
        tags.push(tag)
    }
}

fn add(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul(a: V, s: f32) -> V {
    a.map(|x| x * s)
}
fn dot(a: V, b: V) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn len(a: V) -> f32 {
    dot(a, a).sqrt()
}
fn norm(a: V) -> V {
    mul(a, 1. / len(a).max(1e-7))
}
fn cross(a: V, b: V) -> V {
    std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}
fn axis(m: &Matrix, d: V) -> V {
    add(add(mul(m[0], d[0]), mul(m[1], d[1])), mul(m[2], d[2]))
}
fn frame(forward: V, side: V) -> Matrix {
    let x = norm(forward);
    let z = norm(cross(x, side));
    [x, cross(z, x), z, [0.; 3]]
}
fn aim(from: V, to: V) -> Matrix {
    let (a, b) = (norm(from), norm(to));
    let d = dot(a, b);
    let mut v = cross(a, b);
    if d < -0.99999 {
        v = norm(cross(a, if a[2].abs() < 0.9 { UP } else { [1., 0., 0.] }))
    }
    Local {
        turn: [v[0], v[1], v[2], (1. + d).max(0.)],
        ..Local::NONE
    }
    .matrix()
}
fn elbow(start: V, end: V, pole: V, a: f32, b: f32) -> V {
    let d = sub(end, start);
    let x = norm(d);
    let l = len(d).clamp((a - b).abs() + 1e-5, a + b);
    let along = (a * a - b * b + l * l) / (2. * l);
    let mut bend = projected(pole, x);
    if len(bend) < 0.5 {
        bend = projected(if x[2].abs() < 0.9 { UP } else { [0., 1., 0.] }, x);
    }
    add(
        start,
        add(
            mul(x, along),
            mul(bend, (a * a - along * along).max(0.).sqrt()),
        ),
    )
}

#[derive(Clone)]
struct Digit {
    root: usize,
    tip: Option<usize>,
    thumb: bool,
}
#[derive(Clone)]
struct Arm {
    upper: usize,
    fore: usize,
    hand: usize,
    digits: Vec<Digit>,
    fingers: V,
    thumb: V,
}
struct Rig {
    arms: [Arm; 2],
    rest: Vec<Local>,
    weapons: Vec<usize>,
    bind: Vec<Matrix>,
    parents: Vec<usize>,
    root: usize,
    spine: usize,
    chest: usize,
    neck: usize,
    head: usize,
    cloth: Vec<(usize, Option<usize>)>,
    props: Vec<(usize, usize)>,
    front_cape: bool,
    pads: [Option<usize>; 2],
    mantle: [Option<usize>; 2],
}
impl Rig {
    fn read(names: &[String], parents: &[usize], rest: Vec<Local>) -> Option<Self> {
        let arm = |side: &str| {
            let find = |a: &str, b: &str| {
                names.iter().position(|n| {
                    *n == format!("bone_arm{a}_{side}") || *n == format!("bone_arm{b}_{side}")
                })
            };
            let upper = find("", "_upper")?;
            let fore = find("fore", "_lower")?;
            let hand = find("hand", "_hand")?;
            if parents[fore] != upper || parents[hand] != fore {
                return None;
            }
            let mut digits = vec![];
            let mut fingers = [0.; 3];
            let mut thumb = None;
            for (root, n) in names
                .iter()
                .enumerate()
                .filter(|(i, _)| parents[*i] == hand)
            {
                let big = n.contains("thumb");
                if big {
                    thumb = Some(rest[root].place)
                } else if n.contains("finger") {
                    fingers = add(fingers, rest[root].place)
                } else {
                    continue;
                }
                let tip = names.iter().enumerate().position(|(i, n)| {
                    parents[i] == root && (n.contains("finger") || n.contains("thumb"))
                });
                digits.push(Digit {
                    root,
                    tip,
                    thumb: big,
                });
            }
            let fingers = mul(fingers, 1. / digits.len().saturating_sub(1).max(1) as f32);
            let thumb = thumb?;
            if len(cross(fingers, thumb)) < 1e-5 {
                return None;
            }
            Some(Arm {
                upper,
                fore,
                hand,
                digits,
                fingers,
                thumb,
            })
        };
        let arms = [arm("l")?, arm("r")?];
        let weapons = names
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                [
                    "bone_sword",
                    "ctrl_sword",
                    "bone_staff",
                    "bone_bow",
                    "bone_glaive",
                ]
                .iter()
                .any(|prefix| n.starts_with(prefix))
                .then_some(i)
            })
            .collect();
        let find = |id: &str| names.iter().position(|n| n == id);
        let root = find("bone_root")?;
        let neck = find("bone_neck")?;
        let head = find("bone_head")?;
        let chest = *parents.get(parents[arms[0].upper])?;
        if chest >= arms[0].upper || parents.get(parents[arms[1].upper]) != Some(&chest) {
            return None;
        }
        let mut spine = chest;
        while parents[spine] < spine && names[parents[spine]].starts_with("bone_spine") {
            spine = parents[spine]
        }
        let mut bind = Vec::with_capacity(rest.len());
        let mut cloth = vec![];
        let mut props = vec![];
        for (i, n) in names.iter().enumerate() {
            let p = parents[i];
            let m = rest[i].matrix();
            bind.push(if p < i { then(&m, &bind[p]) } else { m });
            if n.starts_with("bone_cape") || n.starts_with("bone_cloak") {
                let side = if n.contains("_l_") || n.ends_with("_l") {
                    Some(0)
                } else if n.contains("_r_") || n.ends_with("_r") {
                    Some(1)
                } else {
                    None
                };
                cloth.push((i, side));
            }
            // These props are animated by the torso instead of the wrist.
            match n.as_str() {
                "bone_bow" => props.push((i, 0)),
                "bone_glaive" => props.push((i, 1)),
                _ => {}
            }
        }
        Some(Self {
            arms,
            rest,
            weapons,
            bind,
            parents: parents.to_vec(),
            root,
            spine,
            chest,
            neck,
            head,
            cloth,
            props,
            front_cape: names.iter().any(|n| n.starts_with("bone_cape_front_")),
            pads: [find("bone_shoulderpad_l"), find("bone_shoulderpad_r")],
            mantle: ["bone_wing_l", "bone_wing_r"].map(find),
        })
    }
}
fn flat(v: V) -> V {
    [v[0], v[1], 0.]
}
fn left(f: V) -> V {
    cross(UP, f)
}
fn sign(side: usize) -> f32 {
    if side == 0 {
        1.
    } else {
        -1.
    }
}
fn mix(a: V, b: V, w: f32) -> V {
    add(a, mul(sub(b, a), w))
}
fn rotate(m: Matrix, rotation: &Matrix) -> Matrix {
    let mut out = then(&m, rotation);
    out[3] = m[3];
    out
}
fn spin(axis: V, angle: f32) -> Matrix {
    let (s, c) = (angle * 0.5).sin_cos();
    let [x, y, z] = mul(norm(axis), s);
    Local {
        turn: [x, y, z, c],
        ..Local::NONE
    }
    .matrix()
}
fn projected(d: V, n: V) -> V {
    norm(sub(d, mul(n, dot(d, n))))
}
fn cone(from: V, to: V, max: f32) -> V {
    let (x, y) = (norm(from), norm(to));
    if dot(x, y) >= max.cos() {
        return y;
    }
    let t = projected(y, x);
    if len(t) < 0.5 {
        return x;
    }
    add(mul(x, max.cos()), mul(t, max.sin()))
}
fn mapped(m: Matrix, src: Matrix, dst: Matrix) -> Matrix {
    if let Some(inv) = back(&src) {
        rotate(m, &then(&inv, &dst))
    } else {
        m
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Gesture {
    Walk(usize),
    Hug,
}
#[derive(Clone, Copy)]
struct Body {
    at: V,
    forward: V,
    scale: f32,
    width: f32,
    reach: f32,
    palm: f32,
    height: f32,
    front_cape: bool,
}
impl Body {
    fn shoulder(self, side: usize) -> V {
        add(self.at, mul(left(self.forward), sign(side) * self.width))
    }
}
struct Actor {
    tag: u32,
    hero: usize,
    v: u64,
    model: u64,
    body: Body,
}
#[derive(Clone, Copy)]
struct Goal {
    body: Body,
    other: Body,
    gesture: Gesture,
    time: f32,
}
#[derive(Clone)]
struct Link {
    tags: [u32; 2],
    goals: [Goal; 2],
    weight: f32,
}

fn encounter(a: Body, b: Body, last: Option<Gesture>) -> Option<Gesture> {
    let delta = flat(sub(b.at, a.at));
    let gap = len(delta);
    let line = norm(delta);
    let total = a.reach + b.reach;
    if gap < total * 0.22 || (a.at[2] - b.at[2]).abs() > 0.68 * total {
        return None;
    }
    let facing = dot(a.forward, line).min(-dot(b.forward, line));
    let hugging = last == Some(Gesture::Hug);
    if facing > if hugging { 0.62 } else { 0.81 } {
        // A step into the embrace is limited by the lean available above the feet.
        return (gap < total * 0.36 + (a.height + b.height) * if hugging { 0.29 } else { 0.245 })
            .then_some(Gesture::Hug);
    }
    let lateral = dot(left(a.forward), line);
    let side = usize::from(lateral < 0.);
    let walking = last == Some(Gesture::Walk(side));
    if dot(a.forward, b.forward) < -0.18
        || lateral.abs() < 0.3
        || dot(left(b.forward), line) * sign(side) < 0.25
    {
        return None;
    }
    let diff = sub(b.shoulder(1 - side), a.shoulder(side));
    if dot(diff, line) < 0.04 || len(diff) > total * if walking { 0.94 } else { 0.88 } {
        return None;
    }
    Some(Gesture::Walk(side))
}

#[derive(Clone, Copy)]
struct Target {
    wrist: V,
    pole: V,
    direction: V,
    thumb: V,
}
impl Goal {
    fn active(self, side: usize) -> bool {
        self.gesture == Gesture::Hug || self.gesture == Gesture::Walk(side)
    }
    // Both partners evaluate this from the same pair of unmodified anchors.
    fn walk(self, side: usize) -> Target {
        let (a, b) = (self.body, self.other);
        let (p, q) = (a.shoulder(side), b.shoulder(1 - side));
        let toward = norm(flat(sub(q, p)));
        let forward = mul(left(toward), -sign(side));
        let total = a.reach + b.reach;
        let mid = mix(p, q, a.reach / total);
        let swing = 0.09 + 0.026 * (self.time * 4.4).sin();
        let mut center = add(mid, mul(forward, swing * total));
        center[2] = f32::NEG_INFINITY;
        for (s, x) in [(a, p), (b, q)] {
            let horizontal = len(flat(sub(center, x)));
            let r = 0.935 * s.reach + 0.62 * s.palm;
            let z = x[2] - (r * r - horizontal * horizontal).max(0.).sqrt();
            center[2] = center[2].max(z);
        }
        let pole = add(mul(forward, -0.86), add(mul(toward, -0.46), mul(UP, -0.24)));
        // Solve for the centre of the palm, not the wrist. The hand continues
        // the forearm, so wider spacing doesn't force it vertically down.
        // Offset front to back so each palm meets the inside of its partner.
        let touch = sub(center, mul(forward, sign(side) * a.palm * 0.20));
        let mut dir = norm(sub(touch, p));
        for _ in 0..4 {
            let wrist = sub(touch, mul(dir, 0.64 * a.palm));
            let e = elbow(p, wrist, pole, a.reach * 0.5, a.reach * 0.5);
            dir = cone(sub(wrist, e), mul(UP, -1.), 0.36);
        }
        Target {
            wrist: sub(touch, mul(dir, 0.64 * a.palm)),
            pole,
            direction: dir,
            thumb: cross(forward, dir),
        }
    }
    fn embrace(self, weight: f32) -> (Body, Body) {
        let (a, b) = (self.body, self.other);
        let line = norm(flat(sub(b.at, a.at)));
        let gap = len(flat(sub(b.at, a.at)));
        let closed = (0.87 * (a.width + b.width)).max((a.reach + b.reach) * 0.30);
        let lean = soft((weight - 0.14) / 0.82);
        let angle = ((gap - closed) / (a.height + b.height)).clamp(0., 0.29) * lean;
        let shift = |mut s: Body, dir: V| {
            s.forward = dir;
            s.at = add(
                s.at,
                add(
                    mul(dir, s.height * angle),
                    mul(UP, -0.5 * s.height * angle * angle),
                ),
            );
            s
        };
        (shift(a, line), shift(b, mul(line, -1.)))
    }
    fn hug(self, side: usize, weight: f32) -> Target {
        let (a, b) = self.embrace(weight);
        let out = mul(left(a.forward), sign(side));
        let close = soft((weight - 0.48) / 0.52);
        // Right arm over the partner's left, left arm below their right.
        // Open out before reaching behind the shoulder, then settle onto the back.
        // The Warden's plated cape covers the outside of both shoulders.
        // Leave the entire upper lane to her and go under the plates at the waist.
        let high = if a.front_cape != b.front_cape {
            a.front_cape
        } else {
            side == 1
        };
        let r = a.reach;
        let mut wrist = add(
            b.at,
            add(
                mul(out, b.width + r * (0.37 - 0.27 * close)),
                mul(a.forward, b.reach * (0.03 + 0.24 * close)),
            ),
        );
        let level = if high { -0.12 } else { -0.46 };
        wrist[2] = (b.at[2] + level * r).clamp(a.at[2] - 0.64 * r, a.at[2] + 0.24 * r);
        let mut pole = add(out, mul(UP, if high { 0.22 } else { -0.88 }));
        if b.front_cape && !high {
            wrist = add(
                b.at,
                add(
                    mul(out, b.width + r * (0.30 - 0.25 * close)),
                    mul(a.forward, r * 0.095 * close),
                ),
            );
            wrist[2] = (b.at[2] - 0.73 * b.reach).max(a.at[2] - 0.74 * r);
            pole = add(out, mul(UP, -1.45));
        }
        Target {
            wrist,
            pole,
            direction: sub(mul(a.forward, 0.28), out),
            thumb: UP,
        }
    }
}
#[derive(Default)]
struct Scene {
    rigs: HashMap<u64, Arc<Rig>>,
    links: Vec<Link>,
    poses: HashMap<u64, (u64, Arc<Rig>, Goal, f32)>,
    time: f32,
}
static mut SCENE: Option<Scene> = None;
pub(super) unsafe fn reset(clear: bool) {
    SCENE = None;
    if clear {
        ENABLED.lock().unwrap().clear()
    }
}
fn hero(path: &[u8]) -> Option<usize> {
    let file = std::str::from_utf8(path).ok()?.rsplit('/').next()?;
    let id = file.strip_prefix("storm_hero_")?.split('_').next()?;
    PAIRS.iter().position(|h| *h == id)
}
unsafe fn actor(tag: u32, v: u64, rigs: &mut HashMap<u64, Arc<Rig>>) -> Option<Actor> {
    let hero = hero(&show::path_of(r64(v + 0x158)))?;
    let (model, bones) = (r64(v + 0x150), r64(v + 0x140));
    if model == 0 || bones == 0 {
        return None;
    }
    let count = r32(model + 0x50) as usize;
    if !(1..=MOST_BONES).contains(&count) {
        return None;
    }
    if !rigs.contains_key(&model) {
        let mut names = vec![];
        let mut parents = vec![];
        let mut rest = vec![];
        for i in 0..count as u64 {
            let r = r64(model + 0x54) + 0xa0 * i;
            names.push(String::from_utf8_lossy(&name_of(model, i)).into_owned());
            parents.push(r16(r + 0x14) as usize);
            rest.push(Local {
                place: rd(r + 0x20),
                turn: rd(r + 0x44),
                scale: rd(r + 0x70),
            });
        }
        rigs.insert(model, Arc::new(Rig::read(&names, &parents, rest)?));
    }
    let rig = &rigs[&model];
    if rig.rest.len() != count {
        return None;
    }
    let (xy, yaw) = super::super::surface::look::drawn_as(tag)?;
    let root = bones + 0xa0 * rig.root as u64;
    let parent = r64(root + 0x60);
    if parent == 0 {
        return None;
    }
    // Read the unmodified pivot even if the previous picture is still posed.
    let m = then(
        &Local {
            place: rd(root + 0x68),
            turn: rd(root + 0x50),
            scale: rd(root + 0x78),
        }
        .matrix(),
        &world(parent),
    );
    let forward = [yaw.cos(), yaw.sin(), 0.];
    let body = rig.body(
        [xy[0], xy[1], m[3][2]],
        forward,
        len(m[0]) / len(rig.bind[rig.root][0]),
    )?;
    Some(Actor {
        tag,
        hero,
        v,
        model,
        body,
    })
}
impl Scene {
    fn update(&mut self, actors: &[Actor], time: f32) {
        let dt = (time - self.time).clamp(0., 0.08);
        self.time = time;
        let mut choices = vec![];
        for a in actors.iter().filter(|a| a.hero % 2 == 0) {
            for b in actors.iter().filter(|b| b.hero == a.hero + 1) {
                let tags = [a.tag, b.tag];
                let last = self
                    .links
                    .iter()
                    .find(|l| l.tags == tags)
                    .map(|l| l.goals[0].gesture);
                if let Some(gesture) = encounter(a.body, b.body, last) {
                    let mirror = match gesture {
                        Gesture::Walk(s) => Gesture::Walk(1 - s),
                        Gesture::Hug => Gesture::Hug,
                    };
                    let goals = [
                        Goal {
                            body: a.body,
                            other: b.body,
                            gesture,
                            time,
                        },
                        Goal {
                            body: b.body,
                            other: a.body,
                            gesture: mirror,
                            time,
                        },
                    ];
                    let score =
                        len(sub(a.body.at, b.body.at)) - if last.is_some() { 0.16 } else { 0. };
                    choices.push((score, tags, goals));
                }
            }
        }
        choices.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut used = vec![];
        let mut active = vec![];
        for (_, tags, goals) in choices {
            if tags.iter().any(|t| used.contains(t)) {
                continue;
            }
            used.extend(tags);
            if !self
                .links
                .iter()
                .any(|l| l.tags.iter().any(|t| tags.contains(t)))
            {
                self.links.push(Link {
                    tags,
                    goals,
                    weight: 0.,
                });
            }
            if let Some(link) = self
                .links
                .iter_mut()
                .find(|l| l.tags == tags && l.goals[0].gesture == goals[0].gesture)
            {
                link.goals = goals;
                active.push(tags);
            }
        }
        self.poses.clear();
        self.links.retain_mut(|link| {
            if active.contains(&link.tags) {
                let duration = if link.goals[0].gesture == Gesture::Hug {
                    0.72
                } else {
                    0.42
                };
                link.weight = (link.weight + dt / duration).min(1.);
            } else {
                link.weight -= dt / 0.30;
                // When a pair breaks up the fading pose travels with each hero.
                for (tag, g) in link.tags.iter().zip(&mut link.goals) {
                    if let Some(a) = actors.iter().find(|a| a.tag == *tag) {
                        g.other.at = add(g.other.at, sub(a.body.at, g.body.at));
                        g.body.at = a.body.at;
                    }
                }
            }
            if link.weight <= 0. {
                return false;
            }
            for (tag, goal) in link.tags.into_iter().zip(link.goals) {
                if let Some(a) = actors.iter().find(|a| a.tag == tag) {
                    self.poses.insert(
                        a.v,
                        (a.model, self.rigs[&a.model].clone(), goal, link.weight),
                    );
                }
            }
            true
        });
    }
}
pub(super) unsafe fn picture(dancers: &mut Vec<(u64, u32)>) {
    let mut tags = ENABLED.lock().unwrap().clone();
    if tags.len() < 2 && SCENE.is_none() {
        return;
    }
    let scene = SCENE.get_or_insert_with(Scene::default);
    let opted = tags.len();
    for tag in scene.links.iter().flat_map(|l| l.tags) {
        if !tags.contains(&tag) {
            tags.push(tag)
        }
    }
    let mut actors = vec![];
    for (i, tag) in tags.into_iter().enumerate() {
        if all().iter().any(|p| p.unit == tag) || tactics::is_busy(tag).is_none() {
            continue;
        }
        if let Some(mut a) = show::of_the_unit(tag)
            .into_iter()
            .find_map(|v| actor(tag, v, &mut scene.rigs))
        {
            if i >= opted {
                a.hero = usize::MAX
            }
            actors.push(a);
        }
    }
    scene.update(
        &actors,
        (super::super::LOOP as f32 + super::super::surface::PART) / LOOPS,
    );
    for a in &actors {
        if scene.poses.contains_key(&a.v) {
            dancers.push((a.v, a.tag))
        }
    }
    if opted < 2 && scene.links.is_empty() {
        SCENE = None
    }
}

impl Rig {
    fn center(&self) -> V {
        mix(
            self.bind[self.arms[0].upper][3],
            self.bind[self.arms[1].upper][3],
            0.5,
        )
    }
    fn body(&self, root: V, forward: V, scale: f32) -> Option<Body> {
        let c = self.center();
        let at = add(root, mul(UP, (c[2] - self.bind[self.root][3][2]) * scale));
        let arm = &self.arms[0];
        let [u, e, h] = [arm.upper, arm.fore, arm.hand].map(|i| self.bind[i][3]);
        let reach = (len(sub(e, u)) + len(sub(h, e))) * scale;
        if !(0.05..5.).contains(&reach) || !at.iter().chain(forward.iter()).all(|x| x.is_finite()) {
            return None;
        }
        Some(Body {
            at,
            forward,
            scale,
            width: len(sub(u, c)) * scale,
            reach,
            palm: len(axis(&self.bind[arm.hand], arm.fingers)) * scale,
            height: c[2] * scale,
            front_cape: self.front_cape,
        })
    }
    fn solve(&self, g: Goal, weight: f32, root: Matrix) -> Vec<Option<Matrix>> {
        let mut pose = vec![None; self.rest.len()];
        let hug = g.gesture == Gesture::Hug;
        let body = if hug { g.embrace(weight).0 } else { g.body };
        let f = body.forward;
        let tilt = len(flat(sub(body.at, g.body.at))) / body.height.max(0.1);
        let lean = spin(left(f), tilt);
        if hug {
            // A rigid lean about the feet keeps the hip and the spine connected.
            let mut r = rotate(root, &lean);
            let above = self.bind[self.root][3][2] * body.scale;
            r[3] = add(root[3], mul(sub(lean[2], UP), above));
            pose[self.root] = Some(r);
        }
        let mut basis = then(&[left(f), mul(f, -1.), UP, [0.; 3]], &lean);
        for row in &mut basis[..3] {
            *row = mul(*row, body.scale)
        }
        basis[3] = sub(body.at, axis(&basis, self.center()));
        let neutral = |i: usize| then(&self.bind[i], &basis);
        // Unwind combat stances (in particular Maiev's crossed arms) at the spine.
        let mut i = self.chest;
        loop {
            pose[i] = Some(neutral(i));
            if i == self.spine {
                break;
            }
            i = self.parents[i];
        }
        let mut neck = neutral(self.neck);
        if hug {
            let settle = soft(weight / 0.8);
            neck = rotate(neck, &spin(left(f), -tilt * 1.35));
            neck = rotate(neck, &spin(f, 0.37 * settle));
            neck = rotate(neck, &spin(UP, -0.36 * settle));
        }
        pose[self.neck] = Some(neck);
        pose[self.head] = Some(then(&self.rest[self.head].matrix(), &neck));
        for (side, arm) in self.arms.iter().enumerate() {
            if !g.active(side) {
                continue;
            }
            let clav = self.parents[arm.upper];
            pose[clav] = Some(neutral(clav));
            if let Some(pad) = self.pads[side].filter(|&p| self.parents[p] == clav) {
                // Lift a rigid pauldron at its hinge, never scale the armour.
                let mut m = neutral(pad);
                let out = mul(left(f), sign(side));
                let lift = if hug && self.front_cape {
                    0.58
                } else if hug {
                    0.32
                } else {
                    0.15
                };
                m = rotate(m, &spin(out, sign(side) * lift));
                m[3] = add(
                    m[3],
                    mul(
                        sub(UP, f),
                        if hug {
                            if self.front_cape {
                                0.15 * body.reach
                            } else {
                                0.085 * body.reach
                            }
                        } else {
                            0.03 * body.reach
                        },
                    ),
                );
                pose[pad] = Some(m);
            }
            let target = if hug {
                g.hug(side, weight)
            } else {
                g.walk(side)
            };
            self.arm_pose(
                &mut pose,
                side,
                target,
                neutral(arm.upper)[3],
                body.scale,
                weight,
                hug,
            );
        }
        // Malfurion's feather mantle is skinned to his upper arm. Its free
        // end should trail behind the elbow rather than sweep across a partner.
        for (side, arm) in self.arms.iter().enumerate() {
            let Some(i) = self.mantle[side].filter(|&i| self.parents[i] == arm.upper) else {
                continue;
            };
            let Some(upper) = pose[arm.upper] else {
                continue;
            };
            let mut m = neutral(i);
            m[3] = then(&self.rest[i].matrix(), &upper)[3];
            let out = mul(left(f), sign(side));
            let rear = add(mul(f, -0.23 * body.reach), mul(out, 0.12 * body.reach));
            m[3] = add(mix(m[3], upper[3], 0.65), rear);
            pose[i] = Some(m);
        }
        self.drape(&mut pose, g, &basis, weight);
        pose
    }
    fn arm_pose(
        &self,
        pose: &mut [Option<Matrix>],
        side: usize,
        t: Target,
        start: V,
        scale: f32,
        weight: f32,
        hug: bool,
    ) {
        let arm = &self.arms[side];
        let [u, e, h] = [arm.upper, arm.fore, arm.hand].map(|i| self.bind[i]);
        let a = sub(e[3], u[3]);
        let b = sub(h[3], e[3]);
        let (l, r) = (len(a) * scale, len(b) * scale);
        let delta = sub(t.wrist, start);
        if len(delta) < 1e-5 {
            return;
        }
        // Law of cosines, with a soft arm at full extension and no folded-back elbow.
        let distance = len(delta).clamp((l + r) * 0.43, (l + r) * 0.992);
        let end = add(start, mul(norm(delta), distance));
        let joint = elbow(start, end, t.pole, l, r);
        let upper = sub(joint, start);
        let lower = sub(end, joint);
        let fore = norm(lower);
        // Map the rig's own hinge plane onto the solved triangle. Independent
        // shortest-arc rotations can turn the inside of the elbow through 180°.
        let mut hinge = norm(cross(a, b));
        if len(hinge) < 0.5 {
            hinge = norm(cross(a, [0., -1., 0.]))
        }
        let normal = norm(cross(upper, lower));
        let mut shoulder = mapped(u, frame(a, hinge), frame(upper, normal));
        let mut elbow_m = mapped(e, frame(b, hinge), frame(lower, normal));
        let rest_knuckles = axis(&h, arm.fingers);
        let rest_thumb = axis(&h, arm.thumb);
        let from = frame(b, hinge);
        let to = frame(lower, normal);
        let transported = mapped(h, from, to);
        let up = projected(axis(&transported, arm.thumb), fore);
        let want = projected(t.thumb, fore);
        let roll = dot(fore, cross(up, want))
            .atan2(dot(up, want))
            .clamp(-1.36, 1.36);
        let twist = spin(fore, roll);
        elbow_m = rotate(elbow_m, &twist);
        let dir = cone(fore, t.direction, if hug { 0.56 } else { 0.40 });
        let thumb = axis(&twist, up);
        let mut hand = mapped(h, frame(rest_knuckles, rest_thumb), frame(dir, thumb));
        for (m, point) in [
            (&mut shoulder, start),
            (&mut elbow_m, joint),
            (&mut hand, end),
        ] {
            for row in &mut m[..3] {
                *row = mul(*row, scale)
            }
            m[3] = point;
        }
        pose[arm.upper] = Some(shoulder);
        pose[arm.fore] = Some(elbow_m);
        pose[arm.hand] = Some(hand);
        // Curl towards the palm in the hand's own frame, never around a world axis.
        let thumb = projected(axis(&hand, arm.thumb), dir);
        let palm = mul(cross(dir, thumb), sign(side));
        for d in &arm.digits {
            let root = then(&self.rest[d.root].matrix(), &hand);
            let across = dot(norm(sub(root[3], end)), thumb);
            let delay = if d.thumb { 0.78 } else { 0.59 + 0.12 * across };
            let curl = soft((weight - delay) / (1. - delay));
            let finger = if d.thumb {
                norm(add(dir, mul(thumb, 0.76)))
            } else {
                norm(add(dir, mul(thumb, across * 0.09)))
            };
            let direction = |angle: f32| add(mul(finger, angle.cos()), mul(palm, angle.sin()));
            let first = if hug {
                0.10 + 0.10 * curl
            } else if d.thumb {
                0.28 + 0.23 * curl
            } else {
                0.11 + (0.53 - 0.09 * across) * curl
            };
            let base = d
                .tip
                .map(|i| axis(&root, self.rest[i].place))
                .unwrap_or_else(|| axis(&hand, arm.fingers));
            let r = rotate(root, &aim(base, direction(first)));
            pose[d.root] = Some(r);
            if let Some(tip) = d.tip {
                let t = then(&self.rest[tip].matrix(), &r);
                let angle = first
                    + if hug {
                        0.16
                    } else {
                        0.84 * soft((curl - 0.15) / 0.85)
                    };
                pose[tip] = Some(rotate(
                    t,
                    &aim(axis(&t, self.rest[tip].place), direction(angle)),
                ));
            }
        }
    }
    fn drape(&self, pose: &mut [Option<Matrix>], g: Goal, basis: &Matrix, weight: f32) {
        let f = norm(mul(basis[1], -1.));
        let r = g.body.reach;
        for &(i, side) in &self.cloth {
            if side.is_some_and(|s| !g.active(s)) {
                continue;
            }
            let p = self.parents[i];
            let Some(parent) = pose.get(p).copied().flatten() else {
                continue;
            };
            let mut cloth = then(&self.rest[i].matrix(), &parent);
            let anchor = cloth[3];
            let child = self.cloth.iter().find(|(j, _)| self.parents[*j] == i);
            if let Some(&(j, _)) = child {
                let down = axis(&cloth, self.rest[j].place);
                let mut dir = norm(sub(
                    mul(UP, -1.),
                    mul(f, if p == self.chest { 0.58 } else { 0.24 }),
                ));
                // Treat the arm as two capsules. Sweep each hanging strip away
                // from the arm, while preserving its attachment and segment length.
                if let Some(side) = side {
                    let arm = &self.arms[side];
                    let [Some(u), Some(e), Some(h)] =
                        [arm.upper, arm.fore, arm.hand].map(|k| pose[k])
                    else {
                        continue;
                    };
                    let points = [u[3], e[3], h[3]];
                    for segment in points.windows(2) {
                        let line = sub(segment[1], segment[0]);
                        for step in 1..=6 {
                            let along = len(down) * step as f32 / 6.;
                            let point = add(anchor, mul(dir, along));
                            let u = (dot(sub(point, segment[0]), line) / dot(line, line).max(1e-6))
                                .clamp(0., 1.);
                            let diff = sub(point, add(segment[0], mul(line, u)));
                            let clearance = 0.20 * r;
                            let radial = sub(diff, mul(f, dot(diff, f)));
                            let required =
                                (clearance * clearance - dot(radial, radial)).max(0.).sqrt();
                            if required > 0. && -dot(diff, f) < required {
                                dir = cone(
                                    mul(UP, -1.),
                                    sub(dir, mul(f, (required + dot(diff, f)) / along)),
                                    1.02,
                                );
                            }
                        }
                    }
                }
                let flutter = 0.045 * (g.time * 3.1 + down[2]).sin() * soft(weight);
                cloth = rotate(cloth, &aim(down, sub(dir, mul(f, flutter))));
            }
            pose[i] = Some(cloth);
        }
    }
}
pub(super) unsafe fn apply(v: u64, model: u64, bones: u64, count: usize, clock: u32) {
    let Some((id, rig, goal, weight)) = SCENE.as_ref().and_then(|s| s.poses.get(&v)) else {
        return;
    };
    if model != *id || rig.rest.len() != count {
        return;
    }
    let at = |i: usize| bones + 0xa0 * i as u64;
    let pose = rig.solve(*goal, *weight, world(at(rig.root)));
    let mut held = Held {
        visual: v,
        model,
        bones: vec![],
        own: vec![],
    };
    let mut carried = vec![false; count];
    for i in 0..count {
        let bone = at(i);
        let parent = r64(bone + 0x60);
        if parent == 0 {
            continue;
        }
        let of = if parent >= bones && parent < bone {
            ((parent - bones) / 0xa0) as usize
        } else {
            usize::MAX
        };
        let follows = carried.get(of).copied().unwrap_or(false);
        let is_held = r8(bone + 0x96) & HOLDS != 0;
        let prop = rig.props.iter().any(|&(k, s)| k == i && goal.active(s))
            || (rig.weapons.contains(&i)
                && rig
                    .arms
                    .iter()
                    .enumerate()
                    .any(|(s, a)| goal.active(s) && a.hand == of));
        if pose[i].is_none() && !prop && (!follows || is_held) {
            continue;
        }
        let parent_now = world(parent);
        let mut local = Local {
            place: rd(bone + 0x68),
            turn: rd(bone + 0x50),
            scale: rd(bone + 0x78),
        };
        if let Some(target) = pose[i] {
            let parent_final = pose.get(of).copied().flatten().unwrap_or(parent_now);
            let Some(inv) = back(&parent_final) else {
                continue;
            };
            let desired = Local::of(&then(&target, &inv));
            let cloth = rig.cloth.iter().any(|&(k, _)| i == k);
            let arm = rig
                .arms
                .iter()
                .any(|a| [a.upper, a.fore, a.hand].contains(&i));
            let w = if cloth {
                soft(*weight / 0.43)
            } else if arm {
                soft((*weight - 0.09) / 0.70)
            } else {
                soft(*weight / 0.74)
            };
            local = local.between(&desired, w);
        }
        if prop {
            local.scale = mul(local.scale, 1. - 0.999 * soft(*weight / 0.42))
        }
        let m = then(&local.matrix(), &parent_now);
        if !m.iter().flatten().all(|x| x.is_finite()) {
            continue;
        }
        if is_held {
            held.own.push((i as u32, world(bone), m))
        } else {
            held.bones.push(i as u32)
        }
        stand(bone, &m, clock);
        carried[i] = true;
    }
    if !held.bones.is_empty() || !held.own.is_empty() {
        HELD.push(held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn body(x: f32, y: f32) -> Body {
        Body {
            at: [x, y, 1.8],
            forward: [0., -1., 0.],
            scale: 1.,
            width: 0.23,
            reach: 0.75,
            palm: 0.14,
            height: 1.9,
            front_cape: false,
        }
    }
    #[test]
    fn approach() {
        let a = body(0., 0.);
        let b = body(1.5, 0.);
        assert_eq!(encounter(a, b, None), Some(Gesture::Walk(0)));
        assert_eq!(encounter(b, a, None), Some(Gesture::Walk(1)));
        assert_eq!(encounter(a, body(3., 0.), None), None);
        let mut front = body(0., -1.3);
        assert_eq!(encounter(a, front, None), None);
        front.forward = [0., 1., 0.];
        assert_eq!(encounter(a, front, None), Some(Gesture::Hug));
        assert_eq!(encounter(front, a, None), Some(Gesture::Hug));
        front.at[1] = -3.;
        assert_eq!(encounter(a, front, Some(Gesture::Hug)), None);
    }
    #[test]
    fn under_the_wardens_armour() {
        let mut a = body(0., 0.);
        a.front_cape = true;
        let mut b = body(0., -1.5);
        b.forward = [0., 1., 0.];
        for side in 0..2 {
            let waist = Goal {
                body: b,
                other: a,
                gesture: Gesture::Hug,
                time: 0.,
            }
            .hug(side, 1.);
            let back = Goal {
                body: a,
                other: b,
                gesture: Gesture::Hug,
                time: 0.,
            }
            .hug(1 - side, 1.);
            assert!(back.wrist[2] - waist.wrist[2] > 0.40 * a.reach);
        }
    }
    #[test]
    fn reach() {
        let a = body(0., 0.);
        let b = body(1.5, 0.);
        for side in 0..2 {
            let (body, other) = if side == 0 { (a, b) } else { (b, a) };
            let g = Goal {
                body,
                other,
                gesture: Gesture::Walk(side),
                time: 1.,
            };
            let t = g.walk(side);
            assert!(dot(t.thumb, left(body.forward)) > 0.);
            let p = body.shoulder(side);
            let e = elbow(p, t.wrist, t.pole, 0.4, 0.35);
            assert!((len(sub(e, p)) - 0.4).abs() < 1e-4);
            assert!((len(sub(t.wrist, e)) - 0.35).abs() < 1e-4);
        }
    }
    #[test]
    fn only_the_requested_models() {
        for (idx, id) in PAIRS.iter().enumerate() {
            assert_eq!(
                hero(format!("assets/storm_hero_{id}_base.m3").as_bytes()),
                Some(idx)
            );
        }
        assert_eq!(hero(b"storm_hero_arthas_base_v15.m3"), Some(5));
        assert_eq!(hero(b"storm_effect_illidan_base.m3"), None);
        assert_eq!(hero(b"storm_hero_uther_base.m3"), None);
    }
}

// SPDX-License-Identifier: CPAL-1.0
// The contents of this file are subject to the Common Public Attribution License Version 1.0 (the
// "License"); you may not use this file except in compliance with the License. You may obtain a
// copy of the License at https://github.com/Onikri/TankField/blob/main/LICENSE. The License is
// based on the Mozilla Public License Version 1.1 but Sections 14 and 15 have been added to cover
// use of software over a computer network and provide for limited attribution for the Original
// Developer. In addition, Exhibit A has been modified to be consistent with Exhibit B.
// Software distributed under the License is distributed on an "AS IS" basis, WITHOUT WARRANTY OF
// ANY KIND, either express or implied. See the License for the specific language governing rights
// and limitations under the License.
// The Original Code is Tank Field (the original project code by Onikri).
// The Initial Developer of the Original Code is Onikri.
// All portions of the code written by Onikri are Copyright (c) 2026-2027 Onikri.
// All Rights Reserved.
