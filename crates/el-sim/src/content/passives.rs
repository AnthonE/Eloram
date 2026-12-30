//! A champion's passive: the rule of its own it always plays by (`docs/DESIGN.md`, "Champions"),
//! as data. A passive waits for something ([`When`]) and then does ops, as an ability does, to who
//! that names and to the champion itself. Its ranked values go by the champion's level
//! ([`rank_at`]). What it keeps between ticks is `crate::passive::PassiveState`, and the code that
//! runs it is beside that.

use super::{Op, StatMods};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PassiveDef {
    pub name: &'static str,
    pub when: When,
    /// On who it answers: the enemy hit, the ally helped.
    pub hit: &'static [Op],
    /// On the champion itself ([`When::Lit`]: on whoever struck).
    pub own: &'static [Op],
}

/// What a passive waits for. Those on enemies count champions only; marks are one champion's on
/// another, and last a while.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum When {
    /// Readied by something the champion does, and spent on the next thing it does.
    Ready { by: By, on: On },
    /// Its abilities mark; the `stacks`th mark within `secs` of the last sets them off.
    Marks { stacks: u8, secs: f32 },
    /// Its attacks and abilities light an enemy for `secs`: the next attack an ally lands on it
    /// sets that off, and it isn't lit again for `cd`.
    Lit { secs: f32, cd: f32 },
    /// Its abilities set an enemy alight: `hit` every `period` for `secs`.
    Burn { secs: f32, period: f32 },
    /// Its ability hits an enemy that was already slowed or held: once every `cd` an enemy.
    Held { cd: f32 },
    /// Each hit, attack or ability, adds `each` to its stats, `most` times over, until `secs` go
    /// by without one.
    Stacks { most: u8, secs: f32, each: StatMods },
    /// Hurt by enemy champions `hits` times, it answers every enemy within `radius`; then not for
    /// `cd`.
    Tolls { hits: u8, radius: f32, cd: f32 },
    /// Stunned, rooted or thrown up: at most once every `cd`.
    Seized { cd: f32 },
    /// A kill or an assist: the abilities in `slots` (a bit each) have `cut` of what's left of
    /// their cooldowns taken off, and `gold` is paid.
    Takedown { slots: u8, cut: f32, gold: f32 },
    /// A kill or an assist adds `each` to its stats for good, `most` times over.
    Grows { most: u8, each: StatMods },
    /// An ally within `radius`, or itself, falls under `below` of its health: once every `cd`.
    Guards { below: f32, radius: f32, cd: f32 },
    /// Its ability heals an ally: the most hurt other within `radius` of that one gets `share` of
    /// it; once every `cd`.
    Spreads { share: f32, radius: f32, cd: f32 },
}

/// What readies a passive ([`When::Ready`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum By {
    /// Standing still this long.
    Still(f32),
    /// Walking, or dashing, this far.
    Walked(f32),
    /// Casting an ability; it's kept this long.
    Cast(f32),
    /// This long with no enemy champion hurting it: being hurt takes it away.
    Unhurt(f32),
    /// This many attacks landed.
    Attacks(u8),
}

/// What spends it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    /// The next attack that lands, on what it hits; `structures` times over on a structure.
    Attack { structures: u8 },
    /// The next ability that hits an enemy champion.
    Ability,
    /// The next ability cast, on the most hurt ally within `radius` (itself among them).
    Cast { radius: f32 },
    /// At once, whenever it has no shield.
    Unshielded,
}

/// The rank of a passive's values at `level`: the first at 3 (where a match starts), then one more
/// every three levels, the last from 15.
pub const fn rank_at(level: u8) -> u8 {
    let r = level.saturating_sub(super::rules::START_LEVEL) / 3;
    if r > 4 { 4 } else { r }
}

/// `v` `n` times over.
pub fn times(v: &StatMods, n: f32) -> StatMods {
    StatMods {
        hp: v.hp * n,
        mana: v.mana * n,
        ad: v.ad * n,
        ap: v.ap * n,
        armor: v.armor * n,
        mr: v.mr * n,
        attack_speed: v.attack_speed * n,
        move_speed: v.move_speed * n,
        move_share: v.move_share * n,
        haste: v.haste * n,
        lifesteal: v.lifesteal * n,
        hp_regen: v.hp_regen * n,
    }
}
