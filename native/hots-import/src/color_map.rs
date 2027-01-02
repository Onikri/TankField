//! The "Color map texture" of the game: a 16x16x16 table the tone mapping pass
//! looks its result up in. The light of the map writes it (`Colorization...`
//! parameters, `Colorize`, `Variations`), so it is the map's colour grading.
//!
//! Port of the engine: `0x12d10d0` fills the cells, `0x12d0770` computes one
//! colour, `0x12d1720` / `0x12d1570` / `0x12d1670` go between RGB and HSL.
//! Constants are the ones in the image of Base98785. Checked against the
//! engine's own function on random parameters and against the table in the
//! captured frames, byte for byte.

/// Cells along one side of the table.
pub const COLOR_MAP_SIZE: u32 = 16;

/// `SLightInfo.Variations`: `Command` in the order of the engine's names.
pub const VARIATION_COMMANDS: [&str; 10] = [
    "MoreGreen",
    "MoreYellow",
    "MoreCyan",
    "MoreRed",
    "MoreBlue",
    "MoreMagenta",
    "Lighter",
    "Darker",
    "LessSaturation",
    "MoreSaturation",
];

/// One step the light's author added to the grading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColorVariation {
    /// Index into [`VARIATION_COMMANDS`].
    pub command: u32,
    /// `Sensitivity`: how many times the step is taken.
    pub sensitivity: u32,
    /// 0 dark, 1 middle, 2 light colours. The last two commands ignore it.
    pub region: u32,
}

/// What the light says about colours.
#[derive(Debug, Clone, PartialEq)]
pub struct ColorMapParameters {
    pub input_low: f32,
    pub input_high: f32,
    pub input_gamma: f32,
    pub output_low: f32,
    pub output_high: f32,
    pub brightness: f32,
    pub contrast: f32,
    pub hue: f32,
    pub saturation: f32,
    pub lightness: f32,
    pub blend: f32,
    /// Colour everything with `hue` and `saturation` by the share `blend`
    /// instead of shifting the colours by them.
    pub colorize: bool,
    pub variations: Vec<ColorVariation>,
}

impl Default for ColorMapParameters {
    /// The constructor `0x11ac9b0`.
    fn default() -> Self {
        Self {
            input_low: 0.0,
            input_high: 1.0,
            input_gamma: 1.0,
            output_low: 0.0,
            output_high: 1.0,
            brightness: 1.0,
            contrast: 1.0,
            hue: 0.0,
            saturation: 0.0,
            lightness: 0.0,
            blend: 0.5,
            colorize: false,
            variations: Vec::new(),
        }
    }
}

const THIRD: f32 = 1.0 / 3.0;
const SIXTH: f32 = 1.0 / 6.0;

impl ColorMapParameters {
    /// The table as RGBA8, red fastest, then green, then blue.
    pub fn table(&self) -> Vec<u8> {
        let step = 256 / COLOR_MAP_SIZE;
        let axis = |cell: u32| (cell * step) as f32 * (1.0 / 255.0);
        let mut table = Vec::with_capacity(4 * (COLOR_MAP_SIZE as usize).pow(3));
        for blue in 0..COLOR_MAP_SIZE {
            for green in 0..COLOR_MAP_SIZE {
                for red in 0..COLOR_MAP_SIZE {
                    let color = self.color([axis(red), axis(green), axis(blue)]);
                    table.extend(color.map(byte));
                    table.push(255);
                }
            }
        }
        table
    }

    /// `0x12d0770`.
    pub fn color(&self, [r, g, b]: [f32; 3]) -> [f32; 3] {
        let (mut hue, mut saturation, lightness) = hsl(r, g, b);
        let level = clamp((lightness - self.input_low) / (self.input_high - self.input_low));
        let gamma = self.input_gamma;
        let exponent = if gamma < 1.0 {
            (1.0 - gamma) * 9.0 + 1.0
        } else if gamma > 1.0 {
            1.0 - (gamma - 1.0) * 0.111_111_11
        } else {
            1.0
        };
        let level = level.powf(exponent) * (self.output_high - self.output_low) + self.output_low;
        let mut lightness = (level * self.brightness).powf(self.contrast);
        if !self.colorize {
            lightness += self.lightness;
            hue += self.hue;
            saturation += self.saturation;
        }
        if hue < 0.0 {
            hue = -hue;
        }
        let saturation = clamp(saturation);
        let lightness = clamp(lightness);
        let mut color = rgb(hue.fract(), saturation, lightness);
        if self.colorize {
            let lightness = (lightness + self.lightness).max(0.0).min(1.0);
            let own = rgb_unchecked(self.hue, self.saturation, lightness);
            color = mix(color, own, self.blend);
        }
        for variation in &self.variations {
            for _ in 0..variation.sensitivity {
                color = vary(color, variation, lightness);
            }
        }
        color.map(|value| value.max(0.0).min(1.0))
    }
}

