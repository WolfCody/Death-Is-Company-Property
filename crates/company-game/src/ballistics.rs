// SPDX-License-Identifier: GPL-3.0-or-later
//! World-space swept rounds. The camera selects a convergence point only.
use super::*;
use wolf_engine::trauma::{self, Plate};

type Point = [f32; 3];
const RANGE: f32 = 40.;
// At 150 m/s even a diagonal crossing finishes before the next VK8 shot.
// Spare slots allow a weapon swap while the last volley is still in flight.
pub(super) const CAPACITY: usize = 8 + 4 * wolf_engine::guntest_weapon::MAX_GUARDS;
#[derive(Clone, Copy, Debug)]
pub(super) struct Round {
    pub trace: DrillTrace,
    direction: Point,
    remaining: f32,
    speed: f32,
    source: Source,
}
#[derive(Clone, Copy, Debug)]
enum Source {
    Player(u16),
    Guard(usize, f32),
}
struct Contact {
    distance: f32,
    actor: Option<usize>,
}

fn along(p: Point, dir: Point, d: f32) -> Point {
    std::array::from_fn(|k| p[k] + dir[k] * d)
}
fn segment(a: Point, b: Point) -> (Point, f32) {
    let delta: Point = std::array::from_fn(|k| b[k] - a[k]);
    let len = delta.iter().map(|x| x * x).sum::<f32>().sqrt();
    (delta.map(|x| x / len.max(1e-7)), len)
}

impl Drill {
    // Parameterize in 3D metres even when the horizontal projection is tiny.
    fn contact(&self, p: Point, dir: Point, max: f32, guards: bool) -> Option<Contact> {
        let eye = Vec2::new(p[0], p[1]);
        let xy = Vec2::new(dir[0], dir[1]);
        let len = xy.length();
        let mut best = f32::INFINITY;
        if len > 1e-6 {
            if let Some(hit) = raycast::cast(&self.arena, eye, xy, max * len) {
                best = hit.distance / len;
            }
        }
        if dir[2].abs() > 1e-6 {
            let plane = if dir[2] > 0. { CEILING } else { 0. };
            best = best.min((plane - p[2]) / dir[2]);
        }
        if !guards {
            return (best <= max).then_some(Contact {
                distance: best.max(0.),
                actor: None,
            });
        }
        let mut actor = None;
        for (i, a) in self.enemy_frames().enumerate() {
            if a.health == 0 {
                continue;
            }
            let rel = a.eye() - eye;
            let mut near = 0_f32;
            let mut far = best;
            if len > 1e-6 {
                let unit = xy * (1. / len);
                let d = dot(rel, unit);
                let normal = rel - unit * d;
                let r2 = TARGET_RADIUS.powi(2) - dot(normal, normal);
                if r2 < 0. {
                    continue;
                }
                let chord = r2.sqrt();
                near = near.max((d - chord) / len);
                far = far.min((d + chord) / len);
            } else if rel.length() > TARGET_RADIUS {
                continue;
            }
            if dir[2].abs() > 1e-6 {
                let lo = (0.02 - p[2]) / dir[2];
                let hi = (TARGET_HEIGHT - p[2]) / dir[2];
                near = near.max(lo.min(hi));
                far = far.min(lo.max(hi));
            } else if !(0.02..=TARGET_HEIGHT).contains(&p[2]) {
                continue;
            }
            if near < far && near <= max {
                actor = Some(i);
                best = near;
            }
        }
        (best <= max).then_some(Contact {
            distance: best.max(0.),
            actor,
        })
    }

    fn muzzle(&self) -> Point {
        let socket = if self.pistol() {
            wolf_engine::wf516::pm::MUZZLE
        } else if self.shotgun() {
            wolf_engine::wf516::VK8_MUZZLE
        } else {
            wolf_engine::wf516::field_mesh()
                .map(|m| m.muzzle_socket)
                .unwrap_or([2.5856, 0., 0.])
        };
        let camera = self.view();
        let (right, forward) = basis(camera.yaw);
        let eye = Vec2::new(camera.x, camera.y);
        let local =
            Wf516Rig::with_sight(self.weapon_motion(), camera.roll, self.sight).point(socket);
        let (sp, cp) = camera.pitch.sin_cos();
        let (sr, cr) = camera.roll.sin_cos();
        let side = local[0] * cr + local[1] * sr;
        let up = -local[0] * sr + local[1] * cr;
        let along = local[2] * cp - up * sp;
        let vertical = local[2] * sp + up * cp;

        // Foreground proportions are about three times the station scale.
        // A uniform perspective rescale preserves the socket's screen pixel.
        const WORLD: f32 = 0.32;
        let start = eye + (forward * along + right * side) * WORLD;
        [start.x, start.y, camera.z + vertical * WORLD]
    }

