//! What the curves of a model move, and the curves of every collection by themselves.
//!
//! `import_animations` flattens a sequence (SEQS -> STG -> STC) into one clip. The engine does not: it plays collections (STC),
//! several at a time, each with its own time and weight (0x11dec40, 0x11dde20). A recorded match names the collections, so the
//! curves are kept here the way the engine looks them up: by the collection and by the animation id of the model that plays
//! them, which holds for the model's own collections and for those of its .m3a files alike.
use super::*;

/// One value of a model that curves can move.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveTarget {
    /// The id the curves go by, in the model and in the files that animate it.
    pub animation_id: u32,
    pub target: AnimationTargetId,
    pub property: AnimatedProperty,
    /// A value holds until the next key and does not go over into it: 0x10 of the reference's flags, which the engine sets for
    /// every flag it loads, whatever the file has.
    pub stepped: bool,
    /// The engine takes bone curves only for bones with 0x200 of their flags; everything else is always taken. For a model
    /// whose clips lie in files of their own this is not the last word: the engine sets the flag for every bone they move.
    pub played: bool,
    /// A graph's colour: packed BGRA keys, normalized RGBA here.
    pub color: bool,
}

/// The keys of one value in one collection, in the collection's own milliseconds.
#[derive(Debug, Clone)]
pub struct Curve {
    /// Where the curve starts over when the clip repeats.
    pub end: u32,
    /// Some begin before the clip does.
    pub times: Box<[i32]>,
    pub values: Box<[Vec4]>,
}

/// One STC: the curves it has, by the number of their target.
#[derive(Debug, Clone, Default)]
pub struct CurveCollection {
    numbers: Box<[u16]>,
    curves: Vec<Curve>,
}

impl CurveCollection {
    /// A collection that has a curve for each of the first targets.
    pub fn of(curves: Vec<Curve>) -> Self {
        Self { numbers: (0..curves.len() as u16).collect(), curves }
    }
    pub fn curve(&self, target: usize) -> Option<&Curve> {
        match self.numbers.get(target) {
            Some(&number) if number != u16::MAX => self.curves.get(number as usize),
            _ => None,
        }
    }
    pub fn len(&self) -> usize {
        self.curves.len()
    }
    pub fn is_empty(&self) -> bool {
        self.curves.is_empty()
    }
}

/// How many particles an emitter lets out at once when a clip passes a key (PAR_ +0x2c0, 0x1225460); the emitter's number is
/// added.
pub const PARTICLE_BURST_TARGET_BASE: u32 = 0x4300_0000;
/// Whether a ribbon is being drawn out (RIB_ +0x1c4, 0x124e810); the ribbon's number is added.
pub const RIBBON_ACTIVE_TARGET_BASE: u32 = 0x4400_0000;

/// The values of the model that curves can move, in the order the renderer's targets are numbered.
pub fn curve_targets(document: &M3Document) -> Result<Vec<CurveTarget>, ImportError> {
    let model = document.model_view()?;
    let mut targets = animated_targets(document, &model)?;
    emission_targets(document, &model, &mut targets)?;
    Ok(targets)
}

/// The scale, the rotation and the translation of every bone while no curve moves them, as the file has them: worked out of
/// a matrix a scale with two or three negative axes would come back as another one with another rotation.
pub fn bone_rests(document: &M3Document) -> Result<Vec<(Vec3, Quat, Vec3)>, ImportError> {
    let model = document.model_view()?;
    if model.bones.entries == 0 {
        return Ok(Vec::new());
    }
    let bones = document.view(model.bones)?;
    let rests = (0..bones.meta.count as usize).map(|index| {
        let bone = bones.entry(index)?;
        let vector = |offset| -> Result<Vec3, ImportError> {
            Ok(Vec3::new(f32_at(bone, offset)?, f32_at(bone, offset + 4)?, f32_at(bone, offset + 8)?))
        };
        let rotation = Quat::from_xyzw(f32_at(bone, 68)?, f32_at(bone, 72)?, f32_at(bone, 76)?, f32_at(bone, 80)?);
        Ok((vector(112)?, rotation, vector(32)?))
    });
    rests.collect()
}

/// A bone that turns to the camera: a record of the section BBSC.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FacingBone {
    pub bone: usize,
    /// What stays where it is while the bone turns; the engine's switch at `0x12d4420` tells 0 to 6 apart.
    pub kind: u8,
    /// Along the line from the camera to the bone, not along the camera's own direction.
    pub from_eye: bool,
    /// Turns of the bone's own after that: the first for the kinds 0 to 2, the second for the kind 6.
    pub turns: [Quat; 2],
}

