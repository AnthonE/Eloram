//! Every champion's passive (`el_sim::content::passives`), played: what sets it off, what it does,
//! and what doesn't.
#![allow(clippy::disallowed_types, clippy::disallowed_methods, clippy::disallowed_macros)]

mod common;

use el_proto::{Aim, Order, UnitRef};
use el_sim::content::Op;
use el_sim::content::champions::CHAMPIONS;
use el_sim::content::passives::{By, On, When, rank_at};
use el_sim::events::Event;
use el_sim::game::SeatInput;
use el_sim::map::{self, MID_Y};
use el_sim::missile::Source;
use el_sim::path::PathScratch;
use el_sim::units::{SEATS, structure, structure_slot};
use el_sim::{Match, ticks};
use glam::Vec2;

fn champ(name: &str) -> u8 {
    CHAMPIONS.iter().position(|c| c.name == name).expect("a champion") as u8
}

/// Someone whose passive does nothing by itself, in every seat but those given.
fn cast(who: &[(usize, &str)]) -> [u8; SEATS] {
    let mut picks = [champ("Kesh"); SEATS];
    for &(seat, name) in who {
        picks[seat] = champ(name);
    }
    picks
}

/// A stage: a match past its gates, every champion on its own platform, whole and well fed.
struct Stage {
    m: Match,
    s: PathScratch,
    /// What passives dealt and gave: seat's champion, who to, how much.
    dealt: Vec<(u8, usize, f32)>,
    healed: Vec<(u8, usize, f32)>,
    shielded: Vec<(u8, usize, f32)>,
}

impl Stage {
    fn new(who: &[(usize, &str)]) -> Stage {
        let mut m = Match::new(common::map(), 1, cast(who));
        // Gold Fever: it changes no fight.
        m.set_headliner(2);
        m.tick = ticks(16.0);
        let mut st =
            Stage { m, s: PathScratch::new(), dealt: Vec::new(), healed: Vec::new(), shielded: Vec::new() };
        for s in 0..SEATS {
            st.m.champs[s].ranks = [1; 4];
            st.give(s, &[Order::Hold]);
        }
        st.clear();
        st
    }

    fn clear(&mut self) {
        self.dealt.clear();
        self.healed.clear();
        self.shielded.clear();
    }

    fn step(&mut self, inputs: &[SeatInput; SEATS]) {
        self.m.step(inputs, &mut self.s);
        for e in self.m.events.as_slice() {
            match *e {
                Event::Damage { target, amount, from: Source::Passive(c), .. } => {
                    self.dealt.push((c, usize::from(target), amount));
                }
                Event::Heal { target, amount, from: Source::Passive(c) } => {
                    self.healed.push((c, usize::from(target), amount));
                }
                Event::Shield { target, amount, from: Source::Passive(c) } => {
                    self.shielded.push((c, usize::from(target), amount));
                }
                _ => {}
            }
        }
    }

    fn wait(&mut self, secs: f32) {
        for _ in 0..ticks(secs) {
            self.step(&[SeatInput::default(); SEATS]);
        }
    }

    fn give(&mut self, seat: usize, orders: &[Order]) {
        let mut inputs = [SeatInput::default(); SEATS];
        for o in orders {
            inputs[seat].push(o.quantized());
        }
        self.step(&inputs);
    }

    fn put(&mut self, seat: usize, at: Vec2) {
        self.m.units[seat].pos = at;
        self.m.units[seat].path.clear();
    }

    fn unit(&self, i: usize) -> UnitRef {
        UnitRef { slot: i as u8, generation: self.m.units[i].generation as u8 }
    }

    /// Seat 5's, in the lane's middle, held so it doesn't fight back.
    fn dummy(&mut self, seat: usize, at: Vec2) {
        self.put(seat, at);
        self.m.units[seat].cc.stun = u32::MAX;
        self.m.units[seat].hp = self.m.units[seat].stats.max_hp;
    }

    /// `seat` attacks `at` until `n` have landed.
    fn attacks(&mut self, seat: usize, at: usize, n: u16) {
        let want = self.m.champs[seat].auto_hits + n;
        let unit = self.unit(at);
        self.give(seat, &[Order::Attack { unit }]);
        for _ in 0..ticks(20.0) {
            if self.m.champs[seat].auto_hits >= want {
                self.give(seat, &[Order::Stop, Order::Hold]);
                return;
            }
            self.m.units[at].hp = self.m.units[at].stats.max_hp;
            self.step(&[SeatInput::default(); SEATS]);
        }
        panic!("{n} attacks never landed");
    }

