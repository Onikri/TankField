// Shared target bids. Each enemy is evaluated once for the whole side.
// A bid is local to the allies who can contribute without a long chase.
use super::*;

impl Team {
    pub(super) unsafe fn coordinate(
        &mut self,
        men: &[Man],
        old: &[Call; 11],
        now: u32,
        side: bool,
        sky: &Sky,
        our_tier: usize,
        their_tier: usize,
    ) {
        let mut start = [false; 11];
        let mut best = [f32::INFINITY; 11];
        for e in self.enemies.iter().flatten().filter(|e| e.seen == now) {
            let f = &e.body;
            if sky
                .towers
                .iter()
                .any(|t| t.0 != side && away(t.1, f.at) < t.2 + 1.5)
            {
                continue;
            }
            let distance = |m: &Man| away(m.at, f.at) - m.radius - f.radius;
            let ready = |m: &Man| {
                distance(m)
                    <= m.reach
                        + match m.role {
                            Role::Tank | Role::Bruiser | Role::Blade => 4.0,
                            Role::Healer => 1.0,
                            _ => 2.0,
                        }
            };
            let mut count = 0;
            let mut damage = 0;
            let mut committed = 0;
            let mut peel = false;
            for m in men {
                // A retreating ally still needs protection, but cannot supply follow-up.
                if matches!(m.role, Role::Healer | Role::Shooter | Role::Other)
                    && distance(m) <= 2.5
                    && (f.reach < LONG || m.part < 0.5)
                {
                    peel = true;
                }
                let i = m.player as usize;
                if !ready(m) || self.calls[i].intent == Intent::Retreat || m.part < 0.25 {
                    continue;
                }
                count += 1;
                if matches!(m.role, Role::Blade | Role::Shooter | Role::Bruiser) {
                    damage += 1
                }
                if old[i].tag == m.tag && old[i].target == f.tag {
                    committed += 1
                }
            }
            if count < 2 {
                continue;
            }
            let defenders = self
                .enemies
                .iter()
                .flatten()
                .filter(|o| o.seen == now && o.body.tag != f.tag && gap(&o.body, f) < 7.0)
                .count();
            let held_now = held(f.tag) > 0.2;
            let bid = Bid {
                count,
                damage,
                committed,
                defenders,
                peel,
                held_now,
                behind: our_tier < their_tier,
            };
            let score = bid.cost(f.life, f.heals);
            for m in men {
                let i = m.player as usize;
                let c = &mut self.calls[i];
                if c.intent == Intent::Retreat || !ready(m) || m.part < 0.25 {
                    continue;
                }
                if (score, f.tag) >= (best[i], c.target) {
                    continue;
                }
                best[i] = score;
                start[i] = bid.start();
                c.target = f.tag;
            }
        }
        // Only the winning bid may release waiting allies.
        for m in men.iter().filter(|m| m.role == Role::Tank) {
            let i = m.player as usize;
            if start[i] {
                self.calls[i].intent = Intent::Start
            }
        }
    }
}

struct Bid {
    count: usize,
    damage: usize,
    committed: usize,
    defenders: usize,
    peel: bool,
    held_now: bool,
    behind: bool,
}

impl Bid {
    fn start(&self) -> bool {
        !self.peel
            && !self.behind
            && self.damage > 0
            && self.count >= 3
            && self.count > self.defenders
    }

    fn cost(&self, life: f32, healer: bool) -> f32 {
        let support = 1.0 + 0.18 * self.defenders.min(3) as f32;
        let pressure = self.count as f32 + 0.5 * self.damage as f32;
        let continuity = 1.0 + 0.08 * self.committed.min(3) as f32;
        let opportunity = if self.held_now { 1.45 } else { 1.0 };
        let urgency = if self.peel {
            2.4
        } else if healer {
            1.15
        } else {
            1.0
        };
        life * support / (pressure * continuity * opportunity * urgency)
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
