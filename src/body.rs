//! The player as the ghost sees it: the game's own body and clothes, the points it looks at, and the collider.
//! Everything is in metres. The floor is at 0 and the player looks along +z.
use crate::art::{self, unit, Model, Part, Reader};
use crate::game::Res;
use crate::level::{ptrs, rotate, vec3};
use crate::unity::{Cursor, MONO_BEHAVIOUR};
use std::collections::HashMap;

pub type V3 = [f32; 3];
type Q = [f32; 4];
const FILE: &str = "resources.assets";
const TRANSFORM: i32 = 4;
const SKINNED: i32 = 137;
const MESH: i32 = 43;

/// How high the middle of the player object is above its feet.
const ROOT: f32 = 0.83;
/// The ghost's eyes.
pub const EYE: f32 = 1.5;
/// Read from the game's code: the head points hang this far below the eyes, or below the middle when you crouch.
const DROP: f32 = 0.1;

/// The points and the collider, standing or crouching.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub head: [V3; 4],
    pub body: [V3; 4],
    /// Low end, high end and radius.
    pub hull: [f32; 3],
    pub eyes: f32,
}

/// What 0.21.1.0 has, for when the file could not be read.
const HEAD: [V3; 4] = [[0.1, 0.0, 0.0], [-0.1, 0.0, 0.0], [0.0, 0.0, -0.1], [0.0, 0.0, 0.1]];
const BODY: [V3; 4] = [[0.1, -0.1, 0.1], [-0.1, -0.1, -0.1], [0.1, -0.1, -0.1], [-0.1, -0.1, 0.1]];
/// The eyes: above the middle of the player, and in front of it.
const HEAD_AT: [f32; 2] = [0.886, 0.08];
/// Only used for the drawn pose. The points do not depend on it.
const CROUCH_EYES: f32 = 0.93;

fn shape(head: [V3; 4], body: [V3; 4], head_at: [f32; 2], crouch_eyes: f32, crouch: bool) -> Shape {
    // Crouched, the game takes the camera's move away again, so the points end up at the middle of the player.
    let [at, ahead] = if crouch { [0.0; 2] } else { head_at };
    Shape {
        head: head.map(|p| [p[0], p[1] + ROOT + at - DROP, p[2] + ahead]),
        body: body.map(|p| [p[0], p[1] + ROOT, p[2]]),
        hull: [ROOT - 0.75, ROOT - 0.75 + if crouch { 1.0 } else { 1.5 }, 0.13],
        eyes: if crouch { crouch_eyes } else { ROOT + head_at[0] },
    }
}

pub fn known(crouch: bool) -> Shape {
    shape(HEAD, BODY, HEAD_AT, CROUCH_EYES, crouch)
}

pub struct Body {
    /// Standing and crouching.
    pub shapes: [Shape; 2],
    /// For both poses: from the side and from above. The middle of the picture is `MIDDLE` above the feet.
    pub models: [[Model; 2]; 2],
    /// Whether the crouched eye height is the game's.
    pub crouch_known: bool,
}

pub const MIDDLE: f32 = 0.9;

fn mul(a: Q, b: Q) -> Q {
    let ([ax, ay, az, aw], [bx, by, bz, bw]) = (a, b);
    [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}

fn turn(axis: V3, degrees: f32) -> Q {
    let (s, c) = (degrees.to_radians() / 2.0).sin_cos();
    [axis[0] * s, axis[1] * s, axis[2] * s, c]
}

fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}