    /// `seat` casts `slot`, ready and paid for, and it lands.
    fn casts(&mut self, seat: usize, slot: u8, aim: Aim) {
        // A tick first: whoever was just put somewhere is seen there.
        self.step(&[SeatInput::default(); SEATS]);
        self.m.champs[seat].ready = [0; 6];
        self.m.units[seat].mana = self.m.units[seat].stats.max_mana;
        self.give(seat, &[Order::Cast { slot, aim }]);
        self.wait(1.0);
    }
}

const MID: Vec2 = Vec2::new(7_000.0, MID_Y);

fn near(d: f32) -> Vec2 {
    MID + Vec2::new(d, 0.0)
}

/// The first ranks' base damage of a champion's passive, as raw.
fn base(name: &str, rank: usize) -> f32 {
    CHAMPIONS[usize::from(champ(name))]
        .passive
        .hit
        .iter()
        .chain(CHAMPIONS[usize::from(champ(name))].passive.own)
        .find_map(|o| match o {
            Op::Damage { base, .. } | Op::Heal { base, .. } | Op::Shield { base, .. } => Some(base[rank]),
            _ => None,
        })
        .expect("it deals, heals or shields")
}

#[test]
fn every_champion_has_one_of_its_own() {
    for (i, a) in CHAMPIONS.iter().enumerate() {
        assert!(!a.passive.name.is_empty());
        for b in &CHAMPIONS[i + 1..] {
            assert_ne!(a.passive.name, b.passive.name);
            assert!(a.passive.when != b.passive.when, "{} and {} wait for the same thing", a.name, b.name);
        }
        // Something comes of it.
        let acts = !a.passive.hit.is_empty() || !a.passive.own.is_empty();
        let of_itself =
            matches!(a.passive.when, When::Stacks { .. } | When::Grows { .. } | When::Spreads { .. });
        assert!(acts || of_itself, "{}'s does nothing", a.name);
        // What it leaves on enemies fits the owner's wire (`own.rs`: three bits of marks).
        if let When::Marks { stacks, .. } = a.passive.when {
            assert!(stacks < 8);
        }
    }
    assert_eq!([3, 5, 6, 9, 12, 15, 18].map(rank_at), [0, 0, 1, 2, 3, 4, 4]);
}

#[test]
fn long_patience_stands_then_shoots() {
    let mut t = Stage::new(&[(0, "Vessa")]);
    t.put(0, MID);
    t.dummy(5, near(400.0));
    // Walking, never ready.
    for k in 0..4 {
        t.give(0, &[Order::Move { to: MID + Vec2::new(0.0, if k % 2 == 0 { 400.0 } else { -400.0 }) }]);
        t.wait(0.9);
    }
    assert!(!t.m.champs[0].passive_ready(t.m.tick));
    t.put(0, MID);
    t.give(0, &[Order::Stop]);
    t.clear();
    t.wait(1.6);
    t.attacks(0, 5, 1);
    assert_eq!(t.dealt.iter().filter(|d| d.1 == 5).count(), 1, "{:?}", t.dealt);
}

#[test]
fn second_cinder_bursts_on_the_second_ability() {
    let mut t = Stage::new(&[(0, "Orrin")]);
    t.put(0, MID);
    t.dummy(5, near(500.0));
    t.casts(0, 0, Aim::Point(near(500.0)));
    assert!(t.dealt.is_empty(), "the first only leaves it");
    assert_eq!(t.m.champs[0].passive.marks[0].n, 1);
    t.casts(0, 1, Aim::Point(near(500.0)));
    assert_eq!(t.dealt.len(), 1, "{:?}", t.dealt);
    assert_eq!(t.m.champs[0].passive.marks[0].n, 0, "and it's gone");
    // Left too long, it goes out.
    t.casts(0, 0, Aim::Point(near(500.0)));
    t.wait(8.0);
    t.casts(0, 0, Aim::Point(near(500.0)));
    assert_eq!(t.dealt.len(), 1);
}

#[test]
fn deep_stone_comes_back_when_left_alone() {
    let mut t = Stage::new(&[(0, "Brakka"), (5, "Marret")]);
    t.wait(1.0);
    assert!(t.m.units[0].shield >= base("Brakka", 0) - 1.0, "whole from the start");
    t.put(0, MID);
    t.m.units[0].cc.stun = u32::MAX;
    t.put(5, near(500.0));
    t.attacks(5, 0, 3);
    assert!(t.m.units[0].shield <= 0.0, "broken");
    t.put(5, map::spawn_point(1, 0));
    t.clear();
    t.wait(6.0);
    assert!(t.shielded.is_empty(), "not yet");
    t.wait(3.0);
    assert_eq!(t.shielded.len(), 1);
}

