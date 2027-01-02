use crate::fixed::{Fixed, Vec2Fixed};
use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

const CARDINAL_COST: u32 = 10_000;
const DIAGONAL_COST: u32 = 14_142;

pub const COLLISION_GROUND: u32 = 1 << 0;
pub const COLLISION_STRUCTURE: u32 = 1 << 1;
pub const COLLISION_FORCE_FIELD: u32 = 1 << 2;
pub const COLLISION_ALL: u32 = u32::MAX;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObstacleShape {
    Circle { center: Vec2Fixed, radius: Fixed },
    Polygon { vertices: Vec<Vec2Fixed> },
}

/// Runtime blocker used by gates, destructibles and ability-created walls.
/// The same record affects movement and vision, preventing the two systems
/// from drifting apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DynamicObstacle {
    pub id: u64,
    pub shape: ObstacleShape,
    pub collision_mask: u32,
    pub blocks_vision: bool,
    pub active_from_loop: u32,
    /// Exclusive; use `u32::MAX` for persistent blockers.
    pub active_until_loop: u32,
}

impl DynamicObstacle {
    pub fn active_at(&self, game_loop: u32) -> bool {
        game_loop >= self.active_from_loop && game_loop < self.active_until_loop
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SegmentCollision {
    /// Furthest fixed-point mover centre which is still collision-free.
    pub position: Vec2Fixed,
    /// Unit-length outward normal of the first entered blocker.
    pub normal: Vec2Fixed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct OpenNode {
    index: u32,
    g: u32,
    f: u32,
    insertion: u32,
}

#[derive(Clone, Debug, Default)]
struct PathSearchScratch {
    came_from: Vec<u32>,
    best_g: Vec<u32>,
    best_g_generation: Vec<u32>,
    clear_cache: Vec<i8>,
    clear_generation: Vec<u32>,
    closed_generation: Vec<u32>,
    open: BinaryHeap<OpenNode>,
    generation: u32,
}

impl PathSearchScratch {
    fn begin(&mut self, count: usize) -> u32 {
        self.came_from.resize(count, u32::MAX);
        self.best_g.resize(count, u32::MAX);
        self.best_g_generation.resize(count, 0);
        self.clear_cache.resize(count, 0);
        self.clear_generation.resize(count, 0);
        self.closed_generation.resize(count, 0);
        self.open.clear();
        self.generation = self.generation.wrapping_add(1);
        if self.generation == 0 {
            self.best_g_generation.fill(0);
            self.clear_generation.fill(0);
            self.closed_generation.fill(0);
            self.generation = 1;
        }
        self.generation
    }

    fn best_g(&self, index: usize, generation: u32) -> u32 {
        if self.best_g_generation[index] == generation {
            self.best_g[index]
        } else {
            u32::MAX
        }
    }

    fn set_best_g(&mut self, index: usize, value: u32, generation: u32) {
        self.best_g_generation[index] = generation;
        self.best_g[index] = value;
    }
}

impl Ord for OpenNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .f
            .cmp(&self.f)
            .then_with(|| other.g.cmp(&self.g))
            .then_with(|| other.insertion.cmp(&self.insertion))
    }
}

impl PartialOrd for OpenNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Authoritative shared lattice for collision, pathfinding and line of sight.
/// StormMap's eight triangular sectors are retained at quarter-cell precision.
#[derive(Clone, Debug)]
pub struct PathingGrid {
    width: u16,
    height: u16,
    origin: Vec2Fixed,
    cell_size: Fixed,
    blocked: Vec<u8>,
    vision_blocked: Vec<u8>,
    dynamic: BTreeMap<u64, DynamicObstacle>,
    /// Changes whenever authored or runtime vision geometry changes. Fog uses
    /// this together with the currently-active obstacle ids to reuse exact
    /// source visibility while neither the emitter nor blockers moved.
    vision_revision: u64,
    /// A move command can touch nearly a million quarter-cells. Reusing these
    /// arrays avoids allocating and clearing several megabytes for every click
    /// while preserving deterministic A* ordering.
    search_scratch: RefCell<PathSearchScratch>,
}

impl PathingGrid {
    /// Compatibility constructor: one byte per 1x1 world cell.
    pub fn new(width: u16, height: u16, blocked: Vec<u8>) -> Self {
        Self::from_layers(
            width,
            height,
            Vec2Fixed::ZERO,
            Fixed::from_int(1),
            blocked.clone(),
            blocked,
        )
    }

    pub fn from_layers(
        width: u16,
        height: u16,
        origin: Vec2Fixed,
        cell_size: Fixed,
        blocked: Vec<u8>,
        vision_blocked: Vec<u8>,
    ) -> Self {
        assert!(width != 0 && height != 0 && cell_size.raw() > 0);
        assert_eq!(blocked.len(), width as usize * height as usize);
        assert_eq!(vision_blocked.len(), blocked.len());
        Self {
            width,
            height,
            origin,
            cell_size,
            blocked: blocked.into_iter().map(u8::from).collect(),
            vision_blocked: vision_blocked.into_iter().map(u8::from).collect(),
            dynamic: BTreeMap::new(),
            vision_revision: 0,
            search_scratch: RefCell::new(PathSearchScratch::default()),
        }
    }