/// The turn in a matrix that only turns and moves.
fn quaternion(m: [V3; 3]) -> Q {
    let t = m[0][0] + m[1][1] + m[2][2];
    if t > 0.0 {
        let s = (t + 1.0).sqrt() * 2.0;
        return [(m[2][1] - m[1][2]) / s, (m[0][2] - m[2][0]) / s, (m[1][0] - m[0][1]) / s, s / 4.0];
    }
    let i = (0..3).max_by(|a, b| m[*a][*a].total_cmp(&m[*b][*b])).unwrap();
    let (j, k) = ((i + 1) % 3, (i + 2) % 3);
    let s = (1.0 + m[i][i] - m[j][j] - m[k][k]).max(1e-9).sqrt() * 2.0;
    let mut q = [0.0; 4];
    q[i] = s / 4.0;
    q[j] = (m[j][i] + m[i][j]) / s;
    q[k] = (m[k][i] + m[i][k]) / s;
    q[3] = (m[k][j] - m[j][k]) / s;
    q
}

struct Bone {
    name: String,
    up: Option<usize>,
    /// Where it sits on the bone above, and its turn there.
    place: V3,
    local: Q,
    /// Its turn in the pose the clothes were made in.
    rest: Option<Q>,
}

/// Pitches of the parts in degrees, around the axis to the player's right.
struct Stance {
    hip: V3,
    lean: f32,
    head: f32,
    thigh: f32,
    knee: f32,
    foot: f32,
    spread: f32,
    arm: f32,
    reach: f32,
    elbow: f32,
}

// ragdoll physics but the ragdoll is me at 3am
fn posed(bones: &[Bone], s: &Stance) -> Vec<(V3, Q)> {
    let mut out: Vec<(V3, Q, Q)> = Vec::new(); // place, turn, and how far it is turned from rest
    for b in bones {
        let (at, above, moved) = b.up.map_or(([0.0; 3], [0.0, 0.0, 0.0, 1.0], [0.0, 0.0, 0.0, 1.0]), |u| out[u]);
        const X: V3 = [1.0, 0.0, 0.0];
        const Y: V3 = [0.0, 1.0, 0.0];
        const Z: V3 = [0.0, 0.0, 1.0];
        let n = b.name.trim_start_matches("CC_Base_");
        let side = if n.starts_with("L_") { -1.0 } else { 1.0 };
        let own = match n.trim_start_matches("L_").trim_start_matches("R_") {
            "Waist" => turn(X, s.lean),
            "NeckTwist01" => turn(X, s.head - s.lean),
            // The pose has the arms straight out to the sides.
            "Upperarm" => mul(turn(X, s.reach), turn(Z, -side * s.arm)),
            "Forearm" => turn(Y, -side * s.elbow),
            "Thigh" => mul(turn(Y, side * s.spread), turn(X, s.thigh)),
            "Calf" => turn(X, s.knee),
            "Foot" => turn(X, s.foot),
            _ => [0.0, 0.0, 0.0, 1.0],
        };
        let place = if n == "Hip" { s.hip } else { add(at, rotate(above, b.place)) };
        // Turns are around the axes of the room as they were before the parts above moved.
        let moved = mul(moved, own);
        let turned = match b.rest {
            Some(r) => mul(moved, r),
            None => mul(above, b.local),
        };
        out.push((place, turned, moved));
    }
    out.into_iter().map(|b| (b.0, b.1)).collect()
}

/// Legs that put the ankles on the floor, for a hip at this height and this far behind the feet.
fn legs(high: f32, back: f32, thigh: f32, calf: f32, ankle: f32) -> (f32, f32) {
    let down = high - ankle;
    let far = down.hypot(back).min(thigh + calf - 0.001);
    let knee = ((thigh * thigh + calf * calf - far * far) / (2.0 * thigh * calf)).clamp(-1.0, 1.0).acos();
    let at_hip = ((thigh * thigh + far * far - calf * calf) / (2.0 * thigh * far)).clamp(-1.0, 1.0).acos();
    let line = back.atan2(down);
    // Forward is a negative pitch.
    (-(line + at_hip).to_degrees(), 180.0 - knee.to_degrees())
}

struct Skin {
    mesh: art::Mesh,
    bones: Vec<Option<usize>>,
    paints: Vec<(i32, i64)>,
    name: String,
}

struct Node {
    name: String,
    object: i64,
    up: Option<usize>,
    place: V3,
    turn: Q,
}

