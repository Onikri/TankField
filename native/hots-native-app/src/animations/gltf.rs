//! Animations between the client and the programs people make them in (Blender and others): glTF 2.0, `.glb` or `.gltf`.
//!
//! Out goes the skeleton of a model as the game has it at rest, with a thin figure of sticks bound to it, and a clip if there is one. Back
//! comes any file whose joints have the names of the model's bones. A program may turn the axes of the joints its own way (Blender's
//! importer does), so what counts is how far a joint has gone from the rest of its own file: that way is gone by the model's bone.
//!
//! In the game z is up and a point is a row before its matrix; in glTF y is up and it is a column behind it. A row's matrix written row by
//! row is just what glTF writes for a column's, so only the axes differ: `UP`.
use hots_play::play::anim::{back, then, Bone, Clip, Local, Matrix, Skeleton, Track, MOST_PICTURES};
use serde_json::{json, Value};
use std::path::Path;

/// From the game's axes to those of glTF.
const UP: Local = Local { place: [0.0; 3], turn: [-std::f32::consts::FRAC_1_SQRT_2, 0.0, 0.0, std::f32::consts::FRAC_1_SQRT_2], scale: [1.0; 3] };
/// Pictures a second a file is read at: as the engine draws.
const A_SECOND: f32 = 60.0;
const ROOT: &str = "TankField";

/// Where the bones stand in the model at rest.
pub fn at_rest(bones: &[Bone]) -> Vec<Matrix> {
    let mut all: Vec<Matrix> = Vec::with_capacity(bones.len());
    for bone in bones {
        let own = bone.rest.unwrap_or(Local::NONE).matrix();
        let of = bone.parent.and_then(|parent| all.get(parent)).copied();
        all.push(of.map_or(own, |of| then(&own, &of)));
    }
    all
}

