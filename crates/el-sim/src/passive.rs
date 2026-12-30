//! The champions' passives at work (`content::passives` is what they are): what each keeps, and
//! where the match asks after it. What a passive does goes out as damage, heals and shields from
//! [`Source::Passive`], under the same per-team rules as every other source's.
//!
//! A passive never answers a passive: what one deals isn't an ability's hit, an attack or a blow
//! that counts, so nothing here can set itself off.
//!
//! What moves with the champion's own walking, casting and swinging runs in its tick, so the
//! owner's prediction has it; what answers other units (`passive_ticks`) is the server's.

use crate::content::passives::{By, On, When, rank_at, times};
use crate::content::{PassiveDef, StatMods};
use crate::game::{Champ, Match};
use crate::math;
use crate::missile::Source;
use crate::ticks;
use crate::units::{SEATS, TEAM_SIZE, team_of_seat};

/// One champion's mark on an enemy champion.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    pub n: u8,
    pub until: u32,
    /// The tick it may act again: a burn's next pulse, a wait before the next.
    pub next: u32,
}

/// What a champion's passive keeps between ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PassiveState {
    /// How far along it is: ticks stood, units walked, attacks landed, blows taken; or how many
    /// times over it stacks.
    pub charge: f32,
    /// Readied: the next of what it waits for spends it.
    pub ready: bool,
    /// Its stacks, or what a cast readied, last until this tick.
    pub until: u32,
    /// The tick it may act from.
    pub next: u32,
    /// Its marks, one an enemy seat.
    pub marks: [Mark; TEAM_SIZE],
}

/// How a passive stands, for its owner's HUD.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PassiveShown {
    /// It's waiting for what spends it, or it has something built up.
    pub lit: bool,
    /// How far along it is, 0 to 1 (1 for one that's always there).
    pub full: f32,
    /// What it counts: stacks, attacks, blows.
    pub count: Option<u8>,
}

impl Champ {
    /// How its passive stands at `now`.
    pub fn passive_shown(&self, now: u32) -> PassiveShown {
        let p = &self.passive;
        // The share of a wait of `secs` that's gone by.
        let waited = |secs: f32| {
            let left = p.next.saturating_sub(now) as f32;
            (1.0 - left / ticks(secs).max(1) as f32).clamp(0.0, 1.0)
        };
        let ready = self.passive_ready(now);
        match self.passive_def().when {
            When::Ready { by, .. } => {
                let (full, count) = match by {
                    By::Still(secs) => (p.charge / ticks(secs).max(1) as f32, None),
                    By::Walked(units) => (p.charge / units, None),
                    By::Cast(_) => (0.0, None),
                    By::Unhurt(secs) => (waited(secs), None),
                    By::Attacks(n) => (p.charge / f32::from(n), Some(p.charge as u8)),
                };
                let full = if ready { 1.0 } else { full.clamp(0.0, 1.0) };
                PassiveShown { lit: ready, full, count: count.filter(|&n| n > 0 && !ready) }
            }
            When::Stacks { most, .. } | When::Grows { most, .. } => {
                let n = self.passive_stacks(now);
                PassiveShown { lit: n >= f32::from(most), full: 1.0, count: (n > 0.0).then_some(n as u8) }
            }
            When::Tolls { hits, cd, .. } => {
                let full = if p.next > now { waited(cd) } else { p.charge / f32::from(hits) };
                PassiveShown { lit: false, full, count: (p.charge > 0.0).then_some(p.charge as u8) }
            }
            When::Seized { cd } | When::Guards { cd, .. } => {
                PassiveShown { lit: p.next <= now, full: waited(cd), count: None }
            }
            When::Marks { .. }
            | When::Lit { .. }
            | When::Burn { .. }
            | When::Held { .. }
            | When::Takedown { .. }
            | When::Spreads { .. } => PassiveShown { lit: false, full: 1.0, count: None },
        }
    }

    /// Whether its mark is on enemy seat `target` at `now`.
    pub fn passive_marks(&self, target: usize, now: u32) -> bool {
        self.passive.marks[mark_of(target)].until > now
    }