impl Reader {
    /// All transforms from the top object of a component down, parents first.
    fn nodes(&mut self, component: i64) -> Res<(Vec<Node>, HashMap<i64, usize>)> {
        let f = self.file(FILE)?;
        let transform = |f: &mut crate::unity::SerializedFile, object: i64| -> Res<i64> {
            let raw = f.raw(object)?;
            ptrs(&mut Cursor::new(&raw))?.into_iter().map(|p| p.1).find(|id| f.find(*id).is_some_and(|o| o.class_id == TRANSFORM)).ok_or_else(|| "an object without a place".into())
        };
        let raw = f.raw(component)?;
        let mut top = transform(f, Cursor::new(&raw).ptr()?.1)?;
        loop {
            let raw = f.raw(top)?;
            let mut c = Cursor::new(&raw);
            c.take(52)?;
            ptrs(&mut c)?;
            match c.ptr()?.1 {
                0 => break,
                up => top = up,
            }
        }
        let (mut out, mut index, mut open) = (Vec::new(), HashMap::new(), vec![(top, None)]);
        while let Some((id, up)) = open.pop() {
            if f.find(id).is_none_or(|o| o.class_id != TRANSFORM) || out.len() > 5000 {
                continue;
            }
            let raw = f.raw(id)?;
            let mut c = Cursor::new(&raw);
            let object = c.ptr()?.1;
            let turn = [c.f32()?, c.f32()?, c.f32()?, c.f32()?];
            let place = vec3(&mut c)?;
            c.take(12)?;
            let below = ptrs(&mut c)?;
            let raw = f.raw(object)?;
            let mut c = Cursor::new(&raw);
            ptrs(&mut c)?;
            c.i32()?;
            index.insert(id, out.len());
            open.extend(below.iter().map(|b| (b.1, Some(out.len()))));
            out.push(Node { name: c.string()?, object, up, place, turn });
        }
        Ok((out, index))
    }

    fn scripted(&mut self, scripts: &HashMap<i64, String>, class: &str) -> Res<Vec<i64>> {
        let f = self.file(FILE)?;
        let globals = f.externals.iter().position(|e| e == "globalgamemanagers.assets").map(|i| i as i32 + 1);
        let wanted: Vec<bool> = f.scripts.iter().map(|(file, id)| Some(*file) == globals && scripts.get(id).is_some_and(|n| n == class)).collect();
        Ok(f.objects.iter().filter(|o| o.class_id == MONO_BEHAVIOUR && wanted.get(o.script as usize) == Some(&true)).map(|o| o.path_id).collect())
    }

    /// How far below the middle of the player the camera is when crouched. The two objects and the camera come before it.
    fn crouched(&mut self, scripts: &HashMap<i64, String>) -> Res<f32> {
        // One of them is an empty leftover.
        for id in self.scripted(scripts, "PCCrouch")? {
            let raw = self.file(FILE)?.raw(id)?;
            let mut c = Cursor::new(&raw);
            c.take(12 + 4 + 12)?;
            c.string()?;
            c.take(3 * 12 + 4)?; // three links and a switch
            let at = vec3(&mut c)?;
            if at != [0.0; 3] && at.iter().all(|v| v.abs() < 0.6) {
                return Ok(at[1]);
            }
        }
        Err("no crouch settings".into())
    }