#[test]
fn a_takedown_answers_kesh_sable_and_brun() {
    for name in ["Kesh", "Sable", "Brun"] {
        let mut t = Stage::new(&[(0, name), (5, "Mira")]);
        t.put(0, MID);
        t.dummy(5, near(150.0));
        let now = t.m.tick;
        t.m.champs[0].ready = [now + 600; 6];
        t.m.units[0].hp *= 0.3;
        let (gold, ad) = (t.m.champs[0].gold, t.m.units[0].stats.ad);
        t.m.units[5].hp = 1.0;
        t.give(0, &[Order::Attack { unit: t.unit(5) }]);
        t.wait(1.5);
        assert!(!t.m.units[5].alive, "{name} killed it");
        let c = &t.m.champs[0];
        match name {
            "Kesh" => {
                assert!(c.ready[1] <= t.m.tick, "Shadow Step is back");
                assert!(c.ready[0] > t.m.tick + 300, "and nothing else");
                assert_eq!(t.healed.len(), 1);
            }
            "Sable" => {
                for k in 0..4 {
                    assert!((now + 280..now + 360).contains(&c.ready[k]), "half of what was left: {k}");
                }
                assert_eq!(c.ready[4], now + 600, "the summoner spells keep theirs");
                assert!(c.gold > gold + 335.0, "the fee, over the kill's 300");
            }
            _ => {
                let When::Grows { each, .. } = CHAMPIONS[usize::from(champ("Brun"))].passive.when else {
                    panic!()
                };
                assert!((t.m.units[0].stats.ad - ad - each.ad).abs() < 0.01);
                // It's for good: through a death, and to its most.
                t.m.champs[0].passive.charge = 99.0;
                t.m.units[0].hp = 1.0;
                t.put(0, map::spawn_point(1, 0));
                t.wait(1.0);
                assert!(!t.m.units[0].alive);
                t.wait(15.0);
                assert!(t.m.units[0].alive && t.m.champs[0].passive.charge == 99.0);
            }
        }
    }
}

#[test]
fn lanternlight_is_an_ally_s_to_take() {
    let mut t = Stage::new(&[(0, "Liora"), (1, "Marret")]);
    t.put(0, MID);
    t.dummy(5, near(400.0));
    t.attacks(0, 5, 2);
    t.wait(0.5);
    assert!(t.dealt.is_empty(), "her own attacks light it and don't take it");
    t.put(1, near(50.0));
    t.m.units[1].hp *= 0.5;
    t.attacks(1, 5, 1);
    assert_eq!(t.dealt.len(), 1);
    assert_eq!((t.dealt[0].0, t.dealt[0].1), (champ("Liora"), 5));
    assert_eq!(t.healed.first().map(|h| h.1), Some(1), "who struck is healed");
    t.attacks(0, 5, 1);
    t.attacks(1, 5, 1);
    assert_eq!(t.dealt.len(), 1, "not lit again so soon");
}

#[test]
fn a_cast_readies_talmar_s_and_torek_s_next_attack() {
    for name in ["Talmar", "Torek"] {
        let mut t = Stage::new(&[(0, name)]);
        t.put(0, MID);
        t.dummy(5, near(150.0));
        t.m.units[0].hp *= 0.5;
        t.attacks(0, 5, 1);
        assert!(t.dealt.is_empty(), "{name}: not without a cast");
        t.casts(0, 1, Aim::Point(near(2_000.0)));
        t.clear();
        t.attacks(0, 5, 2);
        assert_eq!(t.dealt.len(), 1, "{name}: once a cast");
        assert_eq!(t.healed.len(), usize::from(name == "Talmar"));
        // Kept only so long.
        t.casts(0, 1, Aim::Point(near(2_000.0)));
        t.wait(4.0);
        t.clear();
        t.attacks(0, 5, 1);
        assert!(t.dealt.is_empty(), "{name}: it went out");
    }
    // Torek's lands twice on a structure.
    let mut t = Stage::new(&[(0, "Torek")]);
    let turret = structure_slot(1, structure::OUTER);
    let at = t.m.units[turret].pos;
    t.put(0, at - Vec2::new(500.0, 0.0));
    t.m.units[0].hp = 1e6;
    t.casts(0, 2, Aim::None);
    t.attacks(0, turret, 1);
    assert_eq!(t.dealt.iter().filter(|d| d.1 == turret).count(), 2);
}