pub fn facing_bones(document: &M3Document) -> Result<Vec<FacingBone>, ImportError> {
    let mut facing = Vec::new();
    for (index, meta) in document.sections().iter().enumerate().filter(|(_, meta)| &meta.tag == b"BBSC") {
        if meta.version != 0 {
            return Err(ImportError::Version(meta.tag, meta.version));
        }
        let records = document.section(hots_formats::SectionIndex(index as u32))?;
        for record in records.chunks_exact(48).take(meta.count as usize) {
            let turn = |at: usize| -> Result<Quat, ImportError> {
                Ok(Quat::from_xyzw(f32_at(record, at)?, f32_at(record, at + 4)?, f32_at(record, at + 8)?, f32_at(record, at + 12)?))
            };
            facing.push(FacingBone {
                bone: usize::from(u16::from_le_bytes([record[12], record[13]])),
                kind: record[14],
                from_eye: record[15] != 0,
                turns: [turn(16)?, turn(32)?],
            });
        }
    }
    Ok(facing)
}

/// Whether a bone is marked as one that clips move (0x200 of its flags).
pub fn bone_moved(document: &M3Document) -> Result<Vec<bool>, ImportError> {
    let model = document.model_view()?;
    if model.bones.entries == 0 {
        return Ok(Vec::new());
    }
    let bones = document.view(model.bones)?;
    (0..bones.meta.count as usize).map(|index| Ok(u32_at(bones.entry(index)?, 16)? & 0x200 != 0)).collect()
}

/// What lets particles and ribbons out. `import_animations` has no use for it: a flattened clip knows no moments.
fn emission_targets(
    document: &M3Document,
    model: &hots_formats::ModelView,
    targets: &mut Vec<CurveTarget>,
) -> Result<(), ImportError> {
    let mut add = |entry: &[u8], offset: usize, target: u32, property| -> Result<(), ImportError> {
        let animation_id = u32_at(entry, offset + 4)?;
        if animation_id != 0 {
            targets.push(CurveTarget {
                animation_id,
                target: AnimationTargetId(target),
                property,
                stepped: true,
                played: true,
                color: false,
            });
        }
        Ok(())
    };
    if model.particles.entries != 0 {
        let particles = document.view(model.particles)?;
        let offsets = particle_offsets(particles.meta.version)
            .ok_or(ImportError::Version(particles.meta.tag, particles.meta.version))?;
        for index in 0..particles.meta.count as usize {
            let entry = particles.entry(index)?;
            let burst = offsets.atlas - 16;
            // 0x2 of the reference's flags: its keys are events
            if u16_at(entry, burst + 2)? & 2 != 0 {
                add(entry, burst, PARTICLE_BURST_TARGET_BASE + index as u32, AnimatedProperty::Scalar)?;
            }
        }
    }
    if model.ribbons.entries != 0 {
        let ribbons = document.view(model.ribbons)?;
        for index in 0..ribbons.meta.count as usize {
            let entry = ribbons.entry(index)?;
            add(
                entry,
                ribbon_active_offset(ribbons.meta.version),
                RIBBON_ACTIVE_TARGET_BASE + index as u32,
                AnimatedProperty::Visibility,
            )?;
        }
    }
    Ok(())
}

/// Every collection of `document` (the model itself or a file that animates it), in the file's order.
pub fn curve_collections(
    document: &M3Document,
    targets: &[CurveTarget],
) -> Result<Vec<CurveCollection>, ImportError> {
    let model = document.model_view()?;
    if targets.len() >= u16::MAX as usize {
        return Err(ImportError::Overflow);
    }
    read_collections(document, &model)?
        .iter()
        .map(|collection| {
            let places = collection
                .animation_ids
                .iter()
                .enumerate()
                .rev()
                .map(|(index, id)| (*id, index))
                .collect::<HashMap<_, _>>();
            let mut result = CurveCollection {
                numbers: vec![u16::MAX; targets.len()].into(),
                curves: Vec::new(),
            };
            for (number, target) in targets.iter().enumerate() {
                let Some(&place) = places.get(&target.animation_id) else {
                    continue;
                };
                if let Some((times, values, end)) =
                    collection_keys(document, collection, place, target.property, target.color)?
                {
                    result.numbers[number] = result.curves.len() as u16;
                    result.curves.push(Curve {
                        end,
                        times: times.into_iter().map(|time| time as i32).collect(),
                        values: values.into(),
                    });
                }
            }
            Ok(result)
        })
        .collect()
}