    pub fn body(&mut self, scripts: &HashMap<i64, String>) -> Res<Body> {
        // There is one player for VR and one for everyone else.
        let mut found = None;
        for id in self.scripted(scripts, "PlayerLOSTarget")? {
            let (nodes, index) = self.nodes(id)?;
            if nodes.first().is_some_and(|n| n.name == "PCPlayer") {
                found = Some((nodes, index));
                break;
            }
        }
        let (nodes, index) = found.ok_or("no player")?;
        let ring = |name: &str| -> Res<[V3; 4]> {
            let at = nodes.iter().position(|n| n.name == name).ok_or("no points for the ghost")?;
            let all: Vec<V3> = nodes.iter().filter(|n| n.up == Some(at)).map(|n| add(n.place, nodes[at].place)).collect();
            all.try_into().map_err(|_| "not four points".into())
        };
        let (head, body) = (ring("GhostLOSHeadSensorLocations")?, ring("GhostLOSBodySensorLocations")?);
        let head_at = nodes.iter().find(|n| n.name == "PCPlayerHead").map_or(HEAD_AT, |n| [n.place[1], n.place[2]]);
        // The body you see stands a bit behind the middle of the player.
        let behind = nodes.iter().find(|n| n.name == "Rigged PC Model Base").map_or(0.0, |n| n.place[2]);
        let crouch = self.crouched(scripts);
        if let (Err(e), true) = (&crouch, std::env::var_os("PHASMO_MARKERS").is_some()) {
            eprintln!("crouch: {e}");
        }
        let (crouch_eyes, crouch_known) = crouch.map_or((CROUCH_EYES, false), |v| (ROOT + v, true));
        let shapes = [false, true].map(|c| shape(head, body, head_at, crouch_eyes, c));

        // The hands of VR players and the journal hang on it too, those stay out.
        let mut own = vec![false; nodes.len()];
        for (i, n) in nodes.iter().enumerate() {
            own[i] = n.name == "Rigged PC Model Base" || n.up.is_some_and(|u| own[u]);
        }
        let mut skins = Vec::new();
        for (_, n) in nodes.iter().enumerate().filter(|n| own[n.0]) {
            // Thin layers over the eyes, and what is inside the mouth.
            if ["Occlusion", "TearLine", "Tongue", "Teeth", "vr_"].iter().any(|w| n.name.contains(w)) {
                continue;
            }
            match self.worn(n.object, &index) {
                Ok(Some(mut s)) => {
                    s.name = n.name.clone();
                    skins.push(s);
                }
                Ok(None) => {}
                Err(e) => if std::env::var_os("PHASMO_MARKERS").is_some() { eprintln!("{}: {e}", n.name) },
            }
        }
        if skins.is_empty() {
            return Err("the player has no body".into());
        }
        // Clothes stand upright in their own files, the bare body lies on its back. Upright ones say how bones are turned at rest.
        let mut bones: Vec<Bone> = nodes.iter().map(|n| Bone { name: n.name.clone(), up: n.up, place: n.place, local: n.turn, rest: None }).collect();
        for s in &skins {
            let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in &s.mesh.points {
                for i in 0..3 {
                    low[i] = low[i].min(p[i]);
                    high[i] = high[i].max(p[i]);
                }
            }
            let lies = s.name.starts_with("CC_Base") || s.name.contains("Hair");
            for (b, m) in s.bones.iter().zip(&s.mesh.bind) {
                let Some(b) = *b else { continue };
                if bones[b].rest.is_some() {
                    continue;
                }
                // The matrix goes from the shape to the bone, so its columns are the bone's turn the other way round.
                let q = quaternion(std::array::from_fn(|i| unit([m[0][i], m[1][i], m[2][i]])));
                bones[b].rest = Some(if lies { mul(turn([1.0, 0.0, 0.0], -90.0), q) } else { q });
            }
        }
        let long = |name: &str| bones.iter().find(|b| b.name == name).map_or(0.45, |b| b.place.iter().map(|v| v * v).sum::<f32>().sqrt());
        let (thigh, calf, ankle) = (long("CC_Base_L_Calf"), long("CC_Base_L_Foot"), 0.075);
        let hang = 0.045; // from the hip bone down to the top of the legs
        let stand = Stance { hip: [0.0, ankle + thigh + calf + hang - 0.012, -0.03], lean: 0.0, head: 0.0, thigh: 0.0, knee: 0.0, foot: 0.0, spread: 0.0, arm: 76.0, reach: 4.0, elbow: 14.0 };
        let eyes = |at: &[(V3, Q)]| bones.iter().position(|b| b.name == "CC_Base_L_Eye").map_or(1.0, |i| at[i].0[1]);
        // As low as it takes to have the eyes where the camera is.
        let low = |high: f32| {
            let back = 0.12;
            let (t, k) = legs(high - hang, back, thigh, calf, ankle);
            Stance { hip: [0.0, high, -back - 0.03], lean: 28.0, head: 6.0, thigh: t, knee: k, foot: -t - k, spread: 14.0, arm: 62.0, reach: -30.0, elbow: 55.0 }
        };
        let (mut a, mut b) = (0.18, 0.95);
        for _ in 0..24 {
            let mid = (a + b) / 2.0;
            if eyes(&posed(&bones, &low(mid))) < crouch_eyes { a = mid } else { b = mid }
        }
        let poses = [posed(&bones, &stand), posed(&bones, &low(a))].map(|p| p.into_iter().map(|(at, q)| (add(at, [0.0, 0.0, behind]), q)).collect::<Vec<_>>());
        let mut models = Vec::new();
        for pose in &poses {
            // The ghost is on the left, so the player looks to the left. From above, its right hand is at the top.
            let views = [[[0.0, 0.0, -1.0], [0.0, 1.0, 0.0], [-1.0, 0.0, 0.0]], [[0.0, 0.0, -1.0], [1.0, 0.0, 0.0], [0.0, -1.0, 0.0]]];
            let mut both = Vec::new();
            for base in views {
                let mut parts = Vec::new();
                for s in &skins {
                    self.dress(s, pose, &mut parts)?;
                }
                both.push(Model::plain(parts, base));
            }
            models.push(<[Model; 2]>::try_from(both).map_err(|_| "").unwrap());
        }
        Ok(Body { shapes, models: <[[Model; 2]; 2]>::try_from(models).map_err(|_| "").unwrap(), crouch_known })
    }

