//! Mayhem's headliners: one match-wide change a game, drawn from the match's seed, the same for
//! all ten (`docs/DESIGN.md`, "Mayhem: augments").

use super::StatMods;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadlinerDef {
    pub name: &'static str,
    /// What it changes, in a line for the page.
    pub blurb: &'static str,
    /// Added to every champion's stats.
    pub mods: StatMods,
    /// Passive gold, as a multiple.
    pub gold: f32,
    /// Death timers, as a multiple, for a death before [`HeadlinerDef::respawn_until`].
    pub respawn: f32,
    /// The match's second from which death timers are their own again.
    pub respawn_until: f32,
}

/// Short Rest's end. Late, a won fight has to buy the time to cross the map and take a base (about
/// 30 s of walking): with timers halved to the end (20 s at level 18) the defenders were always
/// back first, and more than half of the bots' matches were still going at 40 minutes.
const SHORT_REST_UNTIL: f32 = 12.0 * 60.0;

const fn headliner(name: &'static str, blurb: &'static str, mods: StatMods) -> HeadlinerDef {
    HeadlinerDef { name, blurb, mods, gold: 1.0, respawn: 1.0, respawn_until: 0.0 }
}

const Z: StatMods = StatMods::ZERO;

pub const HEADLINERS: [HeadlinerDef; 6] = [
    headliner("Swift Winds", "Every champion moves 15% faster.", StatMods { move_share: 0.15, ..Z }),
    headliner("Clockwork", "Every champion has 40 ability haste.", StatMods { haste: 40.0, ..Z }),
    HeadlinerDef { gold: 2.0, ..headliner("Gold Fever", "Passive gold comes twice as fast.", Z) },
    HeadlinerDef {
        respawn: 0.5,
        respawn_until: SHORT_REST_UNTIL,
        ..headliner("Short Rest", "Death timers are halved until 12:00.", Z)
    },
    headliner(
        "Iron Age",
        "Every champion has 500 more health, 20 armour and 20 magic resist.",
        StatMods { hp: 500.0, armor: 20.0, mr: 20.0, ..Z },
    ),
    headliner(
        "Sharp Edges",
        "Every champion has 20 attack damage and 40 ability power more.",
        StatMods { ad: 20.0, ap: 40.0, ..Z },
    ),
];