#[test]
fn the_quiet_between_is_lost_when_she_s_hurt() {
    let mut t = Stage::new(&[(0, "Seren"), (6, "Marret")]);
    t.put(0, MID);
    t.dummy(5, near(500.0));
    t.casts(0, 0, Aim::Point(near(500.0)));
    assert_eq!(t.dealt.len(), 1, "quiet from the start");
    t.casts(0, 0, Aim::Point(near(500.0)));
    assert_eq!(t.dealt.len(), 1, "and spent");
    t.wait(4.5);
    t.put(6, near(-500.0));
    t.attacks(6, 0, 1);
    t.put(6, map::spawn_point(1, 1));
    t.casts(0, 0, Aim::Point(near(500.0)));
    assert_eq!(t.dealt.len(), 1, "hurt: it starts over");
    t.wait(5.0);
    t.casts(0, 0, Aim::Point(near(500.0)));
    assert_eq!(t.dealt.len(), 2);
}

#[test]
fn the_fifth_toll_rings_for_everyone_near() {
    let mut t = Stage::new(&[(0, "Hollis"), (6, "Marret")]);
    t.put(0, MID);
    t.m.units[0].hp = 1e6;
    t.m.units[0].cc.stun = u32::MAX;
    t.dummy(5, near(200.0));
    t.put(6, near(550.0));
    // (Marret's own passive is on her fourth, and isn't a blow of its own to him.)
    let rung = |t: &Stage| -> Vec<usize> {
        t.dealt.iter().filter(|d| d.0 == champ("Hollis")).map(|d| d.1).collect()
    };
    t.attacks(6, 0, 4);
    assert!(rung(&t).is_empty());
    t.attacks(6, 0, 1);
    t.wait(0.1);
    assert_eq!(rung(&t), [5], "who's in reach, not who's past it");
}

#[test]
fn banked_embers_stack_and_go_out() {
    let mut t = Stage::new(&[(0, "Vire")]);
    t.put(0, MID);
    t.dummy(5, near(150.0));
    let When::Stacks { most, secs, each } = CHAMPIONS[usize::from(champ("Vire"))].passive.when else {
        panic!()
    };
    let ad = t.m.units[0].stats.ad;
    t.attacks(0, 5, 2);
    t.wait(0.1);
    assert!((t.m.units[0].stats.ad - ad - 2.0 * each.ad).abs() < 0.01);
    t.attacks(0, 5, 8);
    t.wait(0.1);
    assert!((t.m.units[0].stats.ad - ad - f32::from(most) * each.ad).abs() < 0.01, "no more than its most");
    t.put(0, map::spawn_point(0, 0));
    t.wait(secs + 0.2);
    assert!((t.m.units[0].stats.ad - ad).abs() < 0.01, "and out");
}

#[test]
fn milestones_shield_the_most_hurt() {
    let mut t = Stage::new(&[(0, "Oda")]);
    t.put(0, MID);
    t.put(1, near(200.0));
    t.put(2, near(-200.0));
    t.m.units[2].hp *= 0.4;
    t.casts(0, 3, Aim::None);
    assert!(t.shielded.is_empty(), "she hasn't walked");
    // (Her ultimate's haste has gone by then.)
    t.wait(4.0);
    for k in 0..5 {
        t.give(0, &[Order::Move { to: near(if k % 2 == 0 { 300.0 } else { -100.0 }) }]);
        t.wait(1.3);
    }
    assert!(t.m.champs[0].passive_ready(t.m.tick));
    t.m.units[2].hp = t.m.units[2].stats.max_hp * 0.4;
    t.casts(0, 3, Aim::None);
    assert_eq!(t.shielded.iter().map(|s| s.1).collect::<Vec<_>>(), [2]);
}

#[test]
fn last_round_is_every_fourth() {
    let mut t = Stage::new(&[(0, "Marret")]);
    t.put(0, MID);
    t.dummy(5, near(400.0));
    t.attacks(0, 5, 3);
    assert!(t.dealt.is_empty());
    t.attacks(0, 5, 1);
    assert_eq!(t.dealt.len(), 1);
    t.attacks(0, 5, 4);
    assert_eq!(t.dealt.len(), 2);
}

#[test]
fn fault_lines_wants_them_slowed_already() {
    let mut t = Stage::new(&[(0, "Nimra")]);
    t.put(0, MID);
    t.dummy(5, near(400.0));
    t.m.units[5].cc = Default::default();
    t.give(5, &[Order::Hold]);
    let at = t.unit(5);
    t.casts(0, 2, Aim::Unit(at));
    assert!(t.dealt.is_empty(), "her own root doesn't count for the hit it came with");
    t.m.units[5].cc.slow_until = t.m.tick + 300;
    t.m.units[5].cc.slow = 0.3;
    t.casts(0, 2, Aim::Unit(at));
    assert_eq!(t.dealt.len(), 1);
    t.casts(0, 2, Aim::Unit(at));
    assert_eq!(t.dealt.len(), 1, "once every three seconds");
}