#[derive(Clone)]
pub(crate) struct SequenceTransformCollection {
    pub sts_index: usize,
    pub animation_ids: Vec<u32>,
    animation_references: Vec<u16>,
    sequence_data: Vec<SectionReference>,
}

pub(crate) fn read_collections(
    document: &M3Document,
    model: &hots_formats::ModelView,
) -> Result<Vec<SequenceTransformCollection>, ImportError> {
    let mut collections = Vec::new();
    if model.sequence_transformation_collections.entries == 0 {
        return Ok(collections);
    }
    let stc = document.view(model.sequence_transformation_collections)?;
    if stc.meta.tag != *b"STC_" || stc.meta.version != 4 {
        return Err(ImportError::Version(stc.meta.tag, stc.meta.version));
    }
    for index in 0..stc.meta.count as usize {
        let entry = stc.entry(index)?;
        let animation_ids = reference(entry, 20)?;
        let animation_references = reference(entry, 32)?;
        let mut sequence_data = Vec::with_capacity(13);
        for data_type in 0..13 {
            sequence_data.push(reference(entry, 48 + data_type * 12)?);
        }
        collections.push(SequenceTransformCollection {
            sts_index: u16_at(entry, 16)? as usize,
            animation_ids: if animation_ids.entries == 0 {
                Vec::new()
            } else {
                read_u32_array(document.view(animation_ids)?)?
            },
            animation_references: if animation_references.entries == 0 {
                Vec::new()
            } else {
                // HotS stores this packed pair table in a U32_ section,
                // then deliberately views the same bytes as u16 values:
                // [track index, SD data-type index].
                read_u16_words(document.view(animation_references)?)?
            },
            sequence_data,
        });
    }
    Ok(collections)
}

/// The keys of the curve at `place` of the collection's list of ids: times in ms, values, and the curve's end.
pub(crate) fn collection_keys(
    document: &M3Document,
    collection: &SequenceTransformCollection,
    place: usize,
    property: AnimatedProperty,
    color: bool,
) -> Result<Option<(Vec<u32>, Vec<Vec4>, u32)>, ImportError> {
    let place = place.checked_mul(2).ok_or(ImportError::Overflow)?;
    let Some((&track_index, &data_type)) = collection
        .animation_references
        .get(place)
        .zip(collection.animation_references.get(place + 1))
    else {
        return Ok(None);
    };
    let Some(data_reference) = collection.sequence_data.get(data_type as usize) else {
        return Ok(None);
    };
    if data_reference.entries == 0 || track_index as u32 >= data_reference.entries {
        return Ok(None);
    }
    let data = document.view(*data_reference)?;
    let entry = data.entry(track_index as usize)?;
    let key_reference = reference(entry, 0)?;
    let value_reference = reference(entry, 20)?;
    if key_reference.entries == 0 || value_reference.entries == 0 {
        return Ok(None);
    }
    let keys = read_u32_array(document.view(key_reference)?)?;
    let values = document.view(value_reference)?;
    let values = if color {
        if !matches!(&values.meta.tag, b"\0COL" | b"COL\0") {
            return Ok(None);
        }
        // M3 COL is BGRA, as the static InColor payload.
        values
            .bytes
            .chunks_exact(4)
            .take(values.meta.count as usize)
            .map(|bytes| {
                Vec4::new(
                    f32::from(bytes[2]),
                    f32::from(bytes[1]),
                    f32::from(bytes[0]),
                    f32::from(bytes[3]),
                ) / 255.0
            })
            .collect()
    } else {
        read_animation_values(values, property)?
    };
    if keys.len() != values.len() || keys.is_empty() {
        return Ok(None);
    }
    Ok(Some((keys, values, u32_at(entry, 16)?)))
}