// ---- out
#[derive(Default)]
struct Out {
    bytes: Vec<u8>,
    views: Vec<Value>,
    accessors: Vec<Value>,
}
impl Out {
    fn put(&mut self, bytes: &[u8], count: usize, kind: &str, component: u32, bounds: Option<(Vec<f32>, Vec<f32>)>) -> usize {
        while self.bytes.len() % 4 != 0 {
            self.bytes.push(0);
        }
        self.views.push(json!({ "buffer": 0, "byteOffset": self.bytes.len(), "byteLength": bytes.len() }));
        self.bytes.extend_from_slice(bytes);
        let mut accessor = json!({ "bufferView": self.views.len() - 1, "componentType": component, "count": count, "type": kind });
        if let Some((min, max)) = bounds {
            (accessor["min"], accessor["max"]) = (json!(min), json!(max));
        }
        self.accessors.push(accessor);
        self.accessors.len() - 1
    }
    fn reals<const N: usize>(&mut self, all: &[[f32; N]], bounded: bool) -> usize {
        let bytes: Vec<u8> = all.iter().flatten().flat_map(|x| x.to_le_bytes()).collect();
        let side = |pick: fn(f32, f32) -> f32| (0..N).map(|k| all.iter().map(|x| x[k]).reduce(pick).unwrap_or(0.0)).collect::<Vec<_>>();
        let kind = ["", "SCALAR", "VEC2", "VEC3", "VEC4"].get(N).copied().unwrap_or("MAT4");
        self.put(&bytes, all.len(), kind, 5126, bounded.then(|| (side(f32::min), side(f32::max))))
    }
}
/// A stick from each bone to its children: thick near the bone, a point at the child.
fn sticks(bones: &[Bone], places: &[Matrix]) -> (Vec<[f32; 3]>, Vec<u16>, Vec<u32>) {
    let (mut points, mut of, mut faces) = (Vec::new(), Vec::new(), Vec::new());
    for (k, bone) in bones.iter().enumerate() {
        let Some(parent) = bone.parent.filter(|parent| *parent < places.len()) else { continue };
        let (from, to) = (places[parent][3], places[k][3]);
        let way: [f32; 3] = std::array::from_fn(|j| to[j] - from[j]);
        let long = way.iter().map(|x| x * x).sum::<f32>().sqrt();
        if long < 0.02 {
            continue;
        }
        let ahead = way.map(|x| x / long);
        let other = if ahead[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
        let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
        let one = |a: [f32; 3]| { let n = a.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6); a.map(|x| x / n) };
        let side = one(cross(ahead, other));
        let up = cross(side, ahead);
        let (thick, first) = ((long * 0.09).min(0.06), points.len() as u32);
        points.push(from);
        for (a, b) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
            points.push(std::array::from_fn(|j| from[j] + way[j] * 0.15 + (side[j] * a + up[j] * b) * thick));
        }
        points.push(to);
        of.extend([parent as u16; 6]);
        for j in 0..4 {
            let (a, b) = (first + 1 + j, first + 1 + (j + 1) % 4);
            faces.extend([first, b, a, a, b, first + 5]);
        }
    }
    (points, of, faces)
}
/// The skeleton as a `.glb`, with the clip when there is one.
pub fn write(skeleton: &Skeleton, clip: Option<&Clip>) -> Vec<u8> {
    let bones = &skeleton.bones;
    let places: Vec<Matrix> = at_rest(bones).iter().map(|place| then(place, &UP.matrix())).collect();
    let mut out = Out::default();
    let mut nodes: Vec<Value> = bones.iter().enumerate().map(|(k, bone)| {
        let rest = bone.rest.unwrap_or(Local::NONE);
        let children: Vec<usize> = bones.iter().enumerate().filter(|(_, other)| other.parent == Some(k)).map(|(j, _)| j).collect();
        let mut node = json!({ "name": bone.name, "translation": rest.place, "rotation": rest.turn, "scale": rest.scale });
        if !children.is_empty() {
            node["children"] = json!(children);
        }
        node
    }).collect();
    let roots: Vec<usize> = bones.iter().enumerate().filter(|(_, bone)| bone.parent.is_none()).map(|(k, _)| k).collect();
    let first = nodes.len();
    nodes.push(json!({ "name": ROOT, "rotation": UP.turn, "children": roots }));
    let whole = |m: &Matrix| -> [f32; 16] { std::array::from_fn(|k| if k % 4 == 3 { f32::from(u8::from(k == 15)) } else { m[k / 4][k % 4] }) };
    let inverse: Vec<[f32; 16]> = places.iter().map(|place| whole(&back(place).unwrap_or(Local::NONE.matrix()))).collect();
    let inverse = out.reals(&inverse, false);
    let (points, of, faces) = sticks(bones, &places);
    let mut file = json!({ "asset": { "version": "2.0", "generator": "Tank Field" }, "scene": 0, "extras": { "model": skeleton.model } });
    let mut in_scene = vec![first];
    if !points.is_empty() {
        let place = out.reals(&points, true);
        let joints: Vec<u8> = of.iter().flat_map(|bone| [*bone, 0, 0, 0]).flat_map(u16::to_le_bytes).collect();
        let joints = out.put(&joints, of.len(), "VEC4", 5123, None);
        let weights = out.reals(&vec![[1.0f32, 0.0, 0.0, 0.0]; of.len()], false);
        let indices: Vec<u8> = faces.iter().flat_map(|x| x.to_le_bytes()).collect();
        let indices = out.put(&indices, faces.len(), "SCALAR", 5125, None);
        file["meshes"] = json!([{ "name": "Figure", "primitives": [{ "attributes": { "POSITION": place, "JOINTS_0": joints, "WEIGHTS_0": weights }, "indices": indices }] }]);
        nodes.push(json!({ "name": "Figure", "mesh": 0, "skin": 0 }));
        in_scene.push(first + 1);
    }
    file["skins"] = json!([{ "name": skeleton.model, "joints": (0..bones.len()).collect::<Vec<_>>(), "inverseBindMatrices": inverse, "skeleton": first }]);
    if let Some(clip) = clip {
        let times: Vec<[f32; 1]> = (0..clip.pictures).map(|k| [k as f32 / clip.a_second]).collect();
        let (times, still) = (out.reals(&times, true), out.reals(&[[0.0f32]], true));
        let (mut samplers, mut channels) = (Vec::new(), Vec::new());
        for track in &clip.tracks {
            let Some(bone) = bones.iter().position(|bone| bone.name.eq_ignore_ascii_case(&track.bone)) else { continue };
            for (path, values, many) in [
                ("translation", out.reals(&track.place, false), track.place.len()),
                ("rotation", out.reals(&track.turn, false), track.turn.len()),
                ("scale", out.reals(&track.scale, false), track.scale.len()),
            ] {
                samplers.push(json!({ "input": if many > 1 { times } else { still }, "output": values, "interpolation": "LINEAR" }));
                channels.push(json!({ "sampler": samplers.len() - 1, "target": { "node": bone, "path": path } }));
            }
        }
        if !channels.is_empty() {
            file["animations"] = json!([{ "name": clip.title, "samplers": samplers, "channels": channels }]);
        }
    }
    (file["nodes"], file["scenes"]) = (json!(nodes), json!([{ "nodes": in_scene }]));
    (file["accessors"], file["bufferViews"], file["buffers"]) = (json!(out.accessors), json!(out.views), json!([{ "byteLength": out.bytes.len() }]));
    let mut text = file.to_string().into_bytes();
    text.resize(text.len().next_multiple_of(4), b' ');
    out.bytes.resize(out.bytes.len().next_multiple_of(4), 0);
    let mut glb = b"glTF".to_vec();
    for x in [2, (12 + 8 + text.len() + 8 + out.bytes.len()) as u32, text.len() as u32, 0x4e4f_534a] {
        glb.extend(x.to_le_bytes());
    }
    glb.extend(text);
    glb.extend((out.bytes.len() as u32).to_le_bytes());
    glb.extend(0x004e_4942u32.to_le_bytes());
    glb.extend(out.bytes);
    glb
}