    pub fn passive_def(&self) -> &'static PassiveDef {
        &self.def().passive
    }

    /// Whether what it waits for would spend it at `now`.
    pub fn passive_ready(&self, now: u32) -> bool {
        match self.passive_def().when {
            When::Ready { by: By::Unhurt(_), .. } => self.passive.next <= now,
            When::Ready { by: By::Cast(_), .. } => self.passive.ready && self.passive.until > now,
            When::Ready { .. } => self.passive.ready,
            _ => false,
        }
    }

    /// How many times over it's stacked at `now`.
    pub fn passive_stacks(&self, now: u32) -> f32 {
        match self.passive_def().when {
            When::Stacks { .. } if self.passive.until > now => self.passive.charge,
            When::Grows { .. } => self.passive.charge,
            _ => 0.0,
        }
    }

    /// What its stacks add to its stats at `now`.
    pub(crate) fn passive_mods(&self, now: u32) -> Option<StatMods> {
        let n = self.passive_stacks(now);
        match self.passive_def().when {
            When::Stacks { each, .. } | When::Grows { each, .. } if n > 0.0 => Some(times(&each, n)),
            _ => None,
        }
    }

    /// What a champion back from the dead keeps of it: what it grew.
    pub(crate) fn passive_respawned(&self) -> PassiveState {
        match self.passive_def().when {
            When::Grows { .. } => self.passive,
            _ => PassiveState::default(),
        }
    }
}

/// An enemy seat's place among a champion's marks.
fn mark_of(target: usize) -> usize {
    target % TEAM_SIZE
}

impl Match {
    fn passive_source(&self, seat: usize) -> Source {
        Source::Passive(self.champs[seat].def)
    }

    /// The passive's ops on who it answers.
    fn passive_hits(&mut self, seat: usize, target: usize) {
        let c = &self.champs[seat];
        let (ops, rank) = (c.passive_def().hit, rank_at(c.level));
        self.apply_ops(seat, target, ops, rank, self.passive_source(seat));
    }

    /// The passive's ops on `on`: the champion itself, but for a light's, whoever struck.
    fn passive_owns(&mut self, seat: usize, on: usize) {
        let c = &self.champs[seat];
        let (ops, rank) = (c.passive_def().own, rank_at(c.level));
        self.apply_ops(seat, on, ops, rank, self.passive_source(seat));
    }

    fn passive_spent(&mut self, seat: usize) {
        let now = self.tick;
        let when = self.champs[seat].passive_def().when;
        let p = &mut self.champs[seat].passive;
        p.ready = false;
        p.charge = 0.0;
        if let When::Ready { by: By::Unhurt(secs), .. } = when {
            p.next = now + ticks(secs);
        }
    }

    /// The end of the champion's own tick: how far it moved, or that it stood.
    pub(crate) fn passive_moved(&mut self, seat: usize) {
        let When::Ready { by, .. } = self.champs[seat].passive_def().when else { return };
        if self.champs[seat].passive.ready {
            return;
        }
        let moved = math::length(self.units[seat].moved);
        let p = &mut self.champs[seat].passive;
        let need = match by {
            By::Still(secs) => {
                p.charge = if moved > 0.0 { 0.0 } else { p.charge + 1.0 };
                ticks(secs) as f32
            }
            By::Walked(units) => {
                p.charge += moved;
                units
            }
            _ => return,
        };
        if p.charge >= need {
            p.charge = 0.0;
            p.ready = true;
        }
    }

    /// `seat` cast one of its four abilities.
    pub(crate) fn passive_cast(&mut self, seat: usize) {
        let now = self.tick;
        let When::Ready { by, on } = self.champs[seat].passive_def().when else { return };
        if let On::Cast { radius } = on
            && self.champs[seat].passive_ready(now)
            && let Some(ally) = self.most_hurt(seat, seat, radius, None)
        {
            self.passive_spent(seat);
            self.passive_hits(seat, ally);
            self.passive_owns(seat, seat);
        }
        if let By::Cast(secs) = by {
            let p = &mut self.champs[seat].passive;
            p.ready = true;
            p.until = now + ticks(secs);
        }
    }