/// One step of a variation: 5% of the way to the colour the command names, by
/// the weight of the region the lightness `level` lies in.
fn vary(color: [f32; 3], variation: &ColorVariation, level: f32) -> [f32; 3] {
    const HUES: [f32; 6] = [THIRD, SIXTH, 0.5, 0.0, 2.0 / 3.0, 5.0 / 6.0];
    let (hue, saturation, lightness) = hsl(color[0], color[1], color[2]);
    let (target, share) = match variation.command {
        command @ 0..=5 => {
            let hue = HUES[command as usize];
            let high = if lightness < 0.5 {
                lightness * 1.5
            } else {
                lightness + 0.5 - lightness * 0.5
            };
            (wheel(lightness * 2.0 - high, high, hue), 0.05)
        }
        6 if saturation == 0.0 => ([1.0; 3], 0.05),
        6 => {
            let high = saturation + 1.0 - saturation;
            (wheel(2.0 - high, high, hue), 0.05)
        }
        7 if saturation == 0.0 => ([0.0; 3], 0.05),
        7 => (wheel(-0.0, 0.0, hue), 0.05),
        8 => ([lightness; 3], 0.05),
        9 => {
            let high = if lightness < 0.5 { lightness * 2.0 } else { lightness + 1.0 - lightness };
            (wheel(lightness * 2.0 - high, high, hue), 0.05)
        }
        _ => ([0.0; 3], 0.0),
    };
    let weight = match (variation.command, variation.region) {
        (8 | 9, _) => 1.0,
        (_, 0) => fall(level, 0.3, 0.5),
        (_, 1) if level < 0.15 => 0.0,
        (_, 1) if level < 0.35 => (level - 0.35) * (level - 0.35) * 25.0,
        (_, 1) => fall(level, 0.65, 0.85),
        (_, 2) if level > 0.7 => 1.0,
        (_, 2) if level > 0.5 => (level - 0.5) * (level - 0.5) * 25.0,
        _ => 0.0,
    };
    mix(color, mix(color, target, share), weight)
}

/// 1 up to `from`, 0 from `to` on.
fn fall(level: f32, from: f32, to: f32) -> f32 {
    if level < from {
        1.0
    } else if level >= to {
        0.0
    } else {
        1.0 - (level - from) * (level - from) * 25.0
    }
}

fn mix(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    std::array::from_fn(|i| from[i] * (1.0 - share) + to[i] * share)
}

fn clamp(value: f32) -> f32 {
    if value >= 0.0 {
        value.min(1.0)
    } else {
        0.0
    }
}

/// `0x12d1720`.
fn hsl(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let low = r.min(g).min(b);
    let high = r.max(g).max(b);
    let sum = high + low;
    let range = high - low;
    let lightness = sum * 0.5;
    if range == 0.0 {
        return (0.0, 0.0, lightness);
    }
    let saturation = if lightness >= 0.5 { range / (2.0 - high - low) } else { range / sum };
    let scale = 1.0 / range;
    let sector = if r == high {
        (g - b) * scale
    } else if g == high {
        (b - r) * scale + 2.0
    } else {
        (r - g) * scale + 4.0
    };
    let mut hue = sector * SIXTH;
    while hue < 0.0 {
        hue += 1.0;
    }
    while hue > 1.0 {
        hue -= 1.0;
    }
    (hue, saturation, lightness)
}

/// `0x12d1570`.
fn rgb(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    if saturation == 0.0 {
        return [lightness; 3];
    }
    rgb_unchecked(hue, saturation, lightness)
}