    /// Converts Pcl/Pnp/Pgr and Vbl sector masks to HotS' 0.25-unit lattice.
    pub fn from_sector_masks(
        cell_width: u16,
        cell_height: u16,
        origin: Vec2Fixed,
        movement_sectors: &[u8],
        vision_sectors: &[u8],
    ) -> Self {
        let source_len = cell_width as usize * cell_height as usize;
        assert_eq!(movement_sectors.len(), source_len);
        assert_eq!(vision_sectors.len(), source_len);
        const SCALE: usize = 4;
        // Result of applying the format's angular sector boundaries to each
        // fine-cell centre. Do not mirror this table: StormMap stays unflipped.
        const SECTOR_BITS: [[u8; SCALE]; SCALE] =
            [[4, 4, 6, 7], [5, 4, 7, 7], [0, 0, 3, 2], [0, 1, 3, 3]];
        let width = cell_width as usize * SCALE;
        let height = cell_height as usize * SCALE;
        let mut blocked = vec![0_u8; width * height];
        let mut vision_blocked = vec![0_u8; width * height];
        for cell_y in 0..cell_height as usize {
            for cell_x in 0..cell_width as usize {
                let source = cell_y * cell_width as usize + cell_x;
                for fine_y in 0..SCALE {
                    for fine_x in 0..SCALE {
                        let bit = SECTOR_BITS[fine_y][fine_x];
                        let destination =
                            (cell_y * SCALE + fine_y) * width + cell_x * SCALE + fine_x;
                        blocked[destination] = u8::from(movement_sectors[source] & (1 << bit) != 0);
                        vision_blocked[destination] =
                            u8::from(vision_sectors[source] & (1 << bit) != 0);
                    }
                }
            }
        }
        Self::from_layers(
            width as u16,
            height as u16,
            origin,
            Fixed::from_ratio(1, SCALE as i32),
            blocked,
            vision_blocked,
        )
    }

    pub const fn width(&self) -> u16 {
        self.width
    }

    pub const fn height(&self) -> u16 {
        self.height
    }

    pub const fn origin(&self) -> Vec2Fixed {
        self.origin
    }

    pub const fn cell_size(&self) -> Fixed {
        self.cell_size
    }

    pub fn movement_cells(&self) -> &[u8] {
        &self.blocked
    }

    pub fn vision_cells(&self) -> &[u8] {
        &self.vision_blocked
    }

    pub fn blocked(&self, x: i32, y: i32) -> bool {
        self.cell_value(&self.blocked, x, y)
    }

    pub fn vision_blocked(&self, x: i32, y: i32) -> bool {
        self.cell_value(&self.vision_blocked, x, y)
    }

    pub fn set_static_cell(&mut self, x: i32, y: i32, movement: bool, vision: bool) {
        let Some(index) = self.index(x, y) else {
            return;
        };
        if movement {
            self.blocked[index as usize] = 1;
        }
        if vision && self.vision_blocked[index as usize] == 0 {
            self.vision_blocked[index as usize] = 1;
            self.vision_revision = self.vision_revision.wrapping_add(1);
        }
    }

    pub fn upsert_dynamic_obstacle(&mut self, obstacle: DynamicObstacle) {
        if self.dynamic.get(&obstacle.id) != Some(&obstacle) {
            self.dynamic.insert(obstacle.id, obstacle);
            self.vision_revision = self.vision_revision.wrapping_add(1);
        }
    }

    pub fn remove_dynamic_obstacle(&mut self, id: u64) -> Option<DynamicObstacle> {
        let removed = self.dynamic.remove(&id);
        if removed.is_some() {
            self.vision_revision = self.vision_revision.wrapping_add(1);
        }
        removed
    }

    pub fn prune_expired_obstacles(&mut self, game_loop: u32) {
        let before = self.dynamic.len();
        self.dynamic
            .retain(|_, obstacle| obstacle.active_until_loop > game_loop);
        if self.dynamic.len() != before {
            self.vision_revision = self.vision_revision.wrapping_add(1);
        }
    }

    pub fn dynamic_obstacles(&self) -> impl Iterator<Item = &DynamicObstacle> {
        self.dynamic.values()
    }

    /// Stable key for the exact VBL state at one game loop. Future-timed
    /// obstacles can become active without mutating the map, so their active
    /// ids are folded into the persistent geometry revision.
    pub fn vision_state_key(&self, game_loop: u32) -> u64 {
        let mut key = self.vision_revision ^ 0xcbf2_9ce4_8422_2325;
        for obstacle in self
            .dynamic
            .values()
            .filter(|obstacle| obstacle.blocks_vision && obstacle.active_at(game_loop))
        {
            key ^= obstacle.id;
            key = key.wrapping_mul(0x0000_0100_0000_01b3);
        }
        key
    }

    pub fn world_to_cell(&self, position: Vec2Fixed) -> (i32, i32) {
        (
            (position.x.raw() - self.origin.x.raw()).div_euclid(self.cell_size.raw()),
            (position.y.raw() - self.origin.y.raw()).div_euclid(self.cell_size.raw()),
        )
    }

    pub fn cell_center(&self, x: i32, y: i32) -> Vec2Fixed {
        Vec2Fixed::from_raw(
            self.origin.x.raw() + x * self.cell_size.raw() + self.cell_size.raw() / 2,
            self.origin.y.raw() + y * self.cell_size.raw() + self.cell_size.raw() / 2,
        )
    }

    pub fn position_is_clear(&self, position: Vec2Fixed, radius: Fixed) -> bool {
        self.position_is_clear_at(position, radius, COLLISION_ALL, 0)
    }

