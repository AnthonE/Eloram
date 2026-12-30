//! The server's bots playing for their team (`el_sim::bot`): who a heal goes to, whom an enchanter
//! stands by, whom a tank turns back for. A bot's orders are read as it gives them; most aren't
//! stepped.
#![allow(clippy::disallowed_types, clippy::disallowed_methods, clippy::disallowed_macros)]

mod common;

use el_proto::{Aim, Order};
use el_sim::content::champions::CHAMPIONS;
use el_sim::game::SeatInput;
use el_sim::map::{self, MID_Y};
use el_sim::path::PathScratch;
use el_sim::units::{SEATS, structure, structure_slot, team_of_seat};
use el_sim::{Match, bot, ticks};
use glam::Vec2;

const MID: Vec2 = Vec2::new(7_000.0, MID_Y);

fn at(d: f32) -> Vec2 {
    MID + Vec2::new(d, 0.0)
}

/// Dawn's five as given, Dusk's five Kesh; everyone on their own platform but those placed, every
/// rank learnt, and a tick stepped so each side sees who's there.
fn stage(dawn: [&str; 5], placed: &[(usize, Vec2)]) -> Match {
    let champ = |n: &str| CHAMPIONS.iter().position(|c| c.name == n).expect("a champion") as u8;
    let picks = std::array::from_fn(|s| champ(if s < 5 { dawn[s] } else { "Kesh" }));
    let mut m = Match::new(common::map(), 1, picks);
    m.set_headliner(2);
    m.tick = ticks(16.0);
    for s in 0..SEATS {
        m.champs[s].ranks = [1; 4];
        m.champs[s].points = 0;
        m.units[s].pos = map::spawn_point(team_of_seat(s), s % 5);
        // Held where they're put (who's asked is let go).
        m.units[s].cc.stun = m.tick + 3;
    }
    for &(s, p) in placed {
        m.units[s].pos = p;
    }
    m.step(&[SeatInput::default(); SEATS], &mut PathScratch::new());
    m
}

/// What `seat`'s bot orders on its next thought, without its growing (cards, points, the shop).
fn asks(m: &mut Match, seat: usize) -> Vec<Order> {
    let mut scratch = PathScratch::new();
    for _ in 0..bot::THINK_EVERY {
        let mut out = SeatInput::default();
        bot::think(m, seat, &mut out);
        if out.n > 0 {
            return out.orders().to_vec();
        }
        for s in 0..SEATS {
            m.units[s].cc.stun = m.tick + 3;
        }
        m.step(&[SeatInput::default(); SEATS], &mut scratch);
    }
    Vec::new()
}

fn hurt(m: &mut Match, seat: usize, left: f32) {
    m.units[seat].hp = m.units[seat].stats.max_hp * left;
}

/// Where an ability's cast is aimed: at a seat's champion, a place, or no one.
fn cast(orders: &[Order]) -> Option<(u8, Aim)> {
    orders.iter().find_map(|o| match *o {
        Order::Cast { slot, aim } => Some((slot, aim)),
        _ => None,
    })
}

#[test]
fn a_heal_goes_to_whoever_is_hurt_before_anything_at_an_enemy() {
    // Ulla, two allies in reach, an enemy in reach of her Sap.
    let mut m = stage(
        ["Ulla", "Vessa", "Brun", "Brun", "Brun"],
        &[(0, MID), (1, at(200.0)), (2, at(300.0)), (5, at(700.0))],
    );
    hurt(&mut m, 1, 0.6);
    hurt(&mut m, 2, 0.4);
    m.champs[0].ready[3] = u32::MAX;
    let (slot, aim) = cast(&asks(&mut m, 0)).expect("a cast");
    assert_eq!(slot, 1, "Bloom");
    assert!(matches!(aim, Aim::Unit(u) if u.slot == 2), "on the most hurt: {aim:?}");
    // No one hurt: Sap, at the enemy.
    for s in 0..5 {
        hurt(&mut m, s, 1.0);
    }
    m.champs[0].ready[2] = u32::MAX;
    let (slot, _) = cast(&asks(&mut m, 0)).expect("a cast");
    assert_eq!(slot, 0);
}

#[test]
fn out_of_a_fight_it_heals_only_with_mana_to_spare() {
    let mut m = stage(["Ulla", "Vessa", "Brun", "Brun", "Brun"], &[(0, MID), (1, at(200.0))]);
    hurt(&mut m, 1, 0.5);
    assert!(matches!(cast(&asks(&mut m, 0)), Some((1, Aim::Unit(u))) if u.slot == 1));
    m.units[0].mana = m.units[0].stats.max_mana * 0.3;
    assert_eq!(cast(&asks(&mut m, 0)), None);
}