    pub(super) fn fire(&mut self, view: DrillView) {
        let eye = [view.x, view.y, view.z];
        let (sp, cp) = view.pitch.sin_cos();
        let (right, ahead) = basis(view.yaw);
        let [x, y] = self.aim_offset();
        let (sr, cr) = view.roll.sin_cos();
        let (side, up) = (x * cr + y * sr, y * cr - x * sr);
        let scale = (1. + side * side + up * up).sqrt().recip();
        let flat = (ahead * (cp - sp * up) + right * side) * scale;
        let axis = [flat.x, flat.y, (sp + cp * up) * scale];
        let depth = self
            .contact(eye, axis, RANGE, true)
            .map_or(RANGE, |c| c.distance);
        let focus = along(eye, axis, depth);
        let socket = self.muzzle();
        let (barrel, reach) = segment(eye, socket);
        // The foreground mesh has its own depth buffer. If it pokes through
        // something, pull the launch point back to the near side of the solid.
        let blocked = self.contact(eye, barrel, reach, true);
        let (from, axis) = if let Some(c) = &blocked {
            (along(eye, barrel, (c.distance - 0.035).max(0.)), barrel)
        } else {
            let start = if depth < reach + 0.05 {
                along(eye, barrel, depth * 0.72)
            } else {
                socket
            };
            (start, segment(start, focus).0)
        };
        if self.site().is_some() {
            self.puff(from, false)
        }
        let shot = self.weapon_frame.shot;
        let count = shot.map_or(1, |s| s.pellet_count);
        let spread = shot.map_or(0., |s| s.spread_radians) * (1. - 0.18 * self.sight);
        let speed = if count > 1 {
            150.
        } else if self.pistol() {
            165.
        } else {
            220.
        };
        let damage = self.shot_damage();
        let phase = f32::from(self.weapon.magazine()) * 2.39996;
        let flat = axis[0].hypot(axis[1]);
        let right = if flat > 1e-5 {
            [axis[1] / flat, -axis[0] / flat, 0.]
        } else {
            [1., 0., 0.]
        };
        let up = [-right[1] * axis[2], right[0] * axis[2], -flat];
        for i in 0..count {
            let direction = if i == 0 || blocked.is_some() {
                axis
            } else {
                let (s, c) = (phase + f32::from(i) * 2.39996).sin_cos();
                let r = spread * (f32::from(i) / f32::from(count - 1)).sqrt();
                segment([0.; 3], along(along(axis, right, r * c), up, r * s)).0
            };
            self.launch(from, direction, speed, Source::Player(damage));
        }
    }
    pub(super) fn guard_fire(&mut self, id: usize, shot: crate::drill_squad::GuardShot) {
        if self.site().is_some() {
            self.puff(shot.from, false)
        }
        self.launch(
            shot.from,
            segment(shot.from, shot.aim).0,
            180.,
            Source::Guard(id, shot.damage),
        );
    }

    fn launch(&mut self, from: Point, direction: Point, speed: f32, source: Source) {
        // At worst 8 pellets plus four overlapping rounds per operator.
        if let Some(slot) = self.rounds.iter_mut().find(|r| r.is_none()) {
            *slot = Some(Round {
                direction,
                remaining: RANGE,
                speed,
                source,
                trace: DrillTrace {
                    from,
                    to: from,
                    age: 0.,
                    impact: false,
                    struck_target: false,
                },
            });
        }
    }