// ---- back
struct In {
    file: Value,
    buffers: Vec<Vec<u8>>,
}
fn number(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}
fn from_base64(text: &str) -> Vec<u8> {
    let (mut out, mut held, mut bits) = (Vec::new(), 0u32, 0);
    for c in text.bytes() {
        let value = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => continue };
        (held, bits) = (held << 6 | u32::from(value), bits + 6);
        if bits >= 8 {
            bits -= 8;
            out.push((held >> bits) as u8);
        }
    }
    out
}
impl In {
    fn open(path: &Path) -> Result<Self, String> {
        let bytes = std::fs::read(path).map_err(|why| why.to_string())?;
        Self::take(&bytes, path.parent())
    }
    fn take(bytes: &[u8], beside: Option<&Path>) -> Result<Self, String> {
        let broken = "Файл повреждён или это не glTF 2.0";
        let (text, inside) = if bytes.starts_with(b"glTF") {
            let long = number(bytes, 12).ok_or(broken)? as usize;
            let rest = 20usize.checked_add(long).ok_or(broken)?;
            let inside = number(bytes, rest).and_then(|long| bytes.get(rest + 8..(rest + 8).checked_add(long as usize)?)).map(<[u8]>::to_vec);
            (bytes.get(20..rest).ok_or(broken)?, inside)
        } else {
            (bytes, None)
        };
        let file: Value = serde_json::from_slice(text).map_err(|_| broken)?;
        let mut buffers = Vec::new();
        for buffer in file["buffers"].as_array().into_iter().flatten() {
            buffers.push(match buffer["uri"].as_str() {
                None => inside.clone().ok_or(broken)?,
                Some(uri) if uri.starts_with("data:") => from_base64(uri.split_once(',').ok_or(broken)?.1),
                // a file beside it, and nowhere else
                Some(uri) if !uri.contains(['/', '\\', ':']) && uri != ".." => {
                    let name = uri.replace("%20", " ");
                    std::fs::read(beside.ok_or(broken)?.join(&name)).map_err(|_| format!("Рядом с файлом нет «{name}». Проще сохранить анимацию одним файлом .glb"))?
                }
                Some(_) => return Err("Данные анимации лежат в другом месте. Сохраните её одним файлом .glb".to_owned()),
            });
        }
        Ok(Self { file, buffers })
    }
    /// The numbers of an accessor, so many of them together.
    fn reals(&self, accessor: &Value) -> Option<(Vec<f32>, usize)> {
        let accessor = &self.file["accessors"][accessor.as_u64()? as usize];
        let wide = match accessor["type"].as_str()? { "SCALAR" => 1, "VEC3" => 3, "VEC4" => 4, _ => return None };
        let count = accessor["count"].as_u64()? as usize;
        let view = &self.file["bufferViews"][accessor["bufferView"].as_u64()? as usize];
        let bytes = self.buffers.get(view["buffer"].as_u64()? as usize)?;
        let from = (view["byteOffset"].as_u64().unwrap_or(0) as usize).checked_add(accessor["byteOffset"].as_u64().unwrap_or(0) as usize)?;
        let kind = accessor["componentType"].as_u64()?;
        let size = match kind { 5126 => 4, 5122 | 5123 => 2, 5120 | 5121 => 1, _ => return None };
        let step = view["byteStride"].as_u64().map_or(size * wide, |step| step as usize);
        if count > MOST_PICTURES as usize * 4 {
            return None;
        }
        let mut all = Vec::with_capacity(count * wide);
        for k in 0..count {
            for j in 0..wide {
                let b = bytes.get(from.checked_add(k.checked_mul(step)?)? + j * size..)?.get(..size)?;
                all.push(match kind {
                    5126 => f32::from_le_bytes(b.try_into().ok()?),
                    5122 => (f32::from(i16::from_le_bytes(b.try_into().ok()?)) / 32767.0).max(-1.0),
                    5123 => f32::from(u16::from_le_bytes(b.try_into().ok()?)) / 65535.0,
                    5120 => (f32::from(b[0] as i8) / 127.0).max(-1.0),
                    _ => f32::from(b[0]) / 255.0,
                });
            }
        }
        all.iter().all(|x| x.is_finite()).then_some((all, wide))
    }
}
/// What a channel says of a node, by time.
struct Channel {
    node: usize,
    /// 0 place, 1 turn, 2 scale
    what: usize,
    times: Vec<f32>,
    values: Vec<f32>,
    wide: usize,
    step: bool,
    cubic: bool,
}
impl Channel {
    fn at(&self, time: f32) -> [f32; 4] {
        let last = self.times.len() - 1;
        let k = self.times.partition_point(|t| *t <= time).saturating_sub(1);
        let one = |k: usize, part: usize| -> [f32; 4] {
            let at = if self.cubic { (3 * k + part) * self.wide } else { k * self.wide };
            std::array::from_fn(|j| if j < self.wide { self.values[at + j] } else { 0.0 })
        };
        if k >= last || time <= self.times[0] || self.step {
            return one(k, 1);
        }
        let long = (self.times[k + 1] - self.times[k]).max(1e-9);
        let t = (time - self.times[k]) / long;
        if self.cubic {
            let (a, out, b, into) = (one(k, 1), one(k, 2), one(k + 1, 1), one(k + 1, 0));
            let (t2, t3) = (t * t, t * t * t);
            return std::array::from_fn(|j| (2.0 * t3 - 3.0 * t2 + 1.0) * a[j] + (t3 - 2.0 * t2 + t) * out[j] * long + (3.0 * t2 - 2.0 * t3) * b[j] + (t3 - t2) * into[j] * long);
        }
        let (a, b) = (one(k, 1), one(k + 1, 1));
        if self.what == 1 {
            return Local { turn: a, ..Local::NONE }.between(&Local { turn: b, ..Local::NONE }, t).turn;
        }
        std::array::from_fn(|j| a[j] + (b[j] - a[j]) * t)
    }
}
fn stands(node: &Value) -> Local {
    let some = |name: &str| node[name].as_array().map(|all| all.iter().map(|x| x.as_f64().unwrap_or(0.0) as f32).collect::<Vec<_>>());
    if let Some(m) = some("matrix").filter(|m| m.len() == 16) {
        return Local::of(&std::array::from_fn(|r| std::array::from_fn(|c| m[4 * r + c])));
    }
    let three = |name: &str, none: f32| some(name).filter(|x| x.len() == 3).map_or([none; 3], |x| [x[0], x[1], x[2]]);
    Local { place: three("translation", 0.0), turn: some("rotation").filter(|x| x.len() == 4).map_or(Local::NONE.turn, |x| [x[0], x[1], x[2], x[3]]), scale: three("scale", 1.0) }
}
/// The bone a joint is called after: programs put `.001` behind a name they had already.
fn bone_of(skeleton: &Skeleton, name: &str) -> Option<usize> {
    let by = |name: &str| skeleton.bones.iter().position(|bone| !bone.name.is_empty() && bone.name.eq_ignore_ascii_case(name));
    by(name).or_else(|| {
        let (plain, number) = name.rsplit_once('.')?;
        (number.len() == 3 && number.bytes().all(|c| c.is_ascii_digit())).then(|| by(plain))?
    })
}
/// All the animations of a file, for this skeleton.
pub fn read(path: &Path, skeleton: &Skeleton) -> Result<Vec<Clip>, String> {
    let name = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    clips(&In::open(path)?, skeleton, &name)
}
fn clips(file: &In, skeleton: &Skeleton, name: &str) -> Result<Vec<Clip>, String> {
    let nodes: Vec<Value> = file.file["nodes"].as_array().cloned().unwrap_or_default();
    let mut parents = vec![None; nodes.len()];
    for (k, node) in nodes.iter().enumerate() {
        for child in node["children"].as_array().into_iter().flatten().filter_map(Value::as_u64) {
            if let Some(parent) = parents.get_mut(child as usize) {
                *parent = Some(k);
            }
        }
    }
    let node_of: Vec<Option<usize>> = {
        let mut all = vec![None; skeleton.bones.len()];
        for (k, node) in nodes.iter().enumerate() {
            if let Some(bone) = node["name"].as_str().and_then(|name| bone_of(skeleton, name)) {
                all[bone].get_or_insert(k);
            }
        }
        all
    };
    let known = node_of.iter().flatten().count();
    if known == 0 {
        return Err(format!("В файле нет ни одной кости с именами модели {}. Возьмите скелет этого героя кнопкой «Скелет для Blender»", skeleton.model));
    }
    let global = |locals: &[Local]| -> Vec<Matrix> {
        (0..nodes.len()).map(|k| {
            let (mut m, mut up, mut steps) = (locals[k].matrix(), parents[k], 0);
            while let Some(parent) = up.filter(|_| steps < nodes.len()) {
                (m, up, steps) = (then(&m, &locals[parent].matrix()), parents[parent], steps + 1);
            }
            m
        }).collect()
    };
    let rest: Vec<Local> = nodes.iter().map(stands).collect();
    let from_rest: Vec<Matrix> = global(&rest).iter().map(|m| back(m).unwrap_or(Local::NONE.matrix())).collect();
    let (up, down) = (UP.matrix(), back(&UP.matrix()).unwrap_or(Local::NONE.matrix()));
    let model_rest = at_rest(&skeleton.bones);
    let mut all = Vec::new();
    for (n, animation) in file.file["animations"].as_array().into_iter().flatten().enumerate() {
        let channels: Vec<Channel> = animation["channels"].as_array().into_iter().flatten().filter_map(|channel| {
            let sampler = &animation["samplers"][channel["sampler"].as_u64()? as usize];
            let what = ["translation", "rotation", "scale"].iter().position(|what| channel["target"]["path"] == **what)?;
            let node = channel["target"]["node"].as_u64()? as usize;
            let ((times, _), (values, wide)) = (file.reals(&sampler["input"])?, file.reals(&sampler["output"])?);
            let cubic = sampler["interpolation"] == "CUBICSPLINE";
            let fits = node < nodes.len() && !times.is_empty() && wide == [3, 4, 3][what] && values.len() >= times.len() * wide * if cubic { 3 } else { 1 };
            fits.then_some(Channel { node, what, times, values, wide, step: sampler["interpolation"] == "STEP", cubic })
        }).collect();
        let end = channels.iter().map(|channel| channel.times[channel.times.len() - 1]).fold(0.0f32, f32::max);
        let begins = channels.iter().map(|channel| channel.times[0]).fold(f32::INFINITY, f32::min).min(end);
        if channels.is_empty() || end <= begins {
            continue;
        }
        let pictures = ((end - begins) * A_SECOND).round() as usize + 1;
        if pictures > MOST_PICTURES as usize {
            return Err("Анимация длиннее десяти минут".to_owned());
        }
        let mut stood: Vec<Vec<Local>> = vec![Vec::with_capacity(pictures); skeleton.bones.len()];
        for picture in 0..pictures {
            let mut locals = rest.clone();
            for channel in &channels {
                let value = channel.at(begins + picture as f32 / A_SECOND);
                match channel.what {
                    0 => locals[channel.node].place = [value[0], value[1], value[2]],
                    1 => locals[channel.node].turn = value,
                    _ => locals[channel.node].scale = [value[0], value[1], value[2]],
                }
            }
            let now = global(&locals);
            let mut places: Vec<Matrix> = Vec::with_capacity(skeleton.bones.len());
            for (k, bone) in skeleton.bones.iter().enumerate() {
                let own = bone.rest.unwrap_or(Local::NONE).matrix();
                let of = bone.parent.and_then(|parent| places.get(parent)).copied();
                let place = match node_of[k] {
                    // the way the joint has gone, in the game's axes
                    Some(node) => then(&model_rest[k], &then(&then(&up, &then(&from_rest[node], &now[node])), &down)),
                    None => of.map_or(own, |of| then(&own, &of)),
                };
                places.push(place);
                let local = of.and_then(|of| back(&of)).map_or(place, |back| then(&place, &back));
                stood[k].push(Local::of(&local));
            }
        }
        // a joint that never leaves its rest is none of the animation's: the game goes on with the bone
        let tracks: Vec<Track> = skeleton.bones.iter().zip(&stood).enumerate().filter(|(k, (bone, stood))| {
            let rest = bone.rest.unwrap_or(Local::NONE);
            let apart = |a: &Local| {
                let turn: f32 = Local { ..*a }.turn.iter().zip(rest.turn).map(|(a, b)| a * b).sum::<f32>().abs() / rest.turn.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-6);
                turn < 0.999_99 || (0..3).any(|j| (a.place[j] - rest.place[j]).abs() > 0.002 || (a.scale[j].abs() - rest.scale[j].abs()).abs() > 0.005)
            };
            node_of[*k].is_some() && !bone.name.is_empty() && stood.iter().any(apart)
        }).map(|(_, (bone, stood))| Track::new(&bone.name, stood)).collect();
        if tracks.is_empty() {
            continue;
        }
        let title = animation["name"].as_str().filter(|title| !title.trim().is_empty() && file.file["animations"].as_array().is_some_and(|all| all.len() > 1));
        let title = title.map_or_else(|| if n == 0 { name.to_owned() } else { format!("{name} {}", n + 1) }, |title| title.trim().to_owned());
        all.push(Clip { title, model: skeleton.model.clone(), a_second: A_SECOND, again: true, stays: false, fade: 0.25, pictures: pictures as u32, tracks });
    }
    if all.is_empty() {
        return Err("В файле нет движения: ни одна кость не уходит из позы покоя".to_owned());
    }
    Ok(all)
}

