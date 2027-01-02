//! Where everything lies. The numbers are places of the user's picture laid flat (`at`), read off it by eye: that is all this map takes from there.
use super::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Zone { Outside, Water, Base, Road, Open, Forest }

/// x, y and half the width, all in thousandths of the ground's side.
type Dot = [f32; 3];

/// The river, from the west edge to the east one; the border of the two countries runs along it.
const RIVER: &[Dot] = &[
    [-170.0, 262.0, 14.0], [0.0, 262.0, 14.0], [90.0, 278.0, 17.0], [163.0, 282.0, 17.0], [225.0, 290.0, 24.0], [285.0, 300.0, 46.0], [340.0, 325.0, 58.0],
    [385.0, 362.0, 42.0], [425.0, 408.0, 36.0], [470.0, 455.0, 34.0], [540.0, 510.0, 34.0], [600.0, 553.0, 40.0], [650.0, 600.0, 56.0], [690.0, 625.0, 58.0],
    [735.0, 632.0, 36.0], [790.0, 640.0, 20.0], [848.0, 636.0, 17.0], [920.0, 625.0, 17.0], [1000.0, 625.0, 14.0], [1170.0, 625.0, 14.0],
];
/// The streams: the northern one with its lake along the edge, the southern one with its own.
const STREAMS: &[&[Dot]] = &[
    &[[215.0, 18.0, 12.0], [255.0, 34.0, 24.0], [300.0, 26.0, 26.0], [350.0, 20.0, 26.0], [400.0, 22.0, 28.0], [450.0, 28.0, 24.0], [520.0, 42.0, 24.0], [560.0, 38.0, 22.0], [600.0, 38.0, 12.0]],
    &[[398.0, 30.0, 22.0], [396.0, 90.0, 16.0], [394.0, 140.0, 17.0], [410.0, 176.0, 18.0], [452.0, 192.0, 17.0], [490.0, 215.0, 17.0], [505.0, 252.0, 18.0], [498.0, 290.0, 16.0]],
    &[[350.0, 958.0, 14.0], [400.0, 946.0, 26.0], [460.0, 966.0, 27.0], [520.0, 966.0, 28.0], [600.0, 966.0, 28.0], [680.0, 966.0, 28.0], [760.0, 964.0, 26.0], [815.0, 968.0, 20.0], [862.0, 988.0, 12.0]],
    &[[470.0, 646.0, 18.0], [468.0, 690.0, 20.0], [492.0, 726.0, 20.0], [540.0, 750.0, 19.0], [570.0, 785.0, 18.0], [576.0, 845.0, 17.0], [586.0, 900.0, 18.0], [606.0, 950.0, 22.0]],
];
/// The three lanes, from the south-western base to the north-eastern one.
pub(super) const LANES: [&[Dot]; 3] = [
    &[[150.0, 690.0, 20.0], [137.0, 640.0, 20.0], [140.0, 580.0, 21.0], [145.0, 500.0, 20.0], [157.0, 430.0, 19.0], [152.0, 370.0, 19.0], [161.0, 320.0, 22.0], [163.0, 255.0, 22.0], [160.0, 195.0, 19.0],
      [172.0, 145.0, 19.0], [215.0, 124.0, 19.0], [310.0, 124.0, 18.0], [395.0, 118.0, 20.0], [480.0, 124.0, 19.0], [560.0, 126.0, 19.0], [632.0, 126.0, 21.0], [690.0, 140.0, 20.0]],
    &[[225.0, 720.0, 20.0], [272.0, 668.0, 23.0], [325.0, 618.0, 19.0], [355.0, 575.0, 19.0], [400.0, 540.0, 18.0], [432.0, 500.0, 20.0], [466.0, 458.0, 21.0], [505.0, 424.0, 20.0], [550.0, 388.0, 19.0],
      [595.0, 352.0, 19.0], [632.0, 322.0, 19.0], [665.0, 285.0, 22.0], [695.0, 262.0, 21.0], [745.0, 222.0, 20.0]],
    &[[245.0, 818.0, 20.0], [303.0, 836.0, 24.0], [360.0, 838.0, 21.0], [430.0, 848.0, 18.0], [510.0, 850.0, 18.0], [576.0, 848.0, 20.0], [640.0, 848.0, 18.0], [705.0, 842.0, 17.0], [775.0, 832.0, 17.0],
      [826.0, 808.0, 17.0], [846.0, 762.0, 18.0], [850.0, 700.0, 18.0], [848.0, 636.0, 21.0], [850.0, 580.0, 20.0], [842.0, 520.0, 19.0], [832.0, 460.0, 19.0], [830.0, 390.0, 20.0], [826.0, 320.0, 22.0], [822.0, 262.0, 20.0]],
];
/// The paths of the woods and the clearings at their ends (a single dot is a round place).
const PATHS: &[&[Dot]] = &[
    // the living country, west of the diagonal
    &[[62.0, 455.0, 12.0], [66.0, 500.0, 13.0], [85.0, 527.0, 14.0], [140.0, 525.0, 13.0]],
    &[[72.0, 525.0, 11.0], [45.0, 560.0, 11.0], [66.0, 598.0, 11.0], [78.0, 616.0, 9.0]],
    &[[57.0, 422.0, 26.0]],
    &[[64.0, 415.0, 14.0], [70.0, 380.0, 12.0], [62.0, 348.0, 12.0], [92.0, 345.0, 11.0], [152.0, 362.0, 12.0]],
    &[[76.0, 420.0, 11.0], [110.0, 416.0, 11.0], [155.0, 412.0, 12.0]],
    &[[158.0, 425.0, 12.0], [200.0, 436.0, 12.0], [236.0, 432.0, 13.0], [252.0, 412.0, 14.0], [228.0, 386.0, 13.0], [207.0, 366.0, 11.0]],
    &[[228.0, 386.0, 12.0], [242.0, 362.0, 11.0], [250.0, 340.0, 12.0], [262.0, 322.0, 12.0]],
    &[[252.0, 412.0, 13.0], [280.0, 408.0, 12.0], [288.0, 386.0, 13.0]],
    &[[262.0, 418.0, 13.0], [292.0, 450.0, 12.0], [345.0, 461.0, 13.0], [394.0, 446.0, 15.0], [412.0, 478.0, 13.0], [432.0, 502.0, 15.0]],
    &[[236.0, 432.0, 12.0], [226.0, 476.0, 12.0], [217.0, 528.0, 13.0], [206.0, 566.0, 13.0], [148.0, 568.0, 13.0]],
    &[[250.0, 440.0, 11.0], [272.0, 480.0, 11.0], [300.0, 520.0, 13.0], [328.0, 566.0, 14.0], [345.0, 582.0, 14.0]],
    &[[332.0, 462.0, 11.0], [340.0, 520.0, 11.0], [352.0, 566.0, 12.0]],
    // the living country, between the middle and the stream
    &[[350.0, 585.0, 13.0], [366.0, 622.0, 13.0], [384.0, 650.0, 14.0], [392.0, 682.0, 14.0], [350.0, 676.0, 13.0], [302.0, 652.0, 13.0]],
    &[[436.0, 512.0, 13.0], [440.0, 574.0, 13.0], [412.0, 612.0, 13.0], [384.0, 645.0, 13.0]],
    &[[442.0, 570.0, 12.0], [446.0, 640.0, 11.0], [430.0, 676.0, 12.0], [440.0, 734.0, 12.0]],
    &[[440.0, 532.0, 13.0], [480.0, 552.0, 14.0], [520.0, 555.0, 21.0], [520.0, 588.0, 13.0], [545.0, 618.0, 13.0], [566.0, 650.0, 13.0], [560.0, 684.0, 13.0], [520.0, 690.0, 16.0], [506.0, 652.0, 11.0], [528.0, 604.0, 12.0]],
    &[[392.0, 682.0, 13.0], [404.0, 712.0, 12.0], [404.0, 744.0, 15.0], [442.0, 742.0, 14.0], [456.0, 786.0, 13.0], [456.0, 848.0, 12.0]],
    &[[352.0, 780.0, 11.0], [370.0, 804.0, 11.0], [356.0, 832.0, 12.0]],
    &[[416.0, 852.0, 12.0], [426.0, 892.0, 12.0], [482.0, 906.0, 13.0], [540.0, 896.0, 13.0], [530.0, 855.0, 11.0]],
    &[[540.0, 896.0, 12.0], [549.0, 934.0, 12.0]],
    &[[338.0, 850.0, 11.0], [342.0, 888.0, 12.0], [360.0, 922.0, 18.0]],
    // the living country, east of the stream
    &[[560.0, 690.0, 13.0], [596.0, 708.0, 16.0], [634.0, 738.0, 18.0], [640.0, 782.0, 14.0], [634.0, 826.0, 15.0], [640.0, 848.0, 14.0]],
    &[[645.0, 742.0, 14.0], [705.0, 752.0, 15.0], [765.0, 760.0, 14.0], [845.0, 757.0, 13.0]],
    &[[702.0, 745.0, 13.0], [716.0, 706.0, 16.0], [764.0, 692.0, 16.0], [778.0, 722.0, 13.0], [796.0, 756.0, 12.0]],
    &[[598.0, 712.0, 13.0], [580.0, 740.0, 12.0], [570.0, 760.0, 12.0]],
    &[[850.0, 746.0, 13.0], [892.0, 744.0, 13.0], [926.0, 766.0, 15.0]],
    &[[960.0, 764.0, 40.0]],
    &[[965.0, 735.0, 13.0], [976.0, 692.0, 13.0], [972.0, 648.0, 14.0]],
    &[[842.0, 802.0, 12.0], [862.0, 846.0, 13.0], [902.0, 868.0, 15.0], [935.0, 850.0, 24.0], [986.0, 828.0, 15.0], [972.0, 795.0, 13.0]],
    &[[935.0, 862.0, 14.0], [936.0, 905.0, 13.0], [950.0, 950.0, 25.0]],
    &[[904.0, 872.0, 13.0], [920.0, 908.0, 13.0], [936.0, 925.0, 12.0]],
    &[[655.0, 850.0, 13.0], [654.0, 890.0, 16.0], [655.0, 930.0, 19.0]],
    &[[694.0, 845.0, 11.0], [708.0, 880.0, 12.0], [765.0, 896.0, 14.0], [830.0, 910.0, 13.0], [868.0, 944.0, 14.0], [860.0, 975.0, 14.0]],
    &[[765.0, 900.0, 14.0], [764.0, 940.0, 15.0]],
    // the dead country, west of the stream
    &[[90.0, 208.0, 36.0]],
    &[[120.0, 218.0, 13.0], [160.0, 232.0, 13.0]],
    &[[92.0, 175.0, 13.0], [96.0, 118.0, 13.0], [100.0, 72.0, 22.0]],
    &[[112.0, 60.0, 12.0], [120.0, 22.0, 21.0]],
    &[[96.0, 116.0, 12.0], [165.0, 128.0, 12.0]],
    &[[162.0, 238.0, 12.0], [215.0, 240.0, 12.0], [272.0, 226.0, 12.0], [330.0, 220.0, 13.0], [370.0, 204.0, 13.0], [362.0, 160.0, 12.0], [345.0, 126.0, 12.0]],
    &[[306.0, 128.0, 11.0], [300.0, 172.0, 12.0], [284.0, 222.0, 12.0]],
    &[[196.0, 126.0, 11.0], [205.0, 180.0, 11.0], [192.0, 236.0, 11.0]],
    &[[372.0, 208.0, 13.0], [390.0, 246.0, 14.0], [420.0, 276.0, 14.0], [462.0, 278.0, 14.0], [468.0, 246.0, 12.0], [436.0, 226.0, 12.0], [392.0, 232.0, 12.0]],
    &[[420.0, 280.0, 13.0], [398.0, 300.0, 13.0], [385.0, 312.0, 13.0]],
    &[[246.0, 236.0, 11.0], [272.0, 262.0, 13.0]],
    // the dead country, east of the stream
    &[[508.0, 128.0, 12.0], [534.0, 164.0, 13.0], [532.0, 204.0, 14.0], [545.0, 250.0, 15.0], [528.0, 290.0, 12.0], [500.0, 330.0, 13.0]],
    &[[538.0, 212.0, 13.0], [590.0, 214.0, 13.0], [612.0, 190.0, 13.0], [610.0, 140.0, 14.0]],
    &[[590.0, 214.0, 12.0], [572.0, 254.0, 13.0], [560.0, 300.0, 13.0], [592.0, 344.0, 13.0]],
    &[[606.0, 206.0, 13.0], [638.0, 246.0, 13.0], [656.0, 285.0, 14.0]],
    &[[500.0, 422.0, 13.0], [480.0, 380.0, 13.0], [462.0, 336.0, 15.0], [505.0, 334.0, 13.0], [556.0, 362.0, 13.0], [590.0, 356.0, 13.0]],
    &[[462.0, 336.0, 14.0], [462.0, 312.0, 13.0]],
    &[[452.0, 384.0, 13.0], [478.0, 384.0, 12.0]],
    &[[590.0, 362.0, 13.0], [584.0, 402.0, 13.0], [560.0, 440.0, 13.0], [554.0, 490.0, 15.0]],
    &[[606.0, 352.0, 13.0], [642.0, 356.0, 13.0], [654.0, 396.0, 13.0], [662.0, 442.0, 14.0], [650.0, 500.0, 14.0], [634.0, 545.0, 15.0]],
    &[[648.0, 380.0, 12.0], [700.0, 378.0, 13.0], [742.0, 350.0, 13.0], [806.0, 336.0, 14.0]],
    &[[700.0, 380.0, 12.0], [692.0, 412.0, 12.0], [722.0, 436.0, 13.0], [704.0, 474.0, 13.0], [752.0, 482.0, 13.0], [774.0, 440.0, 12.0], [760.0, 396.0, 12.0], [748.0, 356.0, 12.0]],
    &[[662.0, 442.0, 12.0], [712.0, 444.0, 12.0]],
    &[[752.0, 482.0, 13.0], [738.0, 520.0, 13.0], [736.0, 575.0, 15.0]],
    &[[762.0, 470.0, 12.0], [832.0, 474.0, 12.0]],
    &[[836.0, 442.0, 13.0], [872.0, 438.0, 13.0], [902.0, 402.0, 13.0], [934.0, 404.0, 13.0], [944.0, 450.0, 13.0], [955.0, 500.0, 27.0]],
    &[[846.0, 505.0, 13.0], [892.0, 524.0, 13.0], [940.0, 512.0, 13.0]],
    &[[900.0, 400.0, 12.0], [935.0, 362.0, 13.0], [905.0, 340.0, 12.0]],
];
/// The two bases, each with the fountain's place behind the inner wall.
const BASES: [&[P]; 2] = [
    &[[106.0, 634.0], [178.0, 632.0], [205.0, 648.0], [238.0, 664.0], [282.0, 706.0], [296.0, 760.0], [299.0, 886.0], [140.0, 890.0], [62.0, 902.0], [22.0, 880.0], [14.0, 815.0], [56.0, 780.0], [92.0, 742.0], [94.0, 684.0]],
    &[[640.0, 58.0], [800.0, 56.0], [900.0, 40.0], [975.0, 62.0], [984.0, 130.0], [978.0, 220.0], [905.0, 240.0], [890.0, 262.0], [886.0, 311.0], [800.0, 311.0], [745.0, 298.0], [704.0, 270.0], [668.0, 232.0], [642.0, 186.0]],
];
/// The walls: around the bases, with the gates' gaps left out, and the inner ones before the fountains.
pub(super) const WALLS: [&[&[P]]; 2] = [
    &[&[[76.0, 640.0], [112.0, 632.0]], &[[165.0, 632.0], [205.0, 646.0], [240.0, 657.0]], &[[287.0, 700.0], [300.0, 760.0], [302.0, 808.0]], &[[303.0, 866.0], [300.0, 892.0], [240.0, 894.0], [140.0, 896.0]], &[[98.0, 800.0], [120.0, 818.0], [136.0, 840.0], [138.0, 890.0]]],
    &[&[[634.0, 52.0], [633.0, 98.0]], &[[634.0, 155.0], [641.0, 190.0], [663.0, 236.0]], &[[712.0, 281.0], [748.0, 304.0], [795.0, 315.0]], &[[856.0, 316.0], [892.0, 314.0], [896.0, 262.0]], &[[806.0, 60.0], [842.0, 108.0]], &[[870.0, 150.0], [888.0, 200.0], [892.0, 256.0]]],
];
/// The two stone pits in the river: the middle, the ring's radius, and which way it is open, a quarter being a quarter of a turn from east.
pub(super) const PITS: [([f32; 3], f32); 2] = [([326.0, 318.0, 37.0], -0.75), ([670.0, 625.0, 37.0], 0.85)];
/// Ponds nobody walks through.
const PONDS: &[Dot] = &[[172.0, 594.0, 10.0], [385.0, 884.0, 12.0], [328.0, 908.0, 9.0], [243.0, 498.0, 9.0], [530.0, 658.0, 7.0]];