#[test]
fn a_sanctuary_is_laid_under_an_ally_not_an_enemy() {
    let mut m =
        stage(["Liora", "Vessa", "Brun", "Brun", "Brun"], &[(0, MID), (1, at(-400.0)), (5, at(300.0))]);
    hurt(&mut m, 1, 0.4);
    m.units[1].cc.immune = u32::MAX;
    let (slot, aim) = cast(&asks(&mut m, 0)).expect("a cast");
    assert_eq!(slot, 3);
    let Aim::Point(p) = aim else { panic!("{aim:?}") };
    assert!((p - at(-400.0)).length() < 5.0, "laid at {p}");
}

#[test]
fn an_enchanter_stands_by_the_carry_and_doesn_t_give_chase() {
    // Its abilities spent, an enemy it could catch and its carry the other way.
    let mut m = stage(
        ["Mira", "Brun", "Vessa", "Seren", "Brun"],
        &[(0, MID), (1, at(500.0)), (2, at(-900.0)), (5, at(1_000.0))],
    );
    m.champs[0].ready = [u32::MAX; 6];
    let orders = asks(&mut m, 0);
    let Some(Order::Move { to }) = orders.last().copied() else { panic!("{orders:?}") };
    assert!((to - at(-900.0)).length() < 200.0, "to Vessa's side, not after the enemy: {to}");
    // A fighter in the same place goes after it.
    let mut m = stage(
        ["Brun", "Brun", "Vessa", "Seren", "Brun"],
        &[(0, MID), (1, at(500.0)), (2, at(-900.0)), (5, at(1_000.0))],
    );
    m.champs[0].ready = [u32::MAX; 6];
    assert!(matches!(asks(&mut m, 0).last(), Some(Order::Attack { unit }) if unit.slot == 5));
}

#[test]
fn a_second_enchanter_takes_the_second_carry() {
    let placed = [(0, MID), (1, MID), (2, at(-1_200.0)), (3, at(1_200.0)), (5, at(200.0))];
    let mut m = stage(["Mira", "Ulla", "Vessa", "Seren", "Brun"], &placed);
    for s in 0..2 {
        m.champs[s].ready = [u32::MAX; 6];
    }
    let to = |orders: Vec<Order>| match orders.last() {
        Some(Order::Move { to }) => *to,
        o => panic!("{o:?}"),
    };
    let (a, b) = (to(asks(&mut m, 0)), to(asks(&mut m, 1)));
    assert!(a.x < MID.x && b.x > MID.x, "Vessa has one and Seren the other: {a} {b}");
}

#[test]
fn a_tank_turns_back_for_a_carry_who_s_dived() {
    // One enemy near the tank, another on Vessa behind it.
    let placed = [(0, MID), (1, at(-700.0)), (5, at(250.0)), (6, at(-600.0))];
    let mut m = stage(["Gorum", "Vessa", "Brun", "Brun", "Brun"], &placed);
    m.champs[0].ready = [u32::MAX; 6];
    assert!(
        matches!(asks(&mut m, 0).last(), Some(Order::Attack { unit }) if unit.slot == 6),
        "Vessa's diver"
    );
    // Left alone, it takes who's nearest.
    m.units[6].pos = map::spawn_point(1, 1);
    assert!(matches!(asks(&mut m, 0).last(), Some(Order::Attack { unit }) if unit.slot == 5));
}

#[test]
fn a_won_fight_is_ended_on_the_structure_in_front_of_it() {
    // Dusk's outer turret in reach, one of Dusk's back to defend it.
    let turret = structure_slot(1, structure::OUTER);
    let mut m = stage(["Vessa", "Brun", "Brun", "Brun", "Brun"], &[]);
    let by = m.units[turret].pos - Vec2::new(550.0, 0.0);
    m.units[0].pos = by;
    m.units[5].pos = by + Vec2::new(-200.0, 150.0);
    m.step(&[SeatInput::default(); SEATS], &mut PathScratch::new());
    m.champs[0].ready = [u32::MAX; 6];
    // Five against five: the defender is the fight.
    assert!(matches!(asks(&mut m, 0).last(), Some(Order::Attack { unit }) if unit.slot == 5));
    // Three of theirs down: the turret is.
    for s in 7..SEATS {
        m.units[s].alive = false;
        m.champs[s].dead_until = u32::MAX;
    }
    assert!(
        matches!(asks(&mut m, 0).last(), Some(Order::Attack { unit }) if usize::from(unit.slot) == turret)
    );
}

#[test]
fn a_bot_answers_only_what_its_team_sees() {
    // An enemy on the carry, and no one's sight on it: the tank doesn't turn.
    let placed = [(0, MID), (1, at(-700.0)), (5, at(250.0)), (6, at(-600.0))];
    let mut m = stage(["Gorum", "Vessa", "Brun", "Brun", "Brun"], &placed);
    m.champs[0].ready = [u32::MAX; 6];
    m.vision.units[0].set(6, false);
    let mut out = SeatInput::default();
    while out.n == 0 {
        m.tick += 1;
        bot::think(&m, 0, &mut out);
    }
    assert!(
        matches!(out.orders().last(), Some(Order::Attack { unit }) if unit.slot == 5),
        "{:?}",
        out.orders()
    );
}