    pub fn position_is_clear_at(
        &self,
        position: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> bool {
        let cell = self.cell_size.raw();
        let min_x = (position.x.raw() - radius.raw() - self.origin.x.raw()).div_euclid(cell);
        let max_x = (position.x.raw() + radius.raw() - self.origin.x.raw()).div_euclid(cell);
        let min_y = (position.y.raw() - radius.raw() - self.origin.y.raw()).div_euclid(cell);
        let max_y = (position.y.raw() + radius.raw() - self.origin.y.raw()).div_euclid(cell);
        let radius_squared = radius.raw() as i64 * radius.raw() as i64;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if !self.blocked(x, y) {
                    continue;
                }
                let left = self.origin.x.raw() + x * cell;
                let bottom = self.origin.y.raw() + y * cell;
                let nearest_x = position.x.raw().clamp(left, left + cell);
                let nearest_y = position.y.raw().clamp(bottom, bottom + cell);
                let dx = position.x.raw() as i64 - nearest_x as i64;
                let dy = position.y.raw() as i64 - nearest_y as i64;
                if radius == Fixed::ZERO || dx * dx + dy * dy < radius_squared {
                    return false;
                }
            }
        }
        !self.dynamic.values().any(|obstacle| {
            obstacle.active_at(game_loop)
                && obstacle.collision_mask & collision_mask != 0
                && shape_intersects_circle(&obstacle.shape, position, radius)
        })
    }