    /// An attack of `seat`'s landed on `target`.
    pub(crate) fn passive_attack(&mut self, seat: usize, target: usize) {
        let now = self.tick;
        self.passive_stack(seat, target);
        self.passive_light(seat, target);
        if let When::Ready { by, on } = self.champs[seat].passive_def().when {
            if let On::Attack { structures } = on
                && self.champs[seat].passive_ready(now)
            {
                self.passive_spent(seat);
                let n = if self.units[target].kind.is_structure() { structures } else { 1 };
                for _ in 0..n {
                    self.passive_hits(seat, target);
                }
                self.passive_owns(seat, seat);
            } else if let By::Attacks(n) = by {
                let p = &mut self.champs[seat].passive;
                p.charge += 1.0;
                p.ready = p.charge >= f32::from(n);
            }
        }
        // An enemy an ally's light is on: this attack sets it off.
        if target >= SEATS {
            return;
        }
        let team = usize::from(team_of_seat(seat));
        for lamp in team * TEAM_SIZE..(team + 1) * TEAM_SIZE {
            if !self.units[target].alive {
                return;
            }
            if lamp != seat
                && let When::Lit { cd, .. } = self.champs[lamp].passive_def().when
                && self.champs[lamp].passive.marks[mark_of(target)].until > now
            {
                self.champs[lamp].passive.marks[mark_of(target)] =
                    Mark { n: 0, until: 0, next: now + ticks(cd) };
                self.passive_hits(lamp, target);
                self.passive_owns(lamp, seat);
            }
        }
    }

    /// An ability of `seat`'s hit `target`, which was slowed or held before it did (`held`).
    pub(crate) fn passive_ability(&mut self, seat: usize, target: usize, held: bool) {
        let now = self.tick;
        if target >= SEATS || !self.units[target].alive {
            return;
        }
        self.passive_stack(seat, target);
        self.passive_light(seat, target);
        let k = mark_of(target);
        match self.champs[seat].passive_def().when {
            When::Ready { on: On::Ability, .. } if self.champs[seat].passive_ready(now) => {
                self.passive_spent(seat);
                self.passive_hits(seat, target);
                self.passive_owns(seat, seat);
            }
            When::Marks { stacks, secs } => {
                let m = &mut self.champs[seat].passive.marks[k];
                m.n = if m.until > now { m.n + 1 } else { 1 };
                m.until = now + ticks(secs);
                if m.n >= stacks {
                    *m = Mark::default();
                    self.passive_hits(seat, target);
                    self.passive_owns(seat, seat);
                }
            }
            When::Burn { secs, period } => {
                let m = &mut self.champs[seat].passive.marks[k];
                if m.until <= now {
                    m.next = now + ticks(period);
                }
                m.until = now + ticks(secs);
            }
            When::Held { cd } if held && self.champs[seat].passive.marks[k].next <= now => {
                self.champs[seat].passive.marks[k].next = now + ticks(cd);
                self.passive_hits(seat, target);
                self.passive_owns(seat, seat);
            }
            _ => {}
        }
    }

    /// A hit that may stack.
    fn passive_stack(&mut self, seat: usize, target: usize) {
        let now = self.tick;
        if target < SEATS
            && let When::Stacks { most, secs, .. } = self.champs[seat].passive_def().when
        {
            let n = self.champs[seat].passive_stacks(now);
            let p = &mut self.champs[seat].passive;
            p.charge = (n + 1.0).min(f32::from(most));
            p.until = now + ticks(secs);
        }
    }

    /// A hit that may light what it hit.
    fn passive_light(&mut self, seat: usize, target: usize) {
        let now = self.tick;
        if target < SEATS
            && let When::Lit { secs, .. } = self.champs[seat].passive_def().when
        {
            let m = &mut self.champs[seat].passive.marks[mark_of(target)];
            if m.next <= now {
                m.until = now + ticks(secs);
            }
        }
    }

    /// An enemy champion hurt `seat`.
    pub(crate) fn passive_hurt(&mut self, seat: usize, from: Source) {
        let now = self.tick;
        let when = self.champs[seat].passive_def().when;
        let p = &mut self.champs[seat].passive;
        match when {
            When::Ready { by: By::Unhurt(secs), .. } => p.next = now + ticks(secs),
            When::Tolls { .. } if p.next <= now && !matches!(from, Source::Passive(_)) => p.charge += 1.0,
            _ => {}
        }
    }