/// A dance of tools/dance: how many bones there are, then for each of sixty pictures a second and each bone its axes and origin in the model.
pub fn read_pose(path: &Path, skeleton: &Skeleton) -> Result<Clip, String> {
    let bytes = std::fs::read(path).map_err(|why| why.to_string())?;
    let bones = number(&bytes, 0).unwrap_or(0) as usize;
    if bones != skeleton.bones.len() || bones == 0 || (bytes.len() - 4) % (bones * 48) != 0 {
        return Err(format!("В файле костей {bones}, а у модели {} их {}", skeleton.model, skeleton.bones.len()));
    }
    let pictures = (bytes.len() - 4) / (bones * 48);
    let place = |picture: usize, bone: usize| -> Matrix {
        let from = 4 + 48 * (picture * bones + bone);
        std::array::from_fn(|r| std::array::from_fn(|c| f32::from_bits(number(&bytes, from + 12 * r + 4 * c).unwrap_or(0))))
    };
    let tracks = skeleton.bones.iter().enumerate().filter(|(_, bone)| !bone.name.is_empty()).map(|(k, bone)| {
        let all: Vec<Local> = (0..pictures.min(MOST_PICTURES as usize)).map(|picture| {
            let own = place(picture, k);
            Local::of(&bone.parent.and_then(|parent| back(&place(picture, parent))).map_or(own, |back| then(&own, &back)))
        }).collect();
        Track::new(&bone.name, &all)
    }).collect();
    let title = path.file_stem().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Clip { title, model: skeleton.model.clone(), a_second: 60.0, again: true, stays: false, fade: 0.35, pictures: pictures.min(MOST_PICTURES as usize) as u32, tracks })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn arm() -> Skeleton {
        let bone = |name: &str, parent, place, turn| Bone { name: name.to_owned(), parent, rest: Some(Local { place, turn, scale: [1.0; 3] }) };
        let half = std::f32::consts::FRAC_1_SQRT_2;
        Skeleton { model: "storm_hero_x_base".into(), bones: vec![
            bone("Bone_Root", None, [0.0, 0.0, 1.0], [0.0, 0.0, half, half]), bone("Bone_Arm", Some(0), [0.5, 0.0, 0.0], [half, 0.0, 0.0, half]),
            bone("Bone_Hand", Some(1), [0.4, 0.1, 0.0], [0.0, 0.0, 0.0, 1.0]), bone("Bone_Still", Some(0), [0.0, 0.3, 0.0], [0.0, half, 0.0, half]),
        ], ..Default::default() }
    }
    fn wave(skeleton: &Skeleton) -> Clip {
        let turned = |bone: usize, k: usize| {
            let a = (k as f32 / 60.0 * std::f32::consts::TAU).sin() * 0.3;
            let rest = skeleton.bones[bone].rest.unwrap();
            Local::of(&then(&Local { turn: [0.0, a.sin(), 0.0, a.cos()], ..Local::NONE }.matrix(), &rest.matrix()))
        };
        let tracks = [1, 2].map(|bone| Track::new(&skeleton.bones[bone].name, &(0..61).map(|k| turned(bone, k)).collect::<Vec<_>>())).to_vec();
        Clip { title: "wave".into(), model: skeleton.model.clone(), a_second: 60.0, again: true, stays: false, fade: 0.25, pictures: 61, tracks }
    }
    fn same(a: &Clip, b: &Clip) {
        assert_eq!(a.tracks.iter().map(|t| &t.bone).collect::<Vec<_>>(), b.tracks.iter().map(|t| &t.bone).collect::<Vec<_>>());
        assert_eq!(a.pictures, b.pictures);
        for (a, b) in a.tracks.iter().zip(&b.tracks) {
            for k in 0..61 {
                let (a, b) = (a.at(k).matrix(), b.at(k).matrix());
                assert!(a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| (a - b).abs() < 1e-3), "{k}: {a:?} {b:?}");
            }
        }
    }
    #[test]
    fn out_and_back() {
        let skeleton = arm();
        let clip = wave(&skeleton);
        let glb = write(&skeleton, Some(&clip));
        let read = clips(&In::take(&glb, None).unwrap(), &skeleton, "wave").unwrap();
        same(&read[0], &clip); // the still bone is not in it either
        assert!(clips(&In::take(&write(&skeleton, None), None).unwrap(), &skeleton, "wave").is_err());
        for n in (0..glb.len()).step_by(7) {
            let _ = In::take(&glb[..n], None).map(|file| clips(&file, &skeleton, "x"));
        }
    }
    /// A program that gives every joint axes of its own, as Blender's importer does.
    #[test]
    fn other_axes_are_the_same_movement() {
        let skeleton = arm();
        let clip = wave(&skeleton);
        let extra = Local { turn: [0.5, 0.5, 0.5, 0.5], ..Local::NONE }.matrix();
        let less = back(&extra).unwrap();
        // every bone's own matrix is turned before it and turned back for its children
        let other = |local: &Matrix, has_parent: bool| if has_parent { then(&then(&extra, local), &less) } else { then(&extra, local) };
        let mut theirs = skeleton.clone();
        theirs.bones.iter_mut().for_each(|bone| bone.rest = Some(Local::of(&other(&bone.rest.unwrap().matrix(), bone.parent.is_some()))));
        let mut moved = clip.clone();
        moved.tracks.iter_mut().for_each(|track| *track = Track::new(&track.bone, &(0..61).map(|k| Local::of(&other(&track.at(k).matrix(), true))).collect::<Vec<_>>()));
        let read = clips(&In::take(&write(&theirs, Some(&moved)), None).unwrap(), &skeleton, "wave").unwrap();
        same(&read[0], &clip);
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