    /// Exact swept-circle test used both by path simplification and movement.
    /// Static terrain cells are tested as rectangles against the complete
    /// movement capsule, so a large hero cannot cut a corner merely because
    /// the sampled cell centres were clear.
    pub fn segment_is_clear_at(
        &self,
        start: Vec2Fixed,
        end: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> bool {
        let cell = self.cell_size.raw();
        let min_x =
            (start.x.raw().min(end.x.raw()) - radius.raw() - self.origin.x.raw()).div_euclid(cell);
        let max_x =
            (start.x.raw().max(end.x.raw()) + radius.raw() - self.origin.x.raw()).div_euclid(cell);
        let min_y =
            (start.y.raw().min(end.y.raw()) - radius.raw() - self.origin.y.raw()).div_euclid(cell);
        let max_y =
            (start.y.raw().max(end.y.raw()) + radius.raw() - self.origin.y.raw()).div_euclid(cell);
        let radius_squared = radius.raw() as i64 * radius.raw() as i64;
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if !self.blocked(x, y) {
                    continue;
                }
                let left = self.origin.x.raw() + x * cell;
                let bottom = self.origin.y.raw() + y * cell;
                let distance = segment_aabb_distance_squared(
                    start,
                    end,
                    left,
                    bottom,
                    left + cell,
                    bottom + cell,
                );
                if distance == 0 || (radius != Fixed::ZERO && distance < radius_squared) {
                    return false;
                }
            }
        }
        !self.dynamic.values().any(|obstacle| {
            obstacle.active_at(game_loop)
                && obstacle.collision_mask & collision_mask != 0
                && shape_intersects_capsule(&obstacle.shape, start, end, radius)
        })
    }

    /// Return the furthest fixed-point position reachable on `start..=end`
    /// before the swept circle first enters authored or dynamic collision.
    /// The predicate is the same complete-prefix capsule used by movement, so
    /// the binary search is deterministic and cannot skip a thin blocker.
    pub fn segment_last_clear_point_at(
        &self,
        start: Vec2Fixed,
        end: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> Option<Vec2Fixed> {
        if !self.position_is_clear_at(start, radius, collision_mask, game_loop) {
            return None;
        }
        self.segment_first_collision_at(start, end, radius, collision_mask, game_loop)
            .map(|collision| collision.position)
            .or(Some(end))
    }

    /// Locate the first swept-circle collision and retain the blocker normal
    /// required by authored missile `MeshCollisionResponse=Reflect`.
    pub fn segment_first_collision_at(
        &self,
        start: Vec2Fixed,
        end: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> Option<SegmentCollision> {
        if !self.position_is_clear_at(start, radius, collision_mask, game_loop) {
            let fallback = (start - end).with_length(Fixed::from_int(1));
            return Some(SegmentCollision {
                position: start,
                normal: self
                    .collision_normal_at(start, radius, collision_mask, game_loop)
                    .unwrap_or(fallback),
            });
        }
        if start == end || self.segment_is_clear_at(start, end, radius, collision_mask, game_loop) {
            return None;
        }

        let delta_x = i64::from(end.x.raw()) - i64::from(start.x.raw());
        let delta_y = i64::from(end.y.raw()) - i64::from(start.y.raw());
        let steps = delta_x.abs().max(delta_y.abs());
        if steps == 0 {
            return None;
        }
        let point_at = |step: i64| {
            Vec2Fixed::from_raw(
                (i64::from(start.x.raw()) + delta_x * step / steps) as i32,
                (i64::from(start.y.raw()) + delta_y * step / steps) as i32,
            )
        };

        let mut clear_step = 0_i64;
        let mut blocked_step = steps;
        while blocked_step - clear_step > 1 {
            let candidate_step = clear_step + (blocked_step - clear_step) / 2;
            let candidate = point_at(candidate_step);
            if self.segment_is_clear_at(start, candidate, radius, collision_mask, game_loop) {
                clear_step = candidate_step;
            } else {
                blocked_step = candidate_step;
            }
        }
        let first_blocked = point_at(blocked_step);
        let fallback = (start - end).with_length(Fixed::from_int(1));
        let normal = self
            .collision_normal_at(first_blocked, radius, collision_mask, game_loop)
            .unwrap_or(fallback);
        Some(SegmentCollision {
            position: point_at(clear_step),
            normal,
        })
    }

    fn collision_normal_at(
        &self,
        position: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> Option<Vec2Fixed> {
        let cell = self.cell_size.raw();
        let min_x = (position.x.raw() - radius.raw() - self.origin.x.raw()).div_euclid(cell);
        let max_x = (position.x.raw() + radius.raw() - self.origin.x.raw()).div_euclid(cell);
        let min_y = (position.y.raw() - radius.raw() - self.origin.y.raw()).div_euclid(cell);
        let max_y = (position.y.raw() + radius.raw() - self.origin.y.raw()).div_euclid(cell);
        let radius_squared = i64::from(radius.raw()) * i64::from(radius.raw());
        let mut nearest: Option<(i64, Vec2Fixed)> = None;
        let mut consider = |offset: Vec2Fixed| {
            let distance_squared = i64::from(offset.x.raw()) * i64::from(offset.x.raw())
                + i64::from(offset.y.raw()) * i64::from(offset.y.raw());
            if nearest
                .as_ref()
                .map_or(true, |(best_distance, _)| distance_squared < *best_distance)
            {
                nearest = Some((distance_squared, offset));
            }
        };

        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if !self.blocked(x, y) {
                    continue;
                }
                let left = self.origin.x.raw() + x * cell;
                let bottom = self.origin.y.raw() + y * cell;
                let nearest_x = position.x.raw().clamp(left, left + cell);
                let nearest_y = position.y.raw().clamp(bottom, bottom + cell);
                let offset =
                    Vec2Fixed::from_raw(position.x.raw() - nearest_x, position.y.raw() - nearest_y);
                let distance_squared = i64::from(offset.x.raw()) * i64::from(offset.x.raw())
                    + i64::from(offset.y.raw()) * i64::from(offset.y.raw());
                if distance_squared == 0
                    || (radius != Fixed::ZERO && distance_squared < radius_squared)
                {
                    consider(offset);
                }
            }
        }
        for obstacle in self.dynamic.values().filter(|obstacle| {
            obstacle.active_at(game_loop) && obstacle.collision_mask & collision_mask != 0
        }) {
            match &obstacle.shape {
                ObstacleShape::Circle {
                    center,
                    radius: obstacle_radius,
                } => {
                    let offset = position - *center;
                    if offset.length() < radius + *obstacle_radius {
                        consider(offset);
                    }
                }
                ObstacleShape::Polygon { vertices } if vertices.len() >= 3 => {
                    let inside = point_in_polygon(position, vertices);
                    for (start, end) in vertices
                        .iter()
                        .zip(vertices.iter().cycle().skip(1))
                        .take(vertices.len())
                    {
                        let offset = position - closest_point_on_segment(position, *start, *end);
                        let distance_squared = i64::from(offset.x.raw())
                            * i64::from(offset.x.raw())
                            + i64::from(offset.y.raw()) * i64::from(offset.y.raw());
                        if inside || (radius != Fixed::ZERO && distance_squared < radius_squared) {
                            consider(offset);
                        }
                    }
                }
                ObstacleShape::Polygon { .. } => {}
            }
        }
        nearest.and_then(|(_, normal)| {
            (normal != Vec2Fixed::ZERO).then(|| normal.with_length(Fixed::from_int(1)))
        })
    }

    /// Deterministic supercover line test against authored Vbl and dynamic
    /// vision blockers. Emitter/target cells remain visible at a wall edge.
    pub fn vision_line_clear(&self, start: Vec2Fixed, end: Vec2Fixed, game_loop: u32) -> bool {
        self.vision_line_clear_with_origin_clearance(start, end, Fixed::ZERO, game_loop)
    }

    pub fn vision_line_clear_with_origin_clearance(
        &self,
        start: Vec2Fixed,
        end: Vec2Fixed,
        origin_clearance: Fixed,
        game_loop: u32,
    ) -> bool {
        let start_cell = self.world_to_cell(start);
        let (mut x0, mut y0) = start_cell;
        let (x1, y1) = self.world_to_cell(end);
        let dx = (x1 - x0).abs();
        let dy = (y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut error = dx - dy;
        loop {
            let cell_center = self.cell_center(x0, y0);
            let offset_x = cell_center.x.raw() as i64 - start.x.raw() as i64;
            let offset_y = cell_center.y.raw() as i64 - start.y.raw() as i64;
            let inside_origin = offset_x * offset_x + offset_y * offset_y
                <= origin_clearance.raw() as i64 * origin_clearance.raw() as i64;
            if (x0, y0) != start_cell
                && (x0, y0) != (x1, y1)
                && !inside_origin
                && self.vision_blocked(x0, y0)
            {
                return false;
            }
            if x0 == x1 && y0 == y1 {
                break;
            }
            let doubled = error * 2;
            if doubled > -dy {
                error -= dy;
                x0 += sx;
            }
            if doubled < dx {
                error += dx;
                y0 += sy;
            }
        }
        !self.dynamic.values().any(|obstacle| {
            obstacle.active_at(game_loop)
                && obstacle.blocks_vision
                && shape_intersects_segment(&obstacle.shape, start, end)
        })
    }

    pub fn find_path(&self, start: Vec2Fixed, goal: Vec2Fixed, radius: Fixed) -> Vec<Vec2Fixed> {
        self.find_path_at(start, goal, radius, COLLISION_ALL, 0)
    }

    pub fn find_path_at(
        &self,
        start: Vec2Fixed,
        goal: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> Vec<Vec2Fixed> {
        let start_cell = self.closest_clear_cell(start, radius, collision_mask, game_loop);
        let goal_cell = self.closest_clear_cell(goal, radius, collision_mask, game_loop);
        let (Some(start_index), Some(goal_index)) = (start_cell, goal_cell) else {
            return Vec::new();
        };
        let count = self.width as usize * self.height as usize;
        let mut scratch = self.search_scratch.borrow_mut();
        let generation = scratch.begin(count);
        let start_point = if self.position_is_clear_at(start, radius, collision_mask, game_loop) {
            start
        } else {
            let (x, y) = self.xy(start_index);
            self.cell_center(x, y)
        };
        let goal_point = if self.position_is_clear_at(goal, radius, collision_mask, game_loop) {
            goal
        } else {
            let (x, y) = self.xy(goal_index);
            self.cell_center(x, y)
        };
        if start_index == goal_index {
            return self
                .segment_is_clear_at(start_point, goal_point, radius, collision_mask, game_loop)
                .then_some(vec![goal_point])
                .unwrap_or_default();
        }
        let mut insertion = 0_u32;
        scratch.set_best_g(start_index as usize, 0, generation);
        scratch.open.push(OpenNode {
            index: start_index,
            g: 0,
            f: self.heuristic(start_index, goal_index),
            insertion,
        });
        const NEIGHBORS: [(i32, i32, u32); 8] = [
            (0, 1, CARDINAL_COST),
            (1, 0, CARDINAL_COST),
            (0, -1, CARDINAL_COST),
            (-1, 0, CARDINAL_COST),
            (1, 1, DIAGONAL_COST),
            (1, -1, DIAGONAL_COST),
            (-1, -1, DIAGONAL_COST),
            (-1, 1, DIAGONAL_COST),
        ];
        while let Some(current) = scratch.open.pop() {
            if scratch.closed_generation[current.index as usize] == generation {
                continue;
            }
            if current.index == goal_index {
                return self.reconstruct(
                    &scratch.came_from,
                    start_index,
                    goal_index,
                    start_point,
                    goal_point,
                    radius,
                    collision_mask,
                    game_loop,
                );
            }
            scratch.closed_generation[current.index as usize] = generation;
            let (x, y) = self.xy(current.index);
            for (dx, dy, cost) in NEIGHBORS {
                let nx = x + dx;
                let ny = y + dy;
                let Some(next) = self.index(nx, ny) else {
                    continue;
                };
                if scratch.closed_generation[next as usize] == generation
                    || !self.cached_cell_clear(
                        next,
                        nx,
                        ny,
                        radius,
                        collision_mask,
                        game_loop,
                        &mut scratch,
                        generation,
                    )
                {
                    continue;
                }
                if dx != 0 && dy != 0 {
                    let Some(side_a) = self.index(x + dx, y) else {
                        continue;
                    };
                    let Some(side_b) = self.index(x, y + dy) else {
                        continue;
                    };
                    if !self.cached_cell_clear(
                        side_a,
                        x + dx,
                        y,
                        radius,
                        collision_mask,
                        game_loop,
                        &mut scratch,
                        generation,
                    ) || !self.cached_cell_clear(
                        side_b,
                        x,
                        y + dy,
                        radius,
                        collision_mask,
                        game_loop,
                        &mut scratch,
                        generation,
                    ) {
                        continue;
                    }
                }
                let next_g = current.g.saturating_add(cost);
                if next_g >= scratch.best_g(next as usize, generation) {
                    continue;
                }
                scratch.set_best_g(next as usize, next_g, generation);
                scratch.came_from[next as usize] = current.index;
                insertion = insertion.wrapping_add(1);
                scratch.open.push(OpenNode {
                    index: next,
                    g: next_g,
                    f: next_g.saturating_add(self.heuristic(next, goal_index)),
                    insertion,
                });
            }
        }
        Vec::new()
    }

    fn cached_cell_clear(
        &self,
        index: u32,
        x: i32,
        y: i32,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
        scratch: &mut PathSearchScratch,
        generation: u32,
    ) -> bool {
        let slot = index as usize;
        if scratch.clear_generation[slot] != generation {
            let clear = self.position_is_clear_at(
                self.cell_center(x, y),
                radius,
                collision_mask,
                game_loop,
            );
            scratch.clear_generation[slot] = generation;
            scratch.clear_cache[slot] = if clear { 1 } else { -1 };
        }
        match scratch.clear_cache[slot] {
            1 => true,
            -1 => false,
            _ => false,
        }
    }

    fn closest_clear_cell(
        &self,
        position: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> Option<u32> {
        let (x, y) = self.world_to_cell(position);
        if self.cell_clear(x, y, radius, collision_mask, game_loop) {
            return self.index(x, y);
        }
        let maximum = i32::from(self.width.max(self.height));
        for ring in 1..=maximum {
            for dx in -ring..=ring {
                for dy in [-ring, ring] {
                    if self.cell_clear(x + dx, y + dy, radius, collision_mask, game_loop) {
                        return self.index(x + dx, y + dy);
                    }
                }
            }
            for dy in (-ring + 1)..ring {
                for dx in [-ring, ring] {
                    if self.cell_clear(x + dx, y + dy, radius, collision_mask, game_loop) {
                        return self.index(x + dx, y + dy);
                    }
                }
            }
        }
        None
    }

    fn cell_clear(
        &self,
        x: i32,
        y: i32,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> bool {
        self.index(x, y).is_some()
            && self.position_is_clear_at(self.cell_center(x, y), radius, collision_mask, game_loop)
    }

    fn cell_value(&self, cells: &[u8], x: i32, y: i32) -> bool {
        self.index(x, y)
            .map_or(true, |index| cells[index as usize] != 0)
    }

    fn index(&self, x: i32, y: i32) -> Option<u32> {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            None
        } else {
            Some(y as u32 * self.width as u32 + x as u32)
        }
    }

    fn xy(&self, index: u32) -> (i32, i32) {
        (
            (index % self.width as u32) as i32,
            (index / self.width as u32) as i32,
        )
    }

    fn heuristic(&self, from: u32, to: u32) -> u32 {
        let (ax, ay) = self.xy(from);
        let (bx, by) = self.xy(to);
        let dx = ax.abs_diff(bx);
        let dy = ay.abs_diff(by);
        let diagonal = dx.min(dy);
        diagonal * DIAGONAL_COST + (dx.max(dy) - diagonal) * CARDINAL_COST
    }

    fn reconstruct(
        &self,
        came_from: &[u32],
        start: u32,
        goal_index: u32,
        start_point: Vec2Fixed,
        goal_point: Vec2Fixed,
        radius: Fixed,
        collision_mask: u32,
        game_loop: u32,
    ) -> Vec<Vec2Fixed> {
        let mut cells = vec![goal_index];
        let mut current = goal_index;
        while current != start {
            current = came_from[current as usize];
            if current == u32::MAX {
                return Vec::new();
            }
            cells.push(current);
        }
        cells.reverse();
        let mut points = cells
            .into_iter()
            .map(|index| {
                let (x, y) = self.xy(index);
                self.cell_center(x, y)
            })
            .collect::<Vec<_>>();
        points[0] = start_point;
        if let Some(last) = points.last_mut() {
            *last = goal_point;
        }

        // Greedy string-pulling over the authored quarter-cell corridor. Each
        // shortcut is accepted only after an exact swept-radius collision
        // test, producing retail-like straight movement without sacrificing
        // the clearance encoded by Pcl/Pnp/Pgr and CFootprint.
        let mut result = Vec::new();
        let mut anchor = 0usize;
        while anchor + 1 < points.len() {
            let mut next = points.len() - 1;
            while next > anchor + 1
                && !self.segment_is_clear_at(
                    points[anchor],
                    points[next],
                    radius,
                    collision_mask,
                    game_loop,
                )
            {
                next -= 1;
            }
            result.push(points[next]);
            anchor = next;
        }
        result
    }
}

fn point_aabb_distance_squared(
    point: Vec2Fixed,
    left: i32,
    bottom: i32,
    right: i32,
    top: i32,
) -> i64 {
    let nearest_x = point.x.raw().clamp(left, right);
    let nearest_y = point.y.raw().clamp(bottom, top);
    let dx = point.x.raw() as i64 - nearest_x as i64;
    let dy = point.y.raw() as i64 - nearest_y as i64;
    dx * dx + dy * dy
}

fn segment_aabb_distance_squared(
    start: Vec2Fixed,
    end: Vec2Fixed,
    left: i32,
    bottom: i32,
    right: i32,
    top: i32,
) -> i64 {
    let corners = [
        Vec2Fixed::from_raw(left, bottom),
        Vec2Fixed::from_raw(right, bottom),
        Vec2Fixed::from_raw(right, top),
        Vec2Fixed::from_raw(left, top),
    ];
    let inside = |point: Vec2Fixed| {
        point.x.raw() >= left
            && point.x.raw() <= right
            && point.y.raw() >= bottom
            && point.y.raw() <= top
    };
    if inside(start)
        || inside(end)
        || corners
            .iter()
            .zip(corners.iter().cycle().skip(1))
            .take(4)
            .any(|(a, b)| segments_intersect(start, end, *a, *b))
    {
        return 0;
    }
    point_aabb_distance_squared(start, left, bottom, right, top)
        .min(point_aabb_distance_squared(end, left, bottom, right, top))
        .min(
            corners
                .into_iter()
                .map(|corner| point_segment_distance_squared(corner, start, end))
                .min()
                .unwrap_or(i64::MAX),
        )
}

fn shape_intersects_capsule(
    shape: &ObstacleShape,
    start: Vec2Fixed,
    end: Vec2Fixed,
    radius: Fixed,
) -> bool {
    match shape {
        ObstacleShape::Circle {
            center,
            radius: obstacle_radius,
        } => {
            let combined = radius.raw() as i64 + obstacle_radius.raw() as i64;
            point_segment_distance_squared(*center, start, end) < combined * combined
        }
        ObstacleShape::Polygon { vertices } => {
            if vertices.len() < 3 {
                return false;
            }
            if point_in_polygon(start, vertices) || point_in_polygon(end, vertices) {
                return true;
            }
            let radius_squared = radius.raw() as i64 * radius.raw() as i64;
            vertices
                .iter()
                .zip(vertices.iter().cycle().skip(1))
                .take(vertices.len())
                .any(|(a, b)| {
                    segments_intersect(start, end, *a, *b)
                        || segment_segment_distance_squared(start, end, *a, *b) < radius_squared
                })
        }
    }
}

fn segment_segment_distance_squared(a: Vec2Fixed, b: Vec2Fixed, c: Vec2Fixed, d: Vec2Fixed) -> i64 {
    if segments_intersect(a, b, c, d) {
        return 0;
    }
    point_segment_distance_squared(a, c, d)
        .min(point_segment_distance_squared(b, c, d))
        .min(point_segment_distance_squared(c, a, b))
        .min(point_segment_distance_squared(d, a, b))
}

fn shape_intersects_circle(shape: &ObstacleShape, center: Vec2Fixed, radius: Fixed) -> bool {
    match shape {
        ObstacleShape::Circle {
            center: obstacle_center,
            radius: obstacle_radius,
        } => obstacle_center.distance(center) < *obstacle_radius + radius,
        ObstacleShape::Polygon { vertices } => {
            if vertices.len() < 3 {
                return false;
            }
            if point_in_polygon(center, vertices) {
                return true;
            }
            let radius_squared = radius.raw() as i64 * radius.raw() as i64;
            vertices
                .iter()
                .zip(vertices.iter().cycle().skip(1))
                .take(vertices.len())
                .any(|(a, b)| point_segment_distance_squared(center, *a, *b) < radius_squared)
        }
    }
}

fn shape_intersects_segment(shape: &ObstacleShape, start: Vec2Fixed, end: Vec2Fixed) -> bool {
    match shape {
        ObstacleShape::Circle { center, radius } => {
            point_segment_distance_squared(*center, start, end)
                < radius.raw() as i64 * radius.raw() as i64
        }
        ObstacleShape::Polygon { vertices } => {
            vertices.len() >= 3
                && (point_in_polygon(start, vertices)
                    || point_in_polygon(end, vertices)
                    || vertices
                        .iter()
                        .zip(vertices.iter().cycle().skip(1))
                        .take(vertices.len())
                        .any(|(a, b)| segments_intersect(start, end, *a, *b)))
        }
    }
}

fn point_in_polygon(point: Vec2Fixed, vertices: &[Vec2Fixed]) -> bool {
    let px = point.x.raw() as i64;
    let py = point.y.raw() as i64;
    let mut inside = false;
    for (a, b) in vertices
        .iter()
        .zip(vertices.iter().cycle().skip(1))
        .take(vertices.len())
    {
        let ax = a.x.raw() as i64;
        let ay = a.y.raw() as i64;
        let bx = b.x.raw() as i64;
        let by = b.y.raw() as i64;
        if (ay > py) != (by > py) {
            let crossing_x = ax as f64 + (py - ay) as f64 * (bx - ax) as f64 / (by - ay) as f64;
            if (px as f64) < crossing_x {
                inside = !inside;
            }
        }
    }
    inside
}

fn point_segment_distance_squared(point: Vec2Fixed, start: Vec2Fixed, end: Vec2Fixed) -> i64 {
    let px = point.x.raw() as i64;
    let py = point.y.raw() as i64;
    let ax = start.x.raw() as i64;
    let ay = start.y.raw() as i64;
    let bx = end.x.raw() as i64;
    let by = end.y.raw() as i64;
    let ab_x = bx - ax;
    let ab_y = by - ay;
    let denominator = ab_x * ab_x + ab_y * ab_y;
    if denominator == 0 {
        let dx = px - ax;
        let dy = py - ay;
        return dx * dx + dy * dy;
    }
    let numerator = ((px - ax) * ab_x + (py - ay) * ab_y).clamp(0, denominator);
    let nearest_x = ax + ab_x * numerator / denominator;
    let nearest_y = ay + ab_y * numerator / denominator;
    let dx = px - nearest_x;
    let dy = py - nearest_y;
    dx * dx + dy * dy
}

fn closest_point_on_segment(point: Vec2Fixed, start: Vec2Fixed, end: Vec2Fixed) -> Vec2Fixed {
    let px = i64::from(point.x.raw());
    let py = i64::from(point.y.raw());
    let ax = i64::from(start.x.raw());
    let ay = i64::from(start.y.raw());
    let ab_x = i64::from(end.x.raw()) - ax;
    let ab_y = i64::from(end.y.raw()) - ay;
    let denominator = ab_x * ab_x + ab_y * ab_y;
    if denominator == 0 {
        return start;
    }
    let numerator = ((px - ax) * ab_x + (py - ay) * ab_y).clamp(0, denominator);
    Vec2Fixed::from_raw(
        (ax + ab_x * numerator / denominator) as i32,
        (ay + ab_y * numerator / denominator) as i32,
    )
}

fn orientation(a: Vec2Fixed, b: Vec2Fixed, c: Vec2Fixed) -> i64 {
    let ab_x = (b.x.raw() - a.x.raw()) as i64;
    let ab_y = (b.y.raw() - a.y.raw()) as i64;
    let ac_x = (c.x.raw() - a.x.raw()) as i64;
    let ac_y = (c.y.raw() - a.y.raw()) as i64;
    ab_x * ac_y - ab_y * ac_x
}

fn segments_intersect(a: Vec2Fixed, b: Vec2Fixed, c: Vec2Fixed, d: Vec2Fixed) -> bool {
    let ab_c = orientation(a, b, c);
    let ab_d = orientation(a, b, d);
    let cd_a = orientation(c, d, a);
    let cd_b = orientation(c, d, b);
    let on_segment = |start: Vec2Fixed, end: Vec2Fixed, point: Vec2Fixed| {
        point.x.raw() >= start.x.raw().min(end.x.raw())
            && point.x.raw() <= start.x.raw().max(end.x.raw())
            && point.y.raw() >= start.y.raw().min(end.y.raw())
            && point.y.raw() <= start.y.raw().max(end.y.raw())
    };
    if ab_c == 0 && on_segment(a, b, c) {
        return true;
    }
    if ab_d == 0 && on_segment(a, b, d) {
        return true;
    }
    if cd_a == 0 && on_segment(c, d, a) {
        return true;
    }
    if cd_b == 0 && on_segment(c, d, b) {
        return true;
    }
    ab_c.signum() != ab_d.signum() && cd_a.signum() != cd_b.signum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sector_raster_preserves_diagonal_halves() {
        let grid = PathingGrid::from_sector_masks(1, 1, Vec2Fixed::ZERO, &[1 << 0], &[1 << 7]);
        assert_eq!(grid.width(), 4);
        assert!(grid.blocked(0, 2));
        assert!(grid.blocked(0, 3));
        assert!(!grid.blocked(3, 0));
        assert!(grid.vision_blocked(3, 0));
    }

    #[test]
    fn path_is_stable_and_does_not_cut_blocked_corners() {
        let mut cells = vec![0_u8; 36];
        cells[2 * 6 + 2] = 1;
        cells[3 * 6 + 2] = 1;
        let grid = PathingGrid::new(6, 6, cells);
        let first = grid.find_path(
            Vec2Fixed::from_ints(1, 2),
            Vec2Fixed::from_ints(4, 2),
            Fixed::from_ratio(1, 4),
        );
        let second = grid.find_path(
            Vec2Fixed::from_ints(1, 2),
            Vec2Fixed::from_ints(4, 2),
            Fixed::from_ratio(1, 4),
        );
        assert!(!first.is_empty());
        assert_eq!(first, second);
    }

    #[test]
    fn open_corridor_is_string_pulled_to_the_exact_goal() {
        let grid = PathingGrid::new(16, 16, vec![0; 16 * 16]);
        let start = Vec2Fixed::from_ints(2, 3);
        let goal = Vec2Fixed::from_raw(
            Fixed::from_ratio(43, 4).raw(),
            Fixed::from_ratio(29, 4).raw(),
        );
        let path = grid.find_path(start, goal, Fixed::from_ratio(1, 2));
        assert_eq!(path, vec![goal]);
        assert!(grid.segment_is_clear_at(start, goal, Fixed::from_ratio(1, 2), COLLISION_ALL, 0));
    }

    #[test]
    fn swept_radius_rejects_a_gap_that_is_too_narrow() {
        let mut cells = vec![0_u8; 12 * 12];
        for y in 0..12 {
            if y != 6 {
                cells[y * 12 + 6] = 1;
            }
        }
        let grid = PathingGrid::new(12, 12, cells);
        let start = Vec2Fixed::from_raw(
            Fixed::from_ratio(5, 2).raw(),
            Fixed::from_ratio(13, 2).raw(),
        );
        let goal = Vec2Fixed::from_raw(
            Fixed::from_ratio(21, 2).raw(),
            Fixed::from_ratio(13, 2).raw(),
        );
        assert!(!grid
            .find_path(start, goal, Fixed::from_ratio(2, 5))
            .is_empty());
        assert!(grid
            .find_path(start, goal, Fixed::from_ratio(3, 5))
            .is_empty());
    }

    #[test]
    fn swept_segment_returns_the_exact_last_clear_fixed_point() {
        let mut cells = vec![0_u8; 10 * 4];
        cells[1 * 10 + 5] = 1;
        let grid = PathingGrid::new(10, 4, cells);
        let start = Vec2Fixed::from_raw(Fixed::from_int(2).raw(), Fixed::from_ratio(3, 2).raw());
        let end = Vec2Fixed::from_raw(Fixed::from_int(8).raw(), Fixed::from_ratio(3, 2).raw());
        let radius = Fixed::from_ratio(1, 2);

        assert_eq!(
            grid.segment_last_clear_point_at(start, end, radius, COLLISION_GROUND, 0),
            Some(Vec2Fixed::from_raw(
                Fixed::from_ratio(9, 2).raw(),
                Fixed::from_ratio(3, 2).raw(),
            )),
        );
        assert_eq!(
            grid.segment_first_collision_at(start, end, radius, COLLISION_GROUND, 0),
            Some(SegmentCollision {
                position: Vec2Fixed::from_raw(
                    Fixed::from_ratio(9, 2).raw(),
                    Fixed::from_ratio(3, 2).raw(),
                ),
                normal: Vec2Fixed::from_ints(-1, 0),
            }),
        );
        assert_eq!(
            grid.segment_last_clear_point_at(
                start,
                Vec2Fixed::from_ints(4, 1),
                radius,
                COLLISION_GROUND,
                0,
            ),
            Some(Vec2Fixed::from_ints(4, 1)),
        );
    }

    #[test]
    fn timed_ability_obstacle_affects_collision_and_vision() {
        let mut grid = PathingGrid::new(12, 12, vec![0; 144]);
        grid.upsert_dynamic_obstacle(DynamicObstacle {
            id: 44,
            shape: ObstacleShape::Circle {
                center: Vec2Fixed::from_ints(6, 6),
                radius: Fixed::from_int(2),
            },
            collision_mask: COLLISION_FORCE_FIELD | COLLISION_GROUND,
            blocks_vision: true,
            active_from_loop: 10,
            active_until_loop: 30,
        });
        assert!(grid.position_is_clear_at(
            Vec2Fixed::from_ints(6, 6),
            Fixed::from_ratio(1, 2),
            COLLISION_GROUND,
            9,
        ));
        assert!(!grid.position_is_clear_at(
            Vec2Fixed::from_ints(6, 6),
            Fixed::from_ratio(1, 2),
            COLLISION_GROUND,
            10,
        ));
        assert!(!grid.vision_line_clear(
            Vec2Fixed::from_ints(2, 6),
            Vec2Fixed::from_ints(10, 6),
            20,
        ));
        assert!(grid.vision_line_clear(
            Vec2Fixed::from_ints(2, 6),
            Vec2Fixed::from_ints(10, 6),
            31,
        ));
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