    /// `seat` took part in a kill.
    pub(crate) fn passive_takedown(&mut self, seat: usize) {
        let now = self.tick;
        match self.champs[seat].passive_def().when {
            When::Takedown { slots, cut, gold } => {
                let c = &mut self.champs[seat];
                c.gold += gold;
                for (k, t) in c.ready[..4].iter_mut().enumerate() {
                    if slots & (1 << k) != 0 {
                        *t = now + (t.saturating_sub(now) as f32 * (1.0 - cut)) as u32;
                    }
                }
                self.passive_owns(seat, seat);
            }
            When::Grows { most, .. } => {
                let p = &mut self.champs[seat].passive;
                p.charge = (p.charge + 1.0).min(f32::from(most));
            }
            _ => {}
        }
    }

    /// An ability of `seat`'s healed `target` by `amount` (before ARAM's cut).
    pub(crate) fn passive_healed(&mut self, seat: usize, target: usize, amount: f32) {
        let now = self.tick;
        if let When::Spreads { share, radius, cd } = self.champs[seat].passive_def().when
            && target != seat
            && self.champs[seat].passive.next <= now
            && let Some(other) = self.most_hurt(seat, target, radius, Some(target))
        {
            self.champs[seat].passive.next = now + ticks(cd);
            self.heal(other, amount * share, self.passive_source(seat));
        }
    }

    /// `seat`'s ally (itself among them) with the least of its health left within `radius` of unit
    /// `round`, but for `not`.
    fn most_hurt(&self, seat: usize, round: usize, radius: f32, not: Option<usize>) -> Option<usize> {
        let team = usize::from(team_of_seat(seat));
        let at = self.units[round].pos;
        let left = |s: usize| self.units[s].hp / self.units[s].stats.max_hp;
        let mut best: Option<usize> = None;
        for s in team * TEAM_SIZE..(team + 1) * TEAM_SIZE {
            let u = &self.units[s];
            if u.alive
                && Some(s) != not
                && (u.pos - at).length_squared() <= radius * radius
                && best.is_none_or(|b| left(s) < left(b))
            {
                best = Some(s);
            }
        }
        best
    }

    /// The passives that answer what isn't their champion's own doing, once a tick.
    pub(crate) fn passive_ticks(&mut self) {
        let now = self.tick;
        for seat in 0..SEATS {
            let when = self.champs[seat].passive_def().when;
            // A fire goes on burning, whoever lit it.
            if let When::Burn { period, .. } = when {
                let enemies = usize::from(1 - team_of_seat(seat)) * TEAM_SIZE;
                for k in 0..TEAM_SIZE {
                    let m = self.champs[seat].passive.marks[k];
                    if m.next > 0 && m.next <= now {
                        // The last pulse is at its end: out after it.
                        let on = m.until > now;
                        self.champs[seat].passive.marks[k].next = if on { now + ticks(period) } else { 0 };
                        self.passive_hits(seat, enemies + k);
                    }
                }
                continue;
            }
            if !self.units[seat].alive || self.champs[seat].passive.next > now {
                continue;
            }
            match when {
                When::Ready { by: By::Unhurt(_), on: On::Unshielded } => {
                    let u = &self.units[seat];
                    if u.shield <= 0.0 || u.shield_until <= now {
                        self.passive_owns(seat, seat);
                    }
                }
                When::Tolls { hits, radius, cd } if self.champs[seat].passive.charge >= f32::from(hits) => {
                    let p = &mut self.champs[seat].passive;
                    p.charge = 0.0;
                    p.next = now + ticks(cd);
                    let (team, at) = (team_of_seat(seat), self.units[seat].pos);
                    for j in 0..self.live_end() {
                        let u = &self.units[j];
                        let reach = radius + u.radius;
                        if !u.kind.is_structure()
                            && (u.pos - at).length_squared() <= reach * reach
                            && self.attackable(team, j)
                        {
                            self.passive_hits(seat, j);
                        }
                    }
                    self.passive_owns(seat, seat);
                }
                When::Seized { cd } if self.units[seat].cc.rooted(now) => {
                    self.champs[seat].passive.next = now + ticks(cd);
                    self.passive_owns(seat, seat);
                }
                When::Guards { below, radius, cd } => {
                    if let Some(ally) = self.most_hurt(seat, seat, radius, None)
                        && self.units[ally].hp < self.units[ally].stats.max_hp * below
                    {
                        self.champs[seat].passive.next = now + ticks(cd);
                        self.passive_hits(seat, ally);
                        self.passive_owns(seat, seat);
                    }
                }
                _ => {}
            }
        }
    }
}
