//! What the engine asks of a model's materials when the materials of other models are laid over them or put in their place:
//! the glazes of heroes that teleport, are stunned or shielded (`0x12e9720`), the see-through copies of a hero (`0x12e98f0`).
use super::*;

/// A material as such a change sees it, by its slot in the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoveredMaterial {
    /// A material is put in the place of one with the same name.
    pub name: Box<str>,
    /// Whether another material may lie over it.
    pub takes_covers: bool,
    /// The slots it is drawn with: its own one or, for a composite, those of its passes.
    pub passes: Box<[u16]>,
}

/// The graph module `RailAlphaTest`, by its CRC (`0x1cc6e0`).
const RAIL_ALPHA_TEST: u32 = 0x8e2e_07e3;

/// The materials of a model by their slots.
pub fn covered_materials(document: &M3Document) -> Result<Vec<CoveredMaterial>, ImportError> {
    let model = document.model_view()?;
    let references = document.view(model.material_references)?;
    let mut materials = Vec::with_capacity(references.meta.count as usize);
    for slot in 0..references.meta.count as usize {
        let mut material = CoveredMaterial { name: "".into(), takes_covers: false, passes: [slot as u16].into() };
        let entry = references.entry(slot)?;
        let (family, index) = (u32_at(entry, 0)?, u32_at(entry, 4)? as usize);
        // The engine has no names for the other families (`0x11a0ed0`).
        let section = match family {
            1 => Some(model.standard_materials),
            2 => Some(model.displacement_materials),
            3 => Some(model.composite_materials),
            4 => Some(model.terrain_materials),
            7 => Some(model.creep_materials),
            12 => model.buffer_materials,
            _ => None,
        };
        if let Some(section) = section.filter(|section| section.entries != 0).map(|section| document.view(section)).transpose()? {
            if index < section.meta.count as usize {
                let entry = section.entry(index)?;
                material.name = read_string(document, reference(entry, 0)?)?.into();
                match family {
                    1 => material.takes_covers = standard_takes_covers(entry)?,
                    3 => material.passes = composite_passes(document, entry, references.meta.count)?,
                    12 if matches!(section.meta.version, 2 | 3) => material.takes_covers = graph_takes_covers(document, entry)?,
                    _ => {}
                }
            }
        }
        materials.push(material);
    }
    // A composite takes one when any of its passes does.
    let takes = materials.iter().map(|material| material.takes_covers).collect::<Vec<_>>();
    for (slot, material) in materials.iter_mut().enumerate() {
        if *material.passes != [slot as u16] {
            material.takes_covers = material.passes.iter().any(|&pass| takes[usize::from(pass)]);
        }
    }
    Ok(materials)
}

/// `0x12e9a00` for `MAT_`: opaque ones without an alpha test, and those with the flag 4 whatever they are.
fn standard_takes_covers(entry: &[u8]) -> Result<bool, ImportError> {
    let (flags, blend_mode, alpha_test) = (u32_at(entry, 16)?, u32_at(entry, 20)?, u32_at(entry, 40)? & 0xff);
    Ok(flags & 4 != 0 || (alpha_test == 0 && blend_mode == 0))
}

/// `0x12e9a00` for `MADD`, whose alpha test may also be a module of its graph (`0x12954a0`).
fn graph_takes_covers(document: &M3Document, entry: &[u8]) -> Result<bool, ImportError> {
    if u32_at(entry, 140)? & 1 != 0 {
        return Ok(true);
    }
    if u32_at(entry, 148)? & 0xff != 0 || u32_at(entry, 124)? != 0 {
        return Ok(false);
    }
    let graph = document.view(reference(entry, 36)?)?.bytes;
    let modules = buffer_graph_offset(graph, 4)?;
    for root in 0..u32_at(graph, 0)? as usize {
        if u32_at(graph, modules + 4 * root)? == RAIL_ALPHA_TEST {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The passes of a `CMP_` in their order; its own passes are never composites (`expand_composite_submeshes`).
fn composite_passes(document: &M3Document, entry: &[u8], slots: u32) -> Result<Box<[u16]>, ImportError> {
    let sections = reference(entry, 16)?;
    if sections.entries == 0 {
        return Ok([].into());
    }
    let sections = document.view(sections)?;
    let passes = (0..sections.meta.count as usize).map(|index| u32_at(sections.entry(index)?, 0));
    let passes = passes.collect::<Result<Vec<_>, _>>()?;
    Ok(passes.into_iter().filter(|&pass| pass < slots && pass <= u32::from(u16::MAX)).map(|pass| pass as u16).collect())
}

/// Whether a material goes into the place of another one, by the way the engine was told to compare them (`0x12e8a40`): 0 for
/// the same name, 1 for a name that begins with `name` in letters of any size, 2 for all.
pub fn takes_place(how: u8, name: &str, of: &str) -> bool {
    match how {
        0 => name == of,
        1 => of.get(..name.len()).is_some_and(|start| start.eq_ignore_ascii_case(name)),
        2 => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_compared_as_told() {
        assert!(takes_place(0, "Body", "Body") && !takes_place(0, "body", "Body") && !takes_place(0, "Body", "Body2"));
        assert!(takes_place(1, "body", "Body2") && !takes_place(1, "Body2", "Body") && !takes_place(1, "leg", "Body"));
        assert!(takes_place(2, "a", "b") && !takes_place(255, "a", "a"));
    }

    #[test]
    fn only_opaque_materials_take_covers_by_themselves() {
        let material = |flags: u32, blend: u32, test: u32| {
            let mut entry = [0_u8; 340];
            for (at, value) in [(16, flags), (20, blend), (40, test)] {
                entry[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
            standard_takes_covers(&entry).unwrap()
        };
        assert!(material(0, 0, 0) && material(4, 2, 7));
        assert!(!material(0, 0, 1) && !material(0, 1, 0));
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