fn rgb_unchecked(hue: f32, saturation: f32, lightness: f32) -> [f32; 3] {
    let high = if lightness >= 0.5 {
        saturation + lightness - saturation * lightness
    } else {
        (saturation + 1.0) * lightness
    };
    wheel(lightness + lightness - high, high, hue)
}

fn wheel(low: f32, high: f32, hue: f32) -> [f32; 3] {
    [hue + THIRD, hue, hue - THIRD].map(|hue| channel(low, high, hue))
}

/// `0x12d1670`.
fn channel(low: f32, high: f32, mut hue: f32) -> f32 {
    while hue < 0.0 {
        hue += 1.0;
    }
    while hue > 1.0 {
        hue -= 1.0;
    }
    if hue * 6.0 < 1.0 {
        (high - low) * 6.0 * hue + low
    } else if hue * 2.0 < 1.0 {
        high
    } else if hue * 3.0 < 2.0 {
        (2.0 / 3.0 - hue) * (high - low) * 6.0 + low
    } else {
        low
    }
}

/// `0x12d10d0` rounds half up.
fn byte(value: f32) -> u8 {
    let value = value * 255.0;
    let whole = value.floor();
    (if value - whole >= 0.5 { value.ceil() } else { whole }) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The table of the captured frames (`big_98785_01`, `s1_cursed_hollow`):
    /// their lights set `ColorizationInputHigh` 0.975.
    #[test]
    fn grey_diagonal_of_the_captured_frames() {
        let light = ColorMapParameters { input_high: 0.975, blend: 0.0, colorize: true, ..Default::default() };
        let table = light.table();
        let diagonal: Vec<u8> = (0..16).map(|cell| table[4 * (cell * (1 + 16 + 256))]).collect();
        assert_eq!(diagonal, [0, 16, 33, 49, 66, 82, 98, 115, 131, 148, 164, 181, 197, 213, 230, 246]);
    }

    #[test]
    fn the_constructor_leaves_colours_alone() {
        let table = ColorMapParameters::default().table();
        for (index, texel) in table.chunks_exact(4).enumerate() {
            let cell = [index % 16, index / 16 % 16, index / 256].map(|cell| (cell * 16) as u8);
            assert_eq!(&texel[..3], &cell);
        }
    }

    /// `COLOR_MAP_ORACLE`: file of "parameters, table" lines the engine's own
    /// function wrote (`decomp/scripts/renderdoc/color_map_oracle.py`).
    #[test]
    fn agrees_with_the_engine() {
        let Ok(path) = std::env::var("COLOR_MAP_ORACLE") else {
            eprintln!("skipped: COLOR_MAP_ORACLE is not set");
            return;
        };
        let text = std::fs::read_to_string(path).unwrap();
        let (mut texels, mut different, mut worst) = (0, 0, 0);
        for line in text.lines() {
            let (light, table) = line.split_once('|').unwrap();
            let light: Vec<u32> = light.split_whitespace().map(|word| word.parse().unwrap()).collect();
            let float = |index: usize| f32::from_bits(light[index]);
            let parameters = ColorMapParameters {
                input_low: float(0),
                input_high: float(1),
                input_gamma: float(2),
                output_low: float(3),
                output_high: float(4),
                brightness: float(5),
                contrast: float(6),
                hue: float(7),
                saturation: float(8),
                lightness: float(9),
                blend: float(10),
                colorize: light[11] != 0,
                variations: light[12..]
                    .chunks_exact(3)
                    .map(|v| ColorVariation { command: v[0], sensitivity: v[1], region: v[2] })
                    .collect(),
            };
            let engine: Vec<u8> = table.split_whitespace().map(|word| word.parse().unwrap()).collect();
            let own = parameters.table();
            for (own, engine) in own.chunks_exact(4).zip(engine.chunks_exact(3)) {
                texels += 1;
                let off = (0..3).map(|i| own[i].abs_diff(engine[i])).max().unwrap();
                different += usize::from(off != 0);
                worst = worst.max(off);
            }
        }
        eprintln!("{texels} cells, {different} different, worst by {worst}");
        assert!(texels > 0);
        assert_eq!(different, 0);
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