fn smooth(dots: &[Dot]) -> Vec<Dot> {
    const PARTS: usize = 6;
    let place = |d: Dot| { let [x, y] = at(d[0], d[1]); [x, y, d[2] * 0.18] };
    let dots: Vec<Dot> = dots.iter().map(|d| place(*d)).collect();
    let mut out = Vec::new();
    for i in 0..dots.len().saturating_sub(1) {
        // Catmull and Rom's curve through the dots.
        let get = |k: isize| dots[(i as isize + k).clamp(0, dots.len() as isize - 1) as usize];
        let (a, b, c, d) = (get(-1), get(0), get(1), get(2));
        for part in 0..PARTS {
            let t = part as f32 / PARTS as f32;
            out.push([0, 1, 2].map(|k| {
                0.5 * (2.0 * b[k] + (c[k] - a[k]) * t + (2.0 * a[k] - 5.0 * b[k] + 4.0 * c[k] - d[k]) * t * t + (3.0 * b[k] - a[k] - 3.0 * c[k] + d[k]) * t * t * t)
            }));
        }
    }
    out.push(dots[dots.len() - 1]);
    out
}
/// How far a point is from the nearest line's edge, below 0 inside.
pub(super) fn from_lines(lines: &[Vec<Dot>], p: P) -> f32 {
    let mut best = f32::MAX;
    for line in lines {
        if let [one] = line[..] { best = best.min((p[0] - one[0]).hypot(p[1] - one[1]) - one[2]) }
        for s in line.windows(2) {
            let (a, b) = (s[0], s[1]);
            let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
            let t = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1e-6)).clamp(0.0, 1.0);
            best = best.min((q[0] - d[0] * t).hypot(q[1] - d[1] * t) - (a[2] + (b[2] - a[2]) * t));
        }
    }
    best
}
fn from_shape(shape: &[P], p: P) -> f32 {
    let (mut best, mut inside) = (f32::MAX, false);
    for i in 0..shape.len() {
        let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
        let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let t = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1])).clamp(0.0, 1.0);
        best = best.min((q[0] - d[0] * t).hypot(q[1] - d[1] * t));
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) { inside = !inside }
    }
    if inside { -best } else { best }
}