    // Body zones and armour coverage are independent: not every hit in
    // the head or chest zone actually crosses protective equipment.
    fn player_crossing(
        &self,
        from: Point,
        dir: Point,
        limit: f32,
    ) -> Option<(usize, Option<Plate>)> {
        let flat = Vec2::new(dir[0], dir[1]);
        let len = flat.length();
        if len < 1e-6 {
            return None;
        }
        let axis = flat * (1. / len);
        let rel = self.player.position + self.squad.aim_offset - Vec2::new(from[0], from[1]);
        let d = dot(rel, axis) / len;
        if !(0.0..limit).contains(&d) {
            return None;
        }
        let x = rel.x * axis.y - rel.y * axis.x;
        let z = from[2] + dir[2] * d - self.jump_height;
        if x.abs() >= 0.33 || !(0.04..1.72).contains(&z) || (z > 1.45 && x.abs() > 0.17) {
            return None;
        }
        let part = if z > 1.45 {
            0
        } else if z < 0.72 {
            5 + usize::from(x > 0.)
        } else if x.abs() > 0.22 {
            3 + usize::from(x > 0.)
        } else if z < 1. {
            2
        } else {
            1
        };
        let (_, forward) = basis(self.yaw);
        let facing = dot(axis, forward);
        let plate = match part {
            trauma::HEAD if z >= 1.56 => Some(Plate::Helmet),
            trauma::CHEST if (1.04..=1.40).contains(&z) && x.abs() < 0.19 => {
                if facing <= -0.55 {
                    Some(Plate::Front)
                } else if facing >= 0.55 {
                    Some(Plate::Back)
                } else {
                    None
                }
            }
            _ => None,
        };
        Some((part, plate))
    }