    /// The bendable shape on an object, with its bones.
    fn worn(&mut self, object: i64, index: &HashMap<i64, usize>) -> Res<Option<Skin>> {
        let f = self.file(FILE)?;
        let raw = f.raw(object)?;
        let Some(id) = ptrs(&mut Cursor::new(&raw))?.into_iter().map(|p| p.1).find(|id| f.find(*id).is_some_and(|o| o.class_id == SKINNED)) else { return Ok(None) };
        let raw = f.raw(id)?;
        let mut c = Cursor::new(&raw);
        c.take(12 + 60)?;
        let paints = ptrs(&mut c)?;
        // The shape comes a few settings later: the first thing that points to one, with the bones after it.
        for at in (c.pos..raw.len().saturating_sub(16)).step_by(4) {
            let mut c = Cursor { data: &raw, pos: at };
            let to = c.ptr()?;
            if to.0 != 0 || f.find(to.1).is_none_or(|o| o.class_id != MESH) {
                continue;
            }
            let bones: Vec<_> = ptrs(&mut c)?.into_iter().map(|b| index.get(&b.1).copied()).collect();
            let raw = f.raw(to.1)?;
            let mesh = art::mesh(&self.data, &raw)?;
            return Ok(Some(Skin { mesh, bones, paints, name: String::new() }));
        }
        Ok(None)
    }