/// A number from 0 to 1 that belongs to a place.
pub(super) fn chance(x: i32, y: i32, salt: u32) -> f32 {
    let mut n = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77) ^ salt.wrapping_mul(0xc2b2_ae3d);
    n = (n ^ n >> 15).wrapping_mul(0x2c1b_3c6d);
    n = (n ^ n >> 12).wrapping_mul(0x297a_2d39);
    (n ^ n >> 15) as f32 / u32::MAX as f32
}
/// Waves from -1 to 1, `size` cells long.
pub(super) fn waves(p: P, size: f32, salt: u32) -> f32 {
    let [x, y] = p.map(|v| v / size);
    let (ix, iy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy) = (ease(x - ix), ease(y - iy));
    let c = |dx: i32, dy: i32| chance(ix as i32 + dx, iy as i32 + dy, salt);
    let (low, high) = (c(0, 0) + (c(1, 0) - c(0, 0)) * fx, c(0, 1) + (c(1, 1) - c(0, 1)) * fx);
    (low + (high - low) * fy) * 2.0 - 1.0
}
/// 0 at `from`, 1 at `to`.
pub(super) fn ramp(from: f32, to: f32, v: f32) -> f32 {
    let t = ((v - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A distance kept at every half cell: asked for by every point of the masks.
struct Grid(Vec<f32>);
const FINE: usize = 2;
const WIDE: usize = SIZE[0] as usize * FINE + 1;
impl Grid {
    fn new(f: impl Fn(P) -> f32) -> Self {
        let high = SIZE[1] as usize * FINE + 1;
        Grid((0..WIDE * high).map(|i| f([(i % WIDE) as f32 / FINE as f32, (i / WIDE) as f32 / FINE as f32])).collect())
    }
    fn get(&self, p: P) -> f32 {
        let [x, y] = [0, 1].map(|k| (p[k] * FINE as f32).clamp(0.0, (SIZE[k] as usize * FINE) as f32 - 0.001));
        let (i, fx, fy) = (y as usize * WIDE + x as usize, x.fract(), y.fract());
        let v = &self.0;
        (v[i] * (1.0 - fx) + v[i + 1] * fx) * (1.0 - fy) + (v[i + WIDE] * (1.0 - fx) + v[i + WIDE + 1] * fx) * fy
    }
}

pub struct Land {
    /// Flat and empty, to look at things.
    pub plain: bool,
    river: Vec<Dot>,
    water: Grid,
    ponds: Grid,
    road: Grid,
    path: Grid,
    /// The lanes without the places of the halls.
    lane: Grid,
    bases: [Grid; 2],
    walls: Grid,
    /// The lanes and paths themselves, for the steps at the water.
    ways: Vec<Vec<Dot>>,
    /// Whether nobody gets to the corners of a net two cells wide.
    shut: Vec<bool>,
}
/// The net of `Land::shut`: corners to a side.
const CORNERS: [usize; 2] = [SIZE[0] as usize / 2 + 1, SIZE[1] as usize / 2 + 1];
impl Land {
    pub fn new(plain: bool) -> Self {
        let lines = |all: &[&[Dot]]| all.iter().map(|l| smooth(l)).collect::<Vec<_>>();
        let grid = |all: Vec<Vec<Dot>>| Grid::new(move |p| from_lines(&all, p));
        let river = smooth(RIVER);
        let mut wet = lines(STREAMS);
        wet.push(river.clone());
        let walls = WALLS.iter().flat_map(|w| w.iter()).map(|w| w.iter().map(|p| { let [x, y] = at(p[0], p[1]); [x, y, 0.0] }).collect()).collect();
        let base = |n: usize| { let shape: Vec<P> = BASES[n].iter().map(|p| at(p[0], p[1])).collect(); Grid::new(move |p| from_shape(&shape, p)) };
        let mut land = Land {
            plain,
            river,
            water: grid(wet),
            ponds: grid(PONDS.iter().map(|d| smooth(&[*d])).collect()),
            road: grid([lines(&LANES), things::halls().map(|[x, y]| vec![[x, y, 6.0]]).collect()].concat()),
            path: grid(lines(PATHS)),
            lane: grid(lines(&LANES)),
            bases: [base(0), base(1)],
            walls: grid(walls),
            ways: [lines(&LANES), lines(PATHS)].concat(),
            shut: Vec::new(),
        };
        land.shut = land.net();
        land
    }
    /// The corners nobody gets to: the ones in the way, less the lone trees, and with all that lies cut off.
    fn net(&self) -> Vec<bool> {
        let [w, h] = CORNERS;
        let place = |i: usize| [(i % w * 2) as f32, (i / w * 2) as f32];
        let mut shut: Vec<bool> = (0..w * h).map(|i| self.in_the_way(place(i))).collect();
        if self.plain { return shut }
        // All corners that hang together with one, by the four or the eight around each.
        let around = |shut: &[bool], from: usize, eight: bool| {
            let (mut all, mut k) = (vec![from], 0);
            let mut seen = vec![false; w * h];
            seen[from] = true;
            while k < all.len() {
                let (x, y) = ((all[k] % w) as i32, (all[k] / w) as i32);
                k += 1;
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, 1), (1, -1), (-1, -1)].into_iter().take(if eight { 8 } else { 4 }) {
                    if x + dx < 0 || y + dy < 0 || x + dx >= w as i32 || y + dy >= h as i32 { continue }
                    let i = (y + dy) as usize * w + (x + dx) as usize;
                    if !seen[i] && shut[i] == shut[from] { seen[i] = true; all.push(i) }
                }
            }
            all
        };
        let [x, y] = things::start_of(0).map(|v| v as usize / 2);
        let open = around(&shut, y * w + x, false);
        shut.fill(true);
        open.iter().for_each(|i| shut[*i] = false);
        for i in 0..w * h {
            if !shut[i] || self.must_be_shut(place(i)) { continue }
            let group = around(&shut, i, true);
            if group.len() < 5 && !group.iter().any(|i| self.must_be_shut(place(*i))) { group.iter().for_each(|i| shut[*i] = false) }
        }
        shut
    }

    /// Whether a place belongs to the dead country: it lies north-east of the river's middle.
    pub fn dead(&self, p: P) -> bool { !self.plain && self.over_the_river(p) > 0.0 }
    /// How far north of the river's middle, in cells.
    pub fn over_the_river(&self, p: P) -> f32 {
        let i = self.river.partition_point(|d| d[0] < p[0]).clamp(1, self.river.len() - 1);
        let (a, b) = (self.river[i - 1], self.river[i]);
        p[1] - (a[1] + (b[1] - a[1]) * ((p[0] - a[0]) / (b[0] - a[0])).clamp(0.0, 1.0))
    }
    /// Cells beyond the edge of what one can walk on, below 0 inside. The edge isn't quite straight.
    pub fn outside(&self, p: P) -> f32 {
        let [x0, y0, x1, y1] = SQUARE.map(|v| v as f32);
        let far = (x0 - p[0]).max(p[0] - x1).max(y0 - p[1]).max(p[1] - y1);
        if self.plain { far } else { far + 1.5 + waves(p, 9.0, 1) * 1.5 }
    }
    pub fn water(&self, p: P) -> f32 { if self.plain { 99.0 } else { self.water.get(p) } }
    pub fn pond(&self, p: P) -> f32 { if self.plain { 99.0 } else { self.ponds.get(p) } }
    pub fn road(&self, p: P) -> f32 { if self.plain { 99.0 } else { self.road.get(p) } }
    pub fn path(&self, p: P) -> f32 { if self.plain { 99.0 } else { self.path.get(p) } }
    pub fn base(&self, p: P) -> f32 { if self.plain { -99.0 } else { self.bases[0].get(p).min(self.bases[1].get(p)) } }
    pub fn wall(&self, p: P) -> f32 { if self.plain { 99.0 } else { self.walls.get(p) } }
    pub(super) fn ways(&self) -> &[Vec<Dot>] { &self.ways }
    /// In the bases, the groups of trees, stones and spikes away from the ways, and the rows of them behind the walls.
    pub(super) fn solid(&self, p: P) -> bool {
        if self.plain || self.base(p) > 0.0 || self.road(p) < 1.5 || things::near_a_building(p) || things::to_the_fountain(p) < 4.0 { return false }
        self.behind_a_wall(p) || self.base(p) < -1.5 && waves(p, 7.0, 9) > 0.25
    }
    pub(super) fn behind_a_wall(&self, p: P) -> bool { self.base(p) < 0.0 && self.wall(p) < 2.6 }
    /// Cells to the nearest place without trees.
    pub fn open(&self, p: P) -> f32 { self.water(p).min(self.road(p) - 1.0).min(self.path(p) - 0.6).min(self.base(p)) }

    pub fn zone(&self, p: P) -> Zone {
        if self.outside(p) > 0.0 { Zone::Outside }
        else if self.water(p) < 0.0 || self.pond(p) < 0.0 { Zone::Water }
        else if self.road(p) < 0.0 || self.path(p) < 0.0 { Zone::Road }
        else if self.base(p) < 0.0 { Zone::Base }
        else if self.open(p) > 0.3 { Zone::Forest }
        else { Zone::Open }
    }
    fn must_be_shut(&self, p: P) -> bool { self.outside(p) > 0.0 || self.pond(p) < 0.6 || self.wall(p) < 1.0 || self.in_a_ring(p) }
    fn in_the_way(&self, p: P) -> bool { self.must_be_shut(p) || self.open(p) > 0.5 || self.solid(p) || self.on_the_rocks(p) }
    /// The dead country's banks: rocks but for the steps.
    pub(super) fn on_the_rocks(&self, p: P) -> bool {
        self.dead(p) && (0.0..2.1).contains(&self.water(p)) && self.outside(p) < 1.0 && self.road(p) > 1.4 && self.path(p) > 1.0 && self.base(p) > 1.5
    }
    /// Where nobody walks. The engine's mesh for it holds 4096 corners and 8192 triangles, the buildings' among them (0xa84220); from the one too many on every line
    /// is left out and one walks through everything. The game's own maps take 600 to 800. So this goes by a net of two cells, and its edges only run along the
    /// cells or across them at 45 degrees, which is all the layer's triangles can tell without a corner in every cell.
    pub fn blocked(&self, [x, y]: P) -> bool {
        let (x, y) = ((x / 2.0).clamp(0.0, CORNERS[0] as f32 - 1.001), (y / 2.0).clamp(0.0, CORNERS[1] as f32 - 1.001));
        let (i, u, v) = (y as usize * CORNERS[0] + x as usize, x.fract(), y.fract());
        // The four corners around, and how far the place is from each: 0.5 is the line between the middles of its two sides.
        let four = [(i, u + v), (i + 1, 1.0 - u + v), (i + CORNERS[0], u + 1.0 - v), (i + CORNERS[0] + 1, 2.0 - u - v)];
        let shut = four.map(|(i, _)| self.shut[i]);
        match shut.iter().filter(|s| **s).count() {
            0 => false,
            1 => (0..4).any(|k| shut[k] && four[k].1 < 0.5),
            2 if shut[0] == shut[1] => shut[usize::from(v > 0.5) * 2],
            2 if shut[0] == shut[2] => shut[usize::from(u > 0.5)],
            _ => (0..4).all(|k| shut[k] || four[k].1 > 0.5),
        }
    }
    /// The stones of the two pits.
    fn in_a_ring(&self, p: P) -> bool {
        !self.plain && PITS.iter().any(|([x, y, r], gap)| {
            let ([x, y], r) = (at(*x, *y), r * 0.18);
            let off = ((p[1] - y).atan2(p[0] - x) / std::f32::consts::FRAC_PI_2 - gap + 6.0).rem_euclid(4.0) - 2.0;
            ((p[0] - x).hypot(p[1] - y) - r).abs() < 1.6 && off.abs() > 0.45
        })
    }
    /// What nobody sees through.
    pub fn blind(&self, p: P) -> bool { self.outside(p) > 1.5 || self.open(p) > 1.5 }

    pub fn height(&self, p: P) -> f32 {
        if self.plain { return HEIGHT }
        // The bed is 1.5 cells deep; the banks take two and a half cells.
        // The floors of the two pits are just above the water.
        let floor = PITS.iter().map(|([x, y, r], _)| { let ([x, y], r) = (at(*x, *y), r * 0.18); ramp(r + 0.5, r - 2.5, (p[0] - x).hypot(p[1] - y)) }).fold(0.0, f32::max);
        let deep = ramp(1.0, -1.5, self.water(p)).max(ramp(0.8, -1.2, self.pond(p))) * (1.0 - 0.6 * floor);
        let ground = HEIGHT - deep * 1.5 + waves(p, 14.0, 2) * 0.12 * ramp(0.0, 4.0, self.water(p));
        let far = self.outside(p);
        if far <= 0.0 { return ground }
        let [x0, y0, x1, y1] = SQUARE.map(|v| v as f32);
        // How high the hills are on each side: walls of rock in the north, low in the south, from where one looks.
        let near = |d: f32| ramp(-12.0, 8.0, d);
        let sides = [(near(p[1] - y1), 18.0), (near(x0 - p[0]), 6.0 + 9.0 * ramp(50.0, 130.0, p[1])), (near(p[0] - x1), 9.0 + 8.0 * ramp(50.0, 160.0, p[1])), (near(y0 - p[1]), 3.5 + 3.5 * ramp(120.0, 190.0, p[0]))];
        let (sum, all) = sides.iter().fold((0.0, 0.0), |(s, a), (w, h)| (s + w * h, a + w));
        let peaks = 1.0 - waves(p, 11.0, 3).abs() * 1.2 + waves(p, 5.0, 4) * 0.35;
        ground + (ramp(0.0, 11.0, far) * sum / all.max(0.001) * (0.55 + 0.6 * peaks)).min(23.0)
    }
    pub fn slope(&self, p: P) -> f32 {
        let h = |dx: f32, dy: f32| self.height([p[0] + dx, p[1] + dy]);
        (h(0.5, 0.0) - h(-0.5, 0.0)).hypot(h(0.0, 0.5) - h(0.0, -0.5))
    }

    /// How much of each of the eight textures lies at a place, 1 together.
    pub fn ground(&self, p: P) -> [f32; 8] {
        let mut out = [0.0; 8];
        if self.plain { out[((p[0] / 6.0) as usize) % 8] = 1.0; return out }
        out[FLOOR] = 1.0;
        let mut lay = |what: usize, much: f32| { out.iter_mut().for_each(|v| *v *= 1.0 - much); out[what] += much };
        let rough = waves(p, 2.6, 5) * 0.7 + waves(p, 0.9, 6) * 0.35;
        let large = waves(p, 13.0, 7) + waves(p, 5.0, 8) * 0.4;
        let (water, road, lane, path, base, far) = (self.water(p), self.road(p), self.lane.get(p), self.path(p), self.base(p), self.outside(p));
        let dead = self.dead(p);
        lay(UNDER_TREES, ramp(0.2, 2.0, self.open(p) + rough) * 0.9);
        lay(UNDER_TREES, ramp(0.35, 0.9, large) * 0.6);
        // The first base's ground is grass, the more frosted the nearer the fountain; the second's is bare, and its red goes on into the country before it.
        let frost = ramp(46.0, 14.0, (p[0] - 40.0).hypot(p[1] - 52.0));
        lay(BASE, ramp(0.8, -1.0, base + rough) * if dead { 0.9 } else { (0.18 + 0.62 * frost + 0.12 * large).clamp(0.0, 0.9) });
        if dead { lay(BASE, 0.6 * ramp(240.0, 330.0, p[0] + p[1]) * ramp(-0.7, 0.5, large)) }
        // Grass goes on a little into what one can walk on.
        lay(PATH, ramp(-0.5, -1.2, path + rough));
        lay(PATH, ramp(-0.8, -1.6, lane + rough));
        lay(SLABS, ramp(-1.2, -2.0, road.max(-lane) + rough * 0.7) * 0.8);
        // Slabs: where the lanes leave the bases, and in stretches along them.
        lay(SLABS, ramp(-1.3, -2.0, lane + rough * 0.8) * ramp(0.1, 0.5, large + ramp(7.0, 1.0, base.abs()) * 1.2 - 0.25));
        lay(if dead { SLABS } else { FORD }, ramp(0.5, -0.8, lane + rough) * ramp(5.0, 2.5, water));
        lay(ROCK, ramp(0.30, 0.75, self.slope(p)) * ramp(0.0, 1.5, road.min(path)));
        lay(BED, ramp(0.2, -1.0, water + rough * 0.5));
        lay(BED, ramp(0.2, -0.8, self.pond(p) + rough * 0.5));
        if far > 0.0 {
            // The hills: rock where it is steep.
            lay(UNDER_TREES, ramp(0.0, 3.0, far + rough));
            if dead { lay(BASE, ramp(0.0, 5.0, far + rough) * 0.8) }
            lay(ROCK, ramp(0.25, 0.9, self.slope(p) + rough * 0.3) * if dead { 0.45 } else { 0.85 });
        }
        out
    }
    /// The baked brightness: shade under the trees and at the foot of the hills, dark at the end of the world.
    pub fn light(&self, p: P) -> f32 {
        if self.plain { return 1.0 }
        let woods = 1.0 - if self.dead(p) { 0.12 } else { 0.32 } * ramp(0.0, 3.0, self.open(p));
        woods * (1.0 - 0.55 * ramp(4.0, 28.0, self.outside(p)))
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