pub(crate) fn animated_targets(
    document: &M3Document,
    model: &hots_formats::ModelView,
) -> Result<Vec<CurveTarget>, ImportError> {
    let mut targets = Vec::new();
    // An AnimationReference is {u16, flags u16, id u32, initial value ...}.
    let stepped = |entry: &[u8], id_offset: usize| -> Result<bool, ImportError> {
        Ok(u16_at(entry, id_offset - 2)? & 0x10 != 0)
    };
    if model.bones.entries != 0 {
        let bones = document.view(model.bones)?;
        for bone_index in 0..bones.meta.count as usize {
            let bone = bones.entry(bone_index)?;
            let played = u32_at(bone, 16)? & 0x200 != 0;
            for (property, id_offset) in [
                (AnimatedProperty::Translation, 28_usize),
                (AnimatedProperty::Rotation, 64_usize),
                (AnimatedProperty::Scale, 108_usize),
                (AnimatedProperty::Visibility, 144_usize),
            ] {
                targets.push(CurveTarget {
                    animation_id: u32_at(bone, id_offset)?,
                    target: AnimationTargetId(bone_index as u32),
                    property,
                    stepped: property == AnimatedProperty::Visibility || stepped(bone, id_offset)?,
                    played: played || property == AnimatedProperty::Visibility,
                    color: false,
                });
            }
        }
    }

    // Particle animation references use the same STG -> STC -> STS graph
    // as bones.  Rebuild 4.0 only imported bone targets, so a fountain
    // whose emit-rate default was zero stayed permanently disabled even
    // though its Stand sequence contained a positive emission curve.
    if model.particles.entries != 0 {
        let particles = document.view(model.particles)?;
        let offsets = particle_offsets(particles.meta.version).ok_or(ImportError::Version(
            particles.meta.tag,
            particles.meta.version,
        ))?;
        for particle_index in 0..particles.meta.count as usize {
            let particle = particles.entry(particle_index)?;
            for (target_base, reference_offset) in [
                (PARTICLE_EMISSION_RATE_TARGET_BASE, offsets.emission_rate),
                (PARTICLE_SPEED_MIN_TARGET_BASE, offsets.emission_speed),
                (PARTICLE_SPEED_MAX_TARGET_BASE, offsets.emission_speed + 20),
            ] {
                let animation_id = u32_at(particle, reference_offset + 4)?;
                if animation_id != 0 {
                    targets.push(CurveTarget {
                        animation_id,
                        target: AnimationTargetId(target_base + particle_index as u32),
                        property: AnimatedProperty::Scalar,
                        stepped: stepped(particle, reference_offset + 4)?,
                        played: true,
                        color: false,
                    });
                }
            }
        }
    }

    if model.material_references.entries == 0 {
        return Ok(targets);
    }
    let material_refs = document.view(model.material_references)?;
    let slots = |family: u32, count: u32| -> Result<Vec<(u32, usize)>, ImportError> {
        let mut slots = Vec::new();
        for slot in 0..material_refs.meta.count as usize {
            let material_ref = material_refs.entry(slot)?;
            let index = u32_at(material_ref, 4)?;
            if u32_at(material_ref, 0)? == family && index < count {
                slots.push((slot as u32, index as usize));
            }
        }
        Ok(slots)
    };

    // Standard-material LAYR properties are first-class STC targets too.
    // Gate force fields, Nexus/core vortexes and many ambient building
    // surfaces animate UV offset/angle/tiling rather than bones or PAR_.
    // Preserve those authored tracks instead of approximating them in WGSL.
    if model.standard_materials.entries != 0 {
        let standard_materials = document.view(model.standard_materials)?;
        let layer_fields = match standard_materials.meta.version {
            15 => MATERIAL_LAYERS_V15,
            16..=19 => MATERIAL_LAYERS_V16,
            20 => MATERIAL_LAYERS_V20,
            version => return Err(ImportError::Version(*b"MAT_", version)),
        };
        for (material_slot, standard_index) in slots(1, standard_materials.meta.count)? {
            let standard = standard_materials.entry(standard_index)?;
            for (layer_reference_offset, semantic) in layer_fields {
                let Some(layer_slot) = material_layer_animation_slot(*semantic) else {
                    continue;
                };
                let layer_reference = reference(standard, *layer_reference_offset)?;
                if layer_reference.entries == 0 {
                    continue;
                }
                let layers = document.view(layer_reference)?;
                if !matches!(layers.meta.version, 20..=26) {
                    return Err(ImportError::Version(*b"LAYR", layers.meta.version));
                }
                // The normalized renderer currently binds the first layer
                // for each semantic, so animate that exact authored LAYR.
                let layer = layers.entry(0)?;
                let post_noise_shift = if layers.meta.version >= 24 { 8 } else { 0 };
                let layer_key = material_slot.saturating_mul(16).saturating_add(layer_slot);
                for (target_base, reference_offset, property) in [
                    (MATERIAL_COLOR_MULTIPLY_TARGET_BASE, 48_usize, AnimatedProperty::Scalar),
                    (MATERIAL_COLOR_ADD_TARGET_BASE, 68, AnimatedProperty::Scalar),
                    (
                        MATERIAL_UV_OFFSET_TARGET_BASE,
                        180 + post_noise_shift,
                        AnimatedProperty::Translation,
                    ),
                    (
                        MATERIAL_UV_ANGLE_TARGET_BASE,
                        208 + post_noise_shift,
                        AnimatedProperty::Translation,
                    ),
                    (
                        MATERIAL_UV_TILING_TARGET_BASE,
                        244 + post_noise_shift,
                        AnimatedProperty::Translation,
                    ),
                    (
                        MATERIAL_ALPHA_FACTOR_TARGET_BASE,
                        312 + post_noise_shift,
                        AnimatedProperty::Scalar,
                    ),
                ] {
                    let animation_id = u32_at(layer, reference_offset + 4)?;
                    if animation_id != 0 {
                        targets.push(CurveTarget {
                            animation_id,
                            target: AnimationTargetId(target_base + layer_key),
                            property,
                            stepped: stepped(layer, reference_offset + 4)?,
                            played: true,
                            color: false,
                        });
                    }
                }
            }
        }
    }

    // Terrain materials use their single LAYR as an opacity mask over the
    // sampled map terrain. TerrainObject models frequently animate that
    // LAYR mapAlpha when a bridge/depot morphs. Previous rebuilds imported
    // LAYR animation only for MAT_, so TER_ stayed permanently at its init
    // alpha and could paint terrain back over authored LFCT holes. Keep the
    // exact TER_ mapAlpha STC target in the same normalized material slot.
    if model.terrain_materials.entries != 0 {
        let terrain_materials = document.view(model.terrain_materials)?;
        for (material_slot, terrain_index) in slots(4, terrain_materials.meta.count)? {
            let terrain_material = terrain_materials.entry(terrain_index)?;
            let layer_reference = reference(terrain_material, 12)?;
            if layer_reference.entries == 0 {
                continue;
            }
            let layers = document.view(layer_reference)?;
            if !matches!(layers.meta.version, 20..=26) {
                return Err(ImportError::Version(*b"LAYR", layers.meta.version));
            }
            if layers.meta.count == 0 {
                continue;
            }
            let layer = layers.entry(0)?;
            let post_noise_shift = if layers.meta.version >= 24 { 8 } else { 0 };
            let id_offset = 316_usize + post_noise_shift;
            let animation_id = u32_at(layer, id_offset)?;
            if animation_id != 0 {
                targets.push(CurveTarget {
                    animation_id,
                    target: AnimationTargetId(
                        MATERIAL_ALPHA_FACTOR_TARGET_BASE + material_slot.saturating_mul(16),
                    ),
                    property: AnimatedProperty::Scalar,
                    stepped: stepped(layer, id_offset)?,
                    played: true,
                    color: false,
                });
            }
        }
    }

    let Some(buffer_reference) = model.buffer_materials.filter(|reference| reference.entries != 0)
    else {
        return Ok(targets);
    };
    let buffer_materials = document.view(buffer_reference)?;
    let buffer_slots = slots(12, buffer_materials.meta.count)?;
    let graph_constant = |animation_id: u32, target: u32, color: bool| CurveTarget {
        animation_id,
        target: AnimationTargetId(target),
        property: if color {
            AnimatedProperty::Translation
        } else {
            AnimatedProperty::Scalar
        },
        stepped: false,
        played: true,
        color,
    };
    // MADD "Rail" graph constants. Their STC ids are not stored: the
    // retail engine derives them from the material/module/parameter
    // names and the node instance CRC (rail_material::rail_animation_id).
    for (material_slot, buffer_index) in &buffer_slots {
        let Some(program) = import_buffer_material(document, buffer_materials, *buffer_index)
            .ok()
            .and_then(|material| rail_material::RailProgram::from_material(&material))
        else {
            continue;
        };
        for (binding_index, binding) in program
            .bindings
            .iter()
            .enumerate()
            .take(rail_material::RAIL_MAX_BINDINGS)
        {
            targets.push(graph_constant(
                binding.animation_id,
                rail_material::RAIL_CONSTANT_TARGET_BASE
                    + material_slot * 64
                    + binding_index as u32,
                binding.kind == rail_material::RailBindingKind::Color,
            ));
        }
    }
    // Retail-shader (DXBC) constants of family-12 materials: the same
    // derived STC ids, addressed by their index in the material's plan.
    if let Some(cache) = dxbc_material::installed_shader_cache() {
        for (material_slot, buffer_index) in &buffer_slots {
            let Ok(material) = import_buffer_material(document, buffer_materials, *buffer_index)
            else {
                continue;
            };
            for (binding_index, (animation_id, is_color)) in
                dxbc_material::animation_slots(&cache, &material)
                    .iter()
                    .copied()
                    .enumerate()
                    .take(dxbc_material::DXBC_MAX_ANIMATED)
            {
                targets.push(graph_constant(
                    animation_id,
                    dxbc_material::animation_target(*material_slot, binding_index),
                    is_color,
                ));
            }
        }
    }
    Ok(targets)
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