    /// Bends a shape into the pose and adds it, painted.
    fn dress(&mut self, s: &Skin, pose: &[(V3, Q)], parts: &mut Vec<Part>) -> Res<()> {
        let to = |bone: usize, p: V3, whole: bool| -> Option<V3> {
            let (m, (place, turn)) = (s.mesh.bind.get(bone)?, pose[(*s.bones.get(bone)?)?]);
            let p = m.map(|r| r[0] * p[0] + r[1] * p[1] + r[2] * p[2] + if whole { r[3] } else { 0.0 });
            let p = rotate(turn, p);
            Some(if whole { add(p, place) } else { p })
        };
        let bend = |i: usize, p: V3, whole: bool| {
            let mut out = [0.0; 3];
            let mut all = 0.0;
            for (bone, much) in s.mesh.held.get(i).copied().unwrap_or([(0, 1.0), (0, 0.0), (0, 0.0), (0, 0.0)]) {
                if let Some(q) = (much > 0.0).then(|| to(bone, p, whole)).flatten() {
                    out = std::array::from_fn(|k| out[k] + q[k] * much);
                    all += much;
                }
            }
            if all > 0.0 { out.map(|v| v / all) } else { out }
        };
        let points: Vec<V3> = s.mesh.points.iter().enumerate().map(|(i, p)| { let p = bend(i, *p, true); [p[0], p[1] - MIDDLE, p[2]] }).collect();
        let normals: Vec<V3> = s.mesh.normals.iter().enumerate().map(|(i, p)| unit(bend(i, *p, false))).collect();
        // When the paint is missing, clothes still look like clothes.
        let plain = |n: &str| match n {
            n if n.contains("Trousers") => [0.22, 0.28, 0.42],
            n if n.contains("Jacket") => [0.32, 0.36, 0.30],
            n if n.contains("Shirt") => [0.62, 0.62, 0.60],
            n if n.contains("Boot") || n.contains("Hair") => [0.16, 0.13, 0.11],
            n if n.contains("Eye") => [0.85, 0.85, 0.85],
            _ => [0.78, 0.60, 0.50],
        };
        for (n, (first, count, base)) in s.mesh.groups.iter().enumerate() {
            let mut part = Part { name: s.name.clone(), points: points.clone(), normals: normals.clone(), uv: s.mesh.uv.clone(), colour: plain(&s.name), ..Default::default() };
            part.faces = s.mesh.indices.get(*first..first + count).ok_or("the body is cut short")?.chunks_exact(3)
                .map(|t| [t[0] + base, t[1] + base, t[2] + base]).filter(|t| t.iter().all(|i| (*i as usize) < points.len())).collect();
            if let Some(p) = s.paints.get(n).or(s.paints.last()).filter(|p| p.1 != 0).copied() {
                if let Ok((skin, p)) = self.painted(p) {
                    (part.skin, part.colour, part.cut) = (Some(skin), p.colour, p.cut);
                }
            }
            parts.push(part);
        }
        Ok(())
    }

    fn painted(&mut self, to: (i32, i64)) -> Res<(std::sync::Arc<crate::level::Picture>, art::Paint)> {
        let (file, id) = self.follow(FILE, to)?;
        let raw = self.file(&file)?.raw(id)?;
        let p = art::paint(&raw)?;
        let key = self.follow(&file, p.texture.ok_or("no texture")?)?;
        Ok((self.skin(key).ok_or("no picture")?, p))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crouching_only_moves_the_head_points() {
        let (up, down) = (known(false), known(true));
        assert_eq!(up.body, down.body);
        assert!((up.head[0][1] - 1.616).abs() < 0.001 && (down.head[0][1] - 0.73).abs() < 0.001);
        assert!((up.body[0][1] - 0.73).abs() < 0.001);
        assert!((up.hull[1] - up.hull[0] - 1.5).abs() < 0.001 && (down.hull[1] - down.hull[0] - 1.0).abs() < 0.001 && up.hull[0] == down.hull[0]);
    }

    #[test]
    fn legs_reach_the_floor() {
        for high in [0.3, 0.5, 0.8] {
            let (t, k) = legs(high, 0.12, 0.45, 0.47, 0.075);
            let (a, b) = ((-t).to_radians(), (-t - k).to_radians());
            let (y, z) = (high - 0.45 * a.cos() - 0.47 * b.cos(), -0.12 + 0.45 * a.sin() + 0.47 * b.sin());
            assert!((y - 0.075).abs() < 0.01 && z.abs() < 0.01, "{high}: {y} {z}");
        }
    }
}