    pub(super) fn advance_rounds(&mut self, dt: f32) {
        for i in 0..CAPACITY {
            let Some(mut round) = self.rounds[i].take() else {
                continue;
            };
            let d = (dt * round.speed).min(round.remaining);
            let t = &mut round.trace;
            let hit = self.contact(
                t.to,
                round.direction,
                d,
                matches!(round.source, Source::Player(_)),
            );
            if let Source::Guard(id, amount) = round.source {
                if let Some((part, plate)) = self.player_crossing(
                    t.to,
                    round.direction,
                    hit.as_ref().map_or(d, |c| c.distance),
                ) {
                    self.squad.patient.impact_at(
                        part,
                        plate,
                        amount,
                        crate::drill_squad::FIRST + id as u64,
                    );
                    continue;
                }
            }
            if let Some(hit) = hit {
                t.to = along(t.to, round.direction, hit.distance);
                t.impact = true;
                if let (Some(id), Source::Player(damage)) = (hit.actor, round.source) {
                    t.struck_target = true;
                    self.squad.hit(id, damage, t.to, round.direction);
                } else if self.site().is_some() {
                    self.puff(along(t.to, round.direction, -0.02), true);
                }
                self.traces[self.next_trace] = Some(*t);
                self.next_trace = (self.next_trace + 1) % self.traces.len();
            } else if round.remaining > d {
                t.to = along(t.to, round.direction, d);
                round.remaining -= d;
                self.rounds[i] = Some(round);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::drill::shift::{Payroll, Supply};
    use crate::story::Flight;

    fn lane() -> Drill {
        let mut d = Drill::default();
        d.squad.active = 1;
        d.squad.team[0].pos = Vec2::new(13.5, 16.);
        for y in 4..19 {
            d.arena.set(13, y, Cell::Floor);
        }
        d
    }
    #[test]
    fn delayed_round_sweeps_against_current_positions_after_pause() {
        let mut d = lane();
        d.fire(d.view());
        d.advance_rounds(1. / 120.);
        assert_eq!(d.squad.team[0].health, 65);
        assert!(!d.traces().next().unwrap().impact);
        d.suspend_motion();
        let mut missed = d.clone();
        missed.squad.team[0].pos.x += 1.;
        for _ in 0..2 {
            d.advance_rounds(0.05);
            missed.advance_rounds(0.05);
        }
        assert!(d.squad.team[0].health < 65);
        assert_eq!(missed.squad.team[0].health, 65);
    }
    #[test]
    fn right_hand_muzzle_is_blocked_even_if_reticle_can_see_the_guard() {
        let mut d = lane();
        d.player.position = Vec2::new(13.95, 3.5);
        d.squad.team[0].pos = Vec2::new(13.95, 8.);
        d.arena.set(14, 4, Cell::Wall);
        let v = d.view();
        assert_eq!(
            d.contact([v.x, v.y, v.z], [0., 1., 0.], 12., true)
                .unwrap()
                .actor,
            Some(0)
        );
        assert!(d.muzzle()[0] > 14.);
        d.fire(v);
        d.advance_rounds(0.05);
        assert_eq!(d.squad.team[0].health, 65);
        let t = d.traces().next().unwrap();
        assert!(t.impact && !t.struck_target);
        assert!((t.to[0] - 14.).abs() < 0.002 || (t.to[1] - 4.).abs() < 0.002);
        d.sight = 1.;
        d.fire(d.view());
        d.advance_rounds(0.05);
        assert!(d.squad.team[0].health < 65);
    }
    #[test]
    fn moving_rounds_distinguish_front_back_gaps_and_exposed_zones() {
        let mut d = lane();
        d.yaw = 0.;
        d.player.position = Vec2::new(13.5, 3.5);
        for y in 1..=6 {
            for x in 11..=15 {
                d.arena.set(x, y, Cell::Floor);
            }
        }
        let initial = d.medical_telemetry();
        for (from, height, expected) in [
            ([13.5, 5.5], 1.19, (trauma::CHEST, Some(Plate::Front))),
            ([13.5, 1.5], 1.19, (trauma::CHEST, Some(Plate::Back))),
            ([11.5, 3.5], 1.19, (trauma::CHEST, None)),
            ([13.5, 5.5], 0.90, (trauma::CORE, None)),
            ([13.5, 5.5], 1.65, (trauma::HEAD, Some(Plate::Helmet))),
            ([13.5, 5.5], 1.51, (trauma::HEAD, None)),
            ([13.77, 5.5], 1.19, (trauma::RIGHT_ARM, None)),
            ([13.5, 5.5], 0.40, (trauma::LEFT_LEG, None)),
        ] {
            let point = [from[0], from[1], height];
            let delta = d.player.position.y - from[1];
            let direction = if delta.abs() > 0.1 {
                [0., delta.signum(), 0.]
            } else {
                [1., 0., 0.]
            };
            assert_eq!(d.player_crossing(point, direction, 2.1), Some(expected));
            let mut round = d.clone();
            round.launch(point, direction, 100., Source::Guard(0, 12.));
            round.advance_rounds(0.021);
            let actual = round.medical_telemetry();
            assert!(actual[expected.0] < initial[expected.0]);
            for (i, plate) in [(21, Plate::Helmet), (22, Plate::Front), (40, Plate::Back)] {
                assert_eq!(actual[i] < initial[i], Some(plate) == expected.1);
            }
        }
    }

    #[test]
    fn guards_can_be_evaded_and_cannot_fire_through_cover() {
        let mut d = lane();
        let shot = crate::drill_squad::GuardShot {
            from: [13.5, 16., 1.196],
            aim: [13.5, 3.5, 1.1],
            damage: 33.,
        };
        d.guard_fire(0, shot);
        d.advance_rounds(0.02);
        let before = d.medical_telemetry();
        let mut safe = d.clone();
        safe.arena.set(13, 8, Cell::Wall);
        let mut moved = d.clone();
        moved.player.position.x += 0.8;
        for drill in [&mut d, &mut safe, &mut moved] {
            drill.advance_rounds(0.05);
            drill.advance_rounds(0.05);
        }
        assert_ne!(d.medical_telemetry(), before);
        assert_eq!(moved.medical_telemetry(), before);
        assert_eq!(safe.medical_telemetry(), before);
        assert!((safe.traces().next().unwrap().to[1] - 9.).abs() < 0.002);
    }
    #[test]
    fn one_shell_eight_paths_and_a_quieter_shoulder() {
        let mut d = Payroll::default()
            .depart(Flight::Relay, Some(Supply::Breaker))
            .unwrap();
        let mut ads = d.clone();
        ads.sight = 1.;
        for gun in [&mut ads, &mut d] {
            gun.step(
                DrillInput {
                    fire: true,
                    ads: gun.sight > 0.9,
                    ..Default::default()
                },
                1. / 120.,
            );
            assert_eq!(gun.ammo(), (7, 16));
            let traces = gun.traces().collect::<Vec<_>>();
            assert_eq!(traces.len(), 8);
            for t in &traces[1..] {
                assert_eq!(traces[0].from, t.from);
                assert_ne!(traces[0].to, t.to);
            }
        }
        assert!(d.view().pitch > ads.view().pitch * 1.9);
        let mut wf = lane();
        wf.step(
            DrillInput {
                fire: true,
                ..Default::default()
            },
            1. / 120.,
        );
        assert!((wf.view().pitch - 0.013 * 3.).abs() < 0.0001);
    }
}