#[test]
fn thick_skull_answers_being_held() {
    let mut t = Stage::new(&[(0, "Gorum")]);
    t.wait(1.0);
    assert!(t.shielded.is_empty());
    t.m.units[0].cc.root = t.m.tick + 60;
    t.wait(4.0);
    assert_eq!(t.shielded.len(), 1);
    t.m.units[0].cc.root = t.m.tick + 60;
    t.wait(2.0);
    assert_eq!(t.shielded.len(), 1, "not so soon again");
}

#[test]
fn sworn_shield_goes_to_an_ally_in_trouble() {
    let mut t = Stage::new(&[(0, "Pell")]);
    t.put(0, MID);
    t.put(1, near(300.0));
    t.put(2, near(1_500.0));
    t.m.units[2].hp *= 0.1;
    t.wait(0.5);
    assert!(t.shielded.is_empty(), "too far");
    t.m.units[1].hp *= 0.3;
    t.wait(0.5);
    assert_eq!(t.shielded.iter().map(|s| s.1).collect::<Vec<_>>(), [1]);
}

#[test]
fn second_flowering_heals_another() {
    let mut t = Stage::new(&[(0, "Ulla")]);
    for (s, d) in [(0, 0.0), (1, 200.0), (2, -200.0), (3, 300.0)] {
        t.put(s, near(d));
        t.m.units[s].hp *= [1.0, 0.5, 0.3, 0.6][s];
    }
    let ally = t.unit(1);
    t.casts(0, 1, Aim::Unit(ally));
    assert_eq!(t.healed.iter().map(|h| h.1).collect::<Vec<_>>(), [2], "the most hurt of the others");
    t.wait(1.0);
    t.clear();
    t.casts(0, 1, Aim::None);
    assert!(t.healed.is_empty(), "healing herself spreads to no one");
}

#[test]
fn running_start_is_walked_up() {
    let mut t = Stage::new(&[(0, "Sefa")]);
    t.put(0, MID);
    t.give(0, &[Order::Move { to: near(700.0) }]);
    t.wait(2.5);
    assert!(t.m.champs[0].passive_ready(t.m.tick));
    let here = t.m.units[0].pos;
    t.dummy(5, here + Vec2::new(150.0, 0.0));
    t.attacks(0, 5, 2);
    assert_eq!(t.dealt.len(), 1);
}

#[test]
fn long_wick_burns_six_times_and_doesn_t_pile_up() {
    let mut t = Stage::new(&[(0, "Mira")]);
    t.put(0, MID);
    t.dummy(5, near(400.0));
    let at = t.unit(5);
    t.casts(0, 0, Aim::Unit(at));
    t.wait(4.0);
    assert_eq!(t.dealt.len(), 6, "{:?}", t.dealt);
    // Lit again while it burns, it burns on, no faster.
    t.clear();
    t.casts(0, 0, Aim::Unit(at));
    t.casts(0, 0, Aim::Unit(at));
    t.wait(4.0);
    assert!((7..=9).contains(&t.dealt.len()), "{}", t.dealt.len());
}

/// Its values go up with its champion's level.
#[test]
fn a_passive_grows_with_the_level() {
    let at = |level: u8| {
        let mut t = Stage::new(&[(0, "Gorum")]);
        t.m.champs[0].level = level;
        t.m.units[0].cc.root = t.m.tick + 60;
        t.wait(0.5);
        t.shielded[0].2
    };
    assert_eq!([3, 6, 18].map(at), [base("Gorum", 0), base("Gorum", 1), base("Gorum", 4)]);
}

/// Every kind of trigger is some champion's.
#[test]
fn none_of_the_vocabulary_is_unused() {
    let by = |f: fn(&When) -> bool| CHAMPIONS.iter().any(|c| f(&c.passive.when));
    assert!(by(|w| matches!(w, When::Ready { by: By::Still(_), .. })));
    assert!(by(|w| matches!(w, When::Ready { by: By::Walked(_), on: On::Attack { .. } })));
    assert!(by(|w| matches!(w, When::Ready { by: By::Walked(_), on: On::Cast { .. } })));
    assert!(by(|w| matches!(w, When::Ready { by: By::Cast(_), .. })));
    assert!(by(|w| matches!(w, When::Ready { by: By::Unhurt(_), on: On::Unshielded })));
    assert!(by(|w| matches!(w, When::Ready { by: By::Unhurt(_), on: On::Ability })));
    assert!(by(|w| matches!(w, When::Ready { by: By::Attacks(_), .. })));
}
