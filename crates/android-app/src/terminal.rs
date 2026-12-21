// SPDX-License-Identifier: GPL-3.0-or-later
#[cfg(target_os = "android")]
use crate::{
    egl_window::EglWindow,
    guntest_gpu::{ArenaFrame, ArenaGpu, RgbaLayer},
};
#[cfg(target_os = "android")]
use android_activity::{
    input::{InputEvent, KeyAction, Keycode, MotionAction},
    ndk::{hardware_buffer_format::HardwareBufferFormat, native_window::NativeWindow},
    AndroidApp, InputStatus, MainEvent, PollEvent, WindowManagerFlags,
};
#[cfg(target_os = "android")]
use company_audio::android::Mixer;
use company_game::drill::{Drill, DrillAudio, DrillInput};
use company_ui::{
    dzek_preview::{DzekPreview, PreviewError},
    hud::{self, Controls, Inspector},
    test_scene::{ArenaLighting, Camera, EnemyPose, SceneRenderer, Trace},
    viewmodel::{Foreground, Pose},
    Screen, SuitReadout, Terminal, Viewport, HEIGHT, WIDTH,
};
use std::time::Duration;
#[cfg(target_os = "android")]
use std::time::Instant;

// Match Dungeon: 120 Hz simulation, independent of selected display limit.
const TICK: Duration = Duration::from_nanos(8_333_333);

/// Keep the world and held rifle on one timeline. Sample the last two
/// simulation ticks only for presentation, never feed this back into hits.
#[derive(Clone, Copy)]
struct CameraSample {
    camera: Camera,
    weapon: Pose,
}
impl CameraSample {
    fn current(drill: &Drill) -> Self {
        let v = drill.view();
        let camera = Camera {
            x: v.x,
            y: v.y,
            z: v.z,
            yaw: v.yaw,
            pitch: v.pitch,
            roll: v.roll,
        };
        let weapon = Pose {
            reload: drill.reload_progress(),
            bolt: drill.bolt_progress(),
            roll: v.roll,
            yaw: v.yaw,
            pitch: v.pitch,
            motion: drill.weapon_motion(),
            sight: drill.sight(),
        };
        Self { camera, weapon }
    }

    fn interpolate(self, mut next: Self, t: f32) -> Self {
        if t >= 1. {
            return next;
        }
        let mix = |a: f32, b: f32| a + (b - a) * t;
        let arc = |a: f32, b: f32| {
            use std::f32::consts::{PI, TAU};
            (a + ((b - a + PI).rem_euclid(TAU) - PI) * t).rem_euclid(TAU)
        };
        let a = self.camera;
        let b = &mut next.camera;
        b.x = mix(a.x, b.x);
        b.y = mix(a.y, b.y);
        b.z = mix(a.z, b.z);
        b.yaw = arc(a.yaw, b.yaw);
        b.pitch = mix(a.pitch, b.pitch);
        b.roll = mix(a.roll, b.roll);
        next.weapon.yaw = b.yaw;
        next.weapon.pitch = b.pitch;
        next.weapon.roll = b.roll;
        let a = self.weapon.motion;
        let b = &mut next.weapon.motion;
        b.bob_phase = arc(a.bob_phase, b.bob_phase);
        b.yaw_sway = mix(a.yaw_sway, b.yaw_sway);
        b.yaw = mix(a.yaw, b.yaw);
        b.pitch = mix(a.pitch, b.pitch);
        b.roll = mix(a.roll, b.roll);
        b.lateral = mix(a.lateral, b.lateral);
        b.vertical = mix(a.vertical, b.vertical);
        b.rearward = mix(a.rearward, b.rearward);
        next
    }
}

struct AppUi {
    terminal: Terminal,
    ship: company_ui::ship::Ship,
    visor: company_ui::eva::Visor,
    readout: SuitReadout,
    paused_shift: Option<Drill>,
    controls: Controls,
    drill: Option<Drill>,
    previous: Option<CameraSample>,
    alpha: f32,
    scene: SceneRenderer,
    foreground: Foreground,
    pistol: Foreground,
    breaker: Foreground,
    inspect: Option<Inspector>,
    dzek: Option<Result<DzekPreview, PreviewError>>,
    traces: Vec<Trace>,
    pixels: Vec<[u8; 4]>,
    #[cfg(target_os = "android")]
    columns: Vec<Option<usize>>,
    #[cfg(target_os = "android")]
    render_fps: u16,
    #[cfg(all(target_os = "android", feature = "device-smoke"))]
    smoke_view: Option<(Screen, Viewport, company_ui::ship::Scene)>,
}

impl AppUi {
    #[cfg(all(target_os = "android", feature = "device-smoke"))]
    fn log_view(&mut self, v: Viewport) {
        let screen = self.terminal.screen();
        let scene = self.exterior().map_or_else(
            || self.ship.scene(),
            |e| company_ui::ship::Scene::Exterior(e.site, e.hatches()),
        );
        if self.smoke_view != Some((screen, v, scene)) {
            self.smoke_view = Some((screen, v, scene));
            log::warn!("COMPANY_SMOKE ship {scene:?}");
            log::warn!(
                "COMPANY_SMOKE viewport {:.4} {:.4} {:.6} {:?}",
                v.left,
                v.top,
                v.scale,
                screen
            );
        }
    }

    fn exterior(&self) -> Option<&company_game::eva::Eva> {
        self.drill.as_ref()?.eva()
    }
    fn is_drill(&self) -> bool {
        self.terminal.screen() == Screen::Drill
    }

    fn is_live_drill(&self) -> bool {
        self.is_drill() && self.inspect.is_none()
    }

    fn walking(&self) -> bool {
        matches!(
            self.terminal.screen(),
            Screen::Walk
                | Screen::Dock
                | Screen::Exchange
                | Screen::Helm
                | Screen::Orbit
                | Screen::Recall
        )
    }
    fn active_scene(&self) -> bool {
        self.walking() || self.is_live_drill()
    }
    fn frame_size(&self) -> (usize, usize) {
        if self.is_drill() || self.walking() || self.terminal.screen() == Screen::Terminal {
            (hud::WIDTH, hud::HEIGHT)
        } else {
            (WIDTH, HEIGHT)
        }
    }

    fn sample(&self, drill: &Drill) -> CameraSample {
        let current = CameraSample::current(drill);
        self.previous
            .map_or(current, |prev| prev.interpolate(current, self.alpha))
    }
    fn cancel(&mut self) {
        self.previous = None;
        self.alpha = 1.;
        self.terminal.cancel();
        self.ship.cancel();
        self.visor.cancel();
        self.controls.cancel();
        if let Some(drill) = &mut self.drill {
            drill.suspend_motion();
        }
        if let Some(inspect) = &mut self.inspect {
            inspect.cancel();
        }
    }

    fn back(&mut self) {
        if self.inspect.take().is_some() {
            self.controls.cancel();
            return;
        }
        self.cancel();
        if let Some(d) = self.drill.take() {
            if d.station().is_some() {
                self.terminal.receipt = self.terminal.payroll.settle(&d);
                self.terminal.paused = self.terminal.receipt.is_none();
                if self.terminal.paused {
                    self.readout.health = d.health();
                    self.readout.salvage = d.cargo() as u32;
                    self.paused_shift = Some(d);
                } else {
                    self.readout.health = 100;
                    self.readout.salvage = 0;
                    self.readout.debt = self.terminal.payroll.debt;
                }
            }
        }
        let settled = self.is_drill() && self.terminal.campaign && !self.terminal.paused;
        self.terminal.back();
        if settled {
            self.terminal.arrive();
            self.ship.walk = company_game::ship::Walk::dock();
        }
        self.ship.sync(self.terminal.screen());
    }

    fn pointer_move(&mut self, id: i32, [x, y]: [f32; 2], viewport: Option<Viewport>) {
        if self.exterior().is_some() {
            if let Some(v) = viewport {
                self.visor.moved(
                    id,
                    v.local_xy(x, y),
                    self.terminal.settings().look.multiplier(),
                );
            }
            return;
        }
        if self.walking() {
            if let Some(v) = viewport {
                self.ship.moved(
                    id,
                    v.local_xy(x, y),
                    v.scale * self.terminal.settings().look.multiplier(),
                );
            }
            return;
        }
        if !self.is_drill() {
            return;
        }
        if let Some(v) = viewport {
            self.controls.set_look_scale(v.scale);
            let point = v.local_xy(x, y);
            if let Some(inspect) = &mut self.inspect {
                inspect.moved(id, point);
            } else {
                self.controls.moved(id, point);
            }
        }
    }

    fn pointer_edge(
        &mut self,
        id: i32,
        [x, y]: [f32; 2],
        down: bool,
        viewport: Option<Viewport>,
        landscape: bool,
    ) {
        if self.exterior().is_some() {
            let Some(v) = viewport.filter(|_| landscape) else {
                self.visor.cancel();
                return;
            };
            let point = v.local_xy(x, y);
            if down {
                self.visor.down(id, point);
            } else {
                self.pointer_move(id, [x, y], viewport);
                if self.visor.up(id, point, self.drill.as_mut().unwrap()) {
                    self.back();
                }
            }
            return;
        }
        if self.walking() {
            if !landscape || viewport.is_none() {
                self.ship.cancel();
                return;
            }
            let p = viewport.unwrap().local_xy(x, y);
            if down {
                self.ship.down(&self.terminal, id, p);
            } else {
                self.pointer_move(id, [x, y], viewport);
                self.ship.up(&mut self.terminal, id, p);
            }
        } else if self.is_drill() {
            // Android can coalesce the final drag into ACTION_UP.
            if !down && landscape {
                self.pointer_move(id, [x, y], viewport);
            }
            let point = viewport.map_or([f32::NAN; 2], |v| {
                self.controls.set_look_scale(v.scale);
                v.local_xy(x, y)
            });
            if let Some(inspect) = &mut self.inspect {
                if down {
                    inspect.down(id, point);
                } else if inspect.up(id, point) {
                    self.back();
                }
            } else {
                if down {
                    if landscape
                        && self
                            .drill
                            .as_ref()
                            .is_some_and(|d| hud::supply_balance(d).is_some())
                    {
                        self.controls.dock_down(id, point);
                    } else if landscape {
                        self.controls.down(id, point);
                    } else {
                        self.controls.portrait_down(id, point);
                    }
                } else {
                    self.controls.up(id, point);
                }
                if let Some(item) = self.controls.take_order() {
                    if let Some(d) = &mut self.drill {
                        if hud::supply_balance(d).is_some() {
                            d.buy(item);
                        }
                    }
                }
                if self.controls.take_exit() {
                    self.back();
                } else if self.controls.take_model() {
                    if self.terminal.campaign {
                        if let Some(d) = &mut self.drill {
                            let finish = d.health() == 0
                                || d.action() == Some(company_game::drill::shift::Action::Dock);
                            d.interact();
                            if finish && d.eva().is_some() {
                                self.cancel();
                            } else if finish {
                                self.back();
                            }
                        }
                    } else {
                        self.cancel();
                        self.inspect = Some(Inspector::default());
                    }
                }
            }
        } else {
            let point = viewport.and_then(|v| v.logical(x, y));
            if down {
                self.terminal.touch_down(id, point);
            } else {
                self.terminal.touch_up(id, point);
                self.controls.set_four(self.terminal.settings().four);
                if self.is_drill() {
                    self.drill = Some(if self.terminal.campaign {
                        self.paused_shift
                            .take()
                            .unwrap_or_else(|| self.terminal.depart())
                    } else {
                        Drill::default()
                    });
                    #[cfg(all(target_os = "android", feature = "device-smoke"))]
                    if let Some(d) = self.drill.as_ref().filter(|d| d.site().is_some()) {
                        log::warn!(
                            "COMPANY_SMOKE site {} weapon {}",
                            d.site().unwrap().name(),
                            d.weapon_name()
                        );
                    }
                }
            }
        }
        self.ship.sync(self.terminal.screen());
    }

    #[cfg(target_os = "android")]
    fn route(
        &mut self,
        event: &InputEvent<'_>,
        viewport: Option<Viewport>,
        landscape: bool,
    ) -> InputStatus {
        match event {
            InputEvent::MotionEvent(motion) => match motion.action() {
                MotionAction::Cancel => self.cancel(),
                MotionAction::Move if self.is_drill() || self.walking() => {
                    for p in motion.pointers() {
                        self.pointer_move(p.pointer_id(), [p.x(), p.y()], viewport);
                    }
                }
                MotionAction::Down
                | MotionAction::Up
                | MotionAction::PointerDown
                | MotionAction::PointerUp => {
                    let index = motion.pointer_index();
                    if index < motion.pointer_count() {
                        let p = motion.pointer_at_index(index);
                        let down = matches!(
                            motion.action(),
                            MotionAction::Down | MotionAction::PointerDown
                        );
                        self.pointer_edge(
                            p.pointer_id(),
                            [p.x(), p.y()],
                            down,
                            viewport,
                            landscape,
                        );
                    }
                }
                _ => {}
            },
            InputEvent::KeyEvent(key)
                if key.key_code() == Keycode::Back
                    && self.terminal.screen() != Screen::Terminal =>
            {
                if key.action() == KeyAction::Up {
                    self.back();
                }
            }
            _ => return InputStatus::Unhandled,
        }
        InputStatus::Handled
    }

    #[cfg(test)]
    fn step(&mut self) -> DrillAudio {
        if !self.active_scene() {
            return DrillAudio::default();
        }
        self.alpha = 1.;
        self.step_batch(1)
    }

    fn step_batch(&mut self, remaining: u32) -> DrillAudio {
        if self.walking() {
            return DrillAudio {
                footsteps: u8::from(self.ship.tick()),
                ..DrillAudio::default()
            };
        }
        if let Some(d) = self.drill.as_mut().filter(|d| d.eva().is_some()) {
            #[cfg(all(target_os = "android", feature = "device-smoke"))]
            let (approaching, mounts) = (d.eva().unwrap().assist, d.rig().empty_mask());
            self.visor.tick(d, TICK.as_secs_f32(), remaining);
            #[cfg(all(target_os = "android", feature = "device-smoke"))]
            if approaching && d.eva().is_some_and(|e| !e.assist) {
                let e = d.eva().unwrap();
                if e.rack().is_some() {
                    log::warn!("COMPANY_SMOKE at rack {}", e.can_cut());
                } else {
                    log::warn!("COMPANY_SMOKE at hatch {}", e.ready());
                }
            }
            #[cfg(all(target_os = "android", feature = "device-smoke"))]
            if mounts != d.rig().empty_mask() {
                log::warn!("COMPANY_SMOKE stripped {}", d.rig().empty_mask());
            }
            let audio = d.take_audio();
            if d.health() == 0 || d.returned() {
                self.back();
            } else if d.eva().is_none() {
                self.visor.cancel();
                self.previous = None;
                self.controls.cancel();
                #[cfg(all(target_os = "android", feature = "device-smoke"))]
                log::warn!("COMPANY_SMOKE pressurised");
            }
            return audio;
        }
        let input = self.controls.take_step(remaining);
        #[cfg(all(target_os = "android", feature = "device-smoke"))]
        if input.look_x != 0. || input.look_y != 0. {
            log::warn!("COMPANY_SMOKE look");
        }
        let sensitivity = self.terminal.settings().look.multiplier();
        if let Some(drill) = &mut self.drill {
            self.previous = Some(CameraSample::current(drill));
            drill.step(
                DrillInput {
                    forward: input.forward,
                    strafe: input.strafe,
                    look_x: input.look_x * sensitivity,
                    look_y: input.look_y * sensitivity,
                    lean: input.lean,
                    fire: input.fire,
                    reload: input.reload,
                    sprint: input.sprint,
                    jump: input.jump,
                    treatment: input.treatment,
                    ads: input.ads,
                    light: input.light,
                },
                TICK.as_secs_f32(),
            );
            #[cfg(all(target_os = "android", feature = "device-smoke"))]
            if input.look_x != 0. {
                log::warn!("COMPANY_SMOKE yaw {:.6}", drill.view().yaw);
            }
            self.controls
                .sync_medical(&drill.medical_telemetry(), input.treatment > 0);
            let (_, complete, failed) = drill.status();
            if (complete && drill.station().is_none()) || failed {
                self.controls.close_med();
            }
            let audio = drill.take_audio();
            if audio.shot {
                self.previous = None;
            }
            if failed && drill.station().is_some() {
                self.back();
            }
            audio
        } else {
            DrillAudio::default()
        }
    }

    fn live_frame(&mut self, width: usize, height: usize) {
        let Some(drill) = &self.drill else {
            return;
        };
        let CameraSample { camera, weapon } = self.sample(drill);
        self.scene.set_station(
            drill
                .site()
                .zip(drill.station().map(|(_, missing)| missing)),
        );
        self.scene.render_fighters_lit(
            &mut self.pixels,
            width,
            height,
            camera,
            ArenaLighting {
                flashlight: drill.flashlight(),
                muzzle_flash: drill.bolt_progress(),
            },
            drill.enemy_frames().map(|a| EnemyPose {
                pos: [a.pos.x, a.pos.y],
                face: [a.face.x, a.face.y],
                lean: a.lean,
                stride: a.stride,
                flash: a.flash,
                reload: a.reload,
                plates: a.plates,
                down: a.down,
                expedition: drill.site().is_some(),
                looted: a.looted,
            }),
        );
        self.traces.clear();
        self.traces.extend(drill.traces().map(|t| Trace {
            from: t.from,
            to: t.to,
            age: t.age,
            impact: t.impact,
            struck_target: t.struck_target,
        }));
        self.scene
            .traces(&mut self.pixels, width, height, camera, &self.traces);
        self.scene
            .smoke(&mut self.pixels, width, height, camera, drill.smoke());
        let model = if drill.shotgun() {
            &mut self.breaker
        } else if drill.pistol() {
            &mut self.pistol
        } else {
            &mut self.foreground
        };
        model.render(&mut self.pixels, width, height, weapon);
        if self.terminal.settings().bodycam {
            self.scene.bodycam(
                &mut self.pixels,
                width,
                height,
                drill.elapsed(),
                drill.bodycam_optics(),
            );
        }
    }

    #[cfg(any(target_os = "android", test))]
    fn clean_photo(&mut self) -> Vec<[u8; 4]> {
        const W: usize = 1280;
        const H: usize = 576;
        let mut pixels = vec![[0; 4]; W * H];
        std::mem::swap(&mut pixels, &mut self.pixels);
        self.live_frame(W, H);
        std::mem::swap(&mut pixels, &mut self.pixels);
        pixels
    }

    fn battle_hud(drill: &Drill, controls: &Controls, pixels: &mut [[u8; 4]]) {
        let (loaded, reserve) = drill.ammo();
        let (reports, complete, failed) = drill.status();
        let (overheated, jammed) = drill.weapon_warnings();
        hud::overlay_trauma(
            pixels,
            controls,
            hud::Readout {
                health: drill.health(),
                loaded,
                reserve,
                contacts: drill.hostile_count(),
                reload_fraction: drill.reload_progress(),
            },
            &drill.medical_telemetry(),
            &drill.medical_monitor(),
            hud::Report {
                reports,
                salvage: drill.site().is_some(),
                kills: drill.kills(),
                nearest: drill.nearest_hostile(),
                aim: drill.aim_offset(),
                sight: drill.sight(),
                complete: complete && drill.station().is_none(),
                failed,
                seconds: drill.elapsed(),
                overheated,
                jammed,
                care_interrupted: drill.care_interrupted(),
            },
        );
        hud::station_overlay(pixels, controls, drill);
    }

    fn frame(&mut self, landscape: bool) {
        if let Some((d, e)) = self.drill.as_ref().and_then(|d| Some((d, d.eva()?))) {
            if !landscape {
                hud::rotate_notice(&mut self.pixels);
                return;
            }
            self.scene.ship_fallback(
                &mut self.pixels,
                company_ui::eva::camera(e),
                company_ui::ship::Scene::Exterior(e.site, e.hatches()),
                company_ui::eva::flags(e),
            );
            self.visor.render(d, &mut self.pixels);
            return;
        }
        if self.walking() {
            if !landscape {
                hud::rotate_notice(&mut self.pixels);
                return;
            }
            self.scene.ship_fallback(
                &mut self.pixels,
                self.ship.camera(),
                self.ship.scene(),
                self.ship.flags(&self.terminal),
            );
            self.ship.overlay(&self.terminal, &mut self.pixels);
            return;
        }
        if let Some(inspect) = &self.inspect {
            let dzek = self.dzek.get_or_insert_with(DzekPreview::new);
            if let Ok(model) = dzek {
                model.render(&mut self.pixels, hud::WIDTH, hud::HEIGHT, inspect.yaw);
            } else {
                self.pixels.fill([11, 14, 16, 255]);
            }
            hud::inspection_overlay(&mut self.pixels, dzek.is_ok());
            return;
        }
        if self.drill.is_some() {
            if !landscape {
                hud::rotate_notice(&mut self.pixels);
                return;
            }
            self.live_frame(hud::WIDTH, hud::HEIGHT);
            let drill = self.drill.as_ref().expect("checked before live frame");
            Self::battle_hud(drill, &self.controls, &mut self.pixels);
        } else {
            self.terminal.render(self.readout, &mut self.pixels);
        }
    }
}

impl AppUi {
    fn new() -> Self {
        let contract = company_game::Contract::default();
        Self {
            terminal: Terminal::default(),
            ship: Default::default(),
            visor: Default::default(),
            paused_shift: None,
            readout: SuitReadout {
                health: contract.player.health.clamp(0., 100.) as u8,
                salvage: contract.salvage,
                debt: contract.debt,
                soup_cost: contract.soup_cost,
            },
            drill: None,
            previous: None,
            alpha: 1.,
            controls: Controls::default(),
            scene: SceneRenderer::default(),
            foreground: Foreground::gun_test(),
            pistol: Foreground::makarov(),
            breaker: Foreground::breaker(),
            inspect: None,
            dzek: None,
            traces: Vec::with_capacity(16),
            #[cfg(target_os = "android")]
            columns: Vec::new(),
            #[cfg(target_os = "android")]
            render_fps: 0,
            #[cfg(all(target_os = "android", feature = "device-smoke"))]
            smoke_view: None,
            pixels: vec![[0; 4]; (WIDTH * HEIGHT).max(hud::WIDTH * hud::HEIGHT)],
        }
    }
}

#[cfg(target_os = "android")]
struct GpuWindow {
    // Drop programs and buffers before the live EGL context.
    scene: ArenaGpu,
    egl: EglWindow,
    hud: Vec<[u8; 4]>,
    fighters: Vec<EnemyPose>,
    smoke: Vec<company_game::drill::Smoke>,
}

#[cfg(target_os = "android")]
impl GpuWindow {
    fn new(window: &NativeWindow) -> Result<Self, String> {
        let egl = EglWindow::new(window)?;
        let scene = ArenaGpu::new()?;
        let n = hud::WIDTH * hud::HEIGHT;
        Ok(Self {
            scene,
            egl,
            hud: vec![[0; 4]; n],
            fighters: Vec::with_capacity(wolf_engine::guntest_weapon::MAX_GUARDS),
            smoke: Vec::with_capacity(32),
        })
    }
    fn paint(&mut self, app: &AndroidApp, ui: &mut AppUi) -> Result<(), String> {
        let [ww, wh] = self.egl.size();
        if ww <= 0 || wh <= 0 {
            return Ok(());
        }
        let (w, h) = ui.frame_size();
        let Some(vp) = fit(app, ww as usize, wh as usize, (w, h)) else {
            return Ok(());
        };
        let vw = (w as f32 * vp.scale).round() as i32;
        let vh = (h as f32 * vp.scale).round() as i32;
        let viewport = [
            vp.left.round() as i32,
            wh - vp.top.round() as i32 - vh,
            vw,
            vh,
        ];
        let live = ui.active_scene() && ww > wh;
        self.egl.set_rate(if live {
            ui.terminal.settings().fps.as_hz()
        } else {
            0
        });
        if let Some(e) = ui.exterior().filter(|_| live) {
            self.hud.fill([0; 4]);
            ui.visor.render(ui.drill.as_ref().unwrap(), &mut self.hud);
            self.scene.ship(
                viewport,
                company_ui::eva::camera(e),
                company_ui::ship::Scene::Exterior(e.site, e.hatches()),
                company_ui::eva::flags(e),
                RgbaLayer {
                    size: [hud::WIDTH as i32, hud::HEIGHT as i32],
                    pixels: &self.hud,
                },
            )?;
        } else if live && ui.walking() {
            self.hud.fill([0; 4]);
            ui.ship.overlay(&ui.terminal, &mut self.hud);
            self.scene.ship(
                viewport,
                ui.ship.camera(),
                ui.ship.scene(),
                ui.ship.flags(&ui.terminal),
                RgbaLayer {
                    size: [hud::WIDTH as i32, hud::HEIGHT as i32],
                    pixels: &self.hud,
                },
            )?;
        } else if let Some(d) = ui.drill.as_ref().filter(|_| live) {
            let CameraSample { camera, weapon } = ui.sample(d);
            self.hud.fill([0; 4]);
            AppUi::battle_hud(d, &ui.controls, &mut self.hud);
            if !ui.controls.presentation_flags().2 {
                hud::frame_counter(&mut self.hud, ui.render_fps, true);
            }
            self.fighters.clear();
            self.fighters.extend(d.enemy_frames().map(|a| EnemyPose {
                pos: [a.pos.x, a.pos.y],
                face: [a.face.x, a.face.y],
                lean: a.lean,
                stride: a.stride,
                flash: a.flash,
                reload: a.reload,
                plates: a.plates,
                down: a.down,
                expedition: d.site().is_some(),
                looted: a.looted,
            }));
            ui.traces.clear();
            ui.traces.extend(d.traces().map(|t| Trace {
                from: t.from,
                to: t.to,
                age: t.age,
                impact: t.impact,
                struck_target: t.struck_target,
            }));
            self.smoke.clear();
            self.smoke.extend(d.smoke());
            let size = [hud::WIDTH as i32, hud::HEIGHT as i32];
            self.scene.render(ArenaFrame {
                viewport,
                station: d.site().zip(d.station().map(|(_, missing)| missing)),
                pistol: d.pistol(),
                breaker: d.shotgun(),
                internal: [1280, 576],
                camera,
                lighting: ArenaLighting {
                    flashlight: d.flashlight(),
                    muzzle_flash: d.bolt_progress(),
                },
                fighters: &self.fighters,
                traces: &ui.traces,
                smoke: &self.smoke,
                time: d.elapsed(),
                leak: d.air().map_or(0., |a| a.warning()),
                bodycam: ui.terminal.settings().bodycam,
                foreground: weapon,
                optics: d.bodycam_optics(),
                hud: Some(RgbaLayer {
                    size,
                    pixels: &self.hud,
                }),
            })?;
        } else {
            ui.frame(ww > wh);
            self.scene.present_rgba(
                viewport,
                RgbaLayer {
                    size: [w as i32, h as i32],
                    pixels: &ui.pixels[..w * h],
                },
            )?;
        }
        self.egl.swap()?;
        // The initial dock upload and shader compilation can take several
        // frames on SwiftShader. Report a panel only once its image is queued.
        #[cfg(feature = "device-smoke")]
        if ww > wh {
            ui.log_view(vp);
        }
        Ok(())
    }
}

#[cfg(target_os = "android")]
fn present(app: &AndroidApp, window: &NativeWindow, ui: &mut AppUi, gpu: &mut Option<GpuWindow>) {
    if let Some(g) = gpu {
        match g.paint(app, ui) {
            Ok(()) => return,
            Err(e) => log::warn!("GuNTest GPU render failed; using software: {e}"),
        }
        // Disconnect EGL before ANativeWindow_lock switches producers.
        *gpu = None;
        let _ = window.set_buffers_geometry(0, 0, Some(HardwareBufferFormat::R8G8B8A8_UNORM));
    }
    paint(app, window, ui);
}

#[cfg(target_os = "android")]
pub fn run(app: AndroidApp) {
    // Keep the edge-to-edge channel header free of system status icons.
    app.set_window_flags(
        WindowManagerFlags::FULLSCREEN,
        WindowManagerFlags::FORCE_NOT_FULLSCREEN,
    );
    android_logger::init_once(
        android_logger::Config::default()
            .with_tag("CompanyProperty")
            .with_max_level(log::LevelFilter::Warn),
    );
    #[cfg(feature = "device-smoke")]
    log::warn!("COMPANY_SMOKE native startup");
    let mut ui = AppUi::new();
    let preferences_dir = app.internal_data_path();
    if let Some(dir) = &preferences_dir {
        ui.terminal.set_settings(crate::preferences::load(dir));
        match crate::payroll_save::load(dir) {
            Ok(save) => {
                ui.readout.debt = save.debt;
                ui.terminal.payroll = save;
            }
            Err(e) => {
                ui.terminal.save_error = true;
                log::warn!("Payroll checkpoint could not load: {e}");
            }
        }
    }
    // Keep unreadable saves intact until they can be loaded again.
    ui.terminal.save_error |= preferences_dir.is_none();
    let mut checkpoint = (!ui.terminal.save_error)
        .then(|| crate::payroll_save::Checkpoint::new(ui.terminal.payroll.clone()));
    // Decode the shared banks away from the first trigger/footstep.
    if ui.terminal.settings().sfx || ui.terminal.settings().music {
        let _ = std::thread::Builder::new()
            .name("company-sfx".into())
            .spawn(|| {
                if let Err(e) = company_audio::DrillBank::new() {
                    log::warn!("Sound bank: {e}");
                }
            });
    }
    let mut audio: Option<Mixer> = None;
    let mut audio_failed = false;
    let mut contact_until = Instant::now();
    let mut photo_job: Option<std::sync::mpsc::Receiver<Result<String, String>>> = None;
    let mut window: Option<NativeWindow> = None;
    let mut gpu: Option<GpuWindow> = None;
    let mut running = true;
    let mut focused = false;
    let mut resumed = false;
    let mut redraw = false;
    let mut clock = Instant::now();
    let mut next_frame = clock;
    let mut accumulated = Duration::ZERO;
    let mut frames = 0u32;
    let mut frame_sample = clock;
    while running {
        let active = resumed
            && focused
            && ui.active_scene()
            && window.as_ref().is_some_and(|w| w.width() > w.height());
        let deadline = if active {
            Some(
                next_frame
                    .saturating_duration_since(Instant::now())
                    .min(TICK.saturating_sub(accumulated)),
            )
        } else {
            photo_job.is_some().then_some(Duration::from_millis(8))
        };
        let retry = checkpoint
            .as_ref()
            .filter(|_| resumed)
            .and_then(|save| save.retry_in(Instant::now()));
        let deadline = deadline.into_iter().chain(retry).min();
        app.poll_events(deadline, |event| match event {
            PollEvent::Main(MainEvent::InitWindow { .. }) => {
                gpu = None;
                window = app.native_window();
                if let Some(w) = &window {
                    match GpuWindow::new(w) {
                        Ok(g) => {
                            gpu = Some(g);
                            log::warn!("Company: OpenGL ES 3 active");
                        }
                        Err(e) => {
                            log::warn!("Company: OpenGL unavailable; using software: {e}");
                            let _ = w.set_buffers_geometry(
                                0,
                                0,
                                Some(HardwareBufferFormat::R8G8B8A8_UNORM),
                            );
                        }
                    }
                }
                redraw = true;
            }
            PollEvent::Main(MainEvent::TerminateWindow { .. }) => {
                ui.cancel();
                gpu = None;
                window = None;
            }
            PollEvent::Main(MainEvent::RedrawNeeded { .. }) => {
                if let Some(w) = &window {
                    present(&app, w, &mut ui, &mut gpu);
                    redraw = false;
                }
            }
            PollEvent::Main(
                MainEvent::WindowResized { .. }
                | MainEvent::ContentRectChanged { .. }
                | MainEvent::ConfigChanged { .. },
            ) => {
                ui.cancel();
                redraw = true;
            }
            PollEvent::Main(MainEvent::LostFocus) => {
                focused = false;
                ui.cancel();
            }
            PollEvent::Main(MainEvent::Pause) => {
                resumed = false;
                ui.cancel();
            }
            PollEvent::Main(MainEvent::GainedFocus) => {
                focused = true;
                redraw = true;
            }
            PollEvent::Main(MainEvent::Resume { .. }) => {
                resumed = true;
                redraw = true;
            }
            PollEvent::Main(MainEvent::Destroy) => running = false,
            _ => {}
        });
        if !running {
            break;
        }
        if let Ok(mut input) = app.input_events_iter() {
            while input.next(|event| {
                // Re-evaluate after switching panels mid-batch; the new screen
                // uses a different virtual view and different pointer roles.
                let view = window.as_ref().and_then(|w| {
                    fit(
                        &app,
                        w.width().max(0) as usize,
                        w.height().max(0) as usize,
                        ui.frame_size(),
                    )
                });
                let live_before = ui.active_scene();
                let landscape = window.as_ref().is_some_and(|w| w.width() > w.height());
                #[cfg(feature = "device-smoke")]
                let before = ui.controls.presentation_flags();
                let before_settings = ui.terminal.settings();
                let status = ui.route(event, view, landscape);
                if let Some(link) = ui.terminal.take_link() {
                    if let Err(e) = crate::external_link::open(&app, link) {
                        log::warn!("Open creator link: {e}");
                    }
                }
                let settings = ui.terminal.settings();
                if settings != before_settings {
                    #[cfg(feature = "device-smoke")]
                    if settings.bodycam != before_settings.bodycam {
                        log::warn!("COMPANY_SMOKE bodycam {}", settings.bodycam);
                    }
                    if let Some(dir) = &preferences_dir {
                        if let Err(error) = crate::preferences::store(dir, settings) {
                            log::warn!("Company could not save preferences: {error}");
                        }
                    }
                    if !settings.sfx && !settings.music {
                        audio = None;
                        audio_failed = false;
                    }
                }
                #[cfg(feature = "device-smoke")]
                {
                    let after = ui.controls.presentation_flags();
                    for (key, was, now) in [
                        ("light", before.0, after.0),
                        ("ads", before.1, after.1),
                        ("med", before.2, after.2),
                    ] {
                        if was != now {
                            log::warn!("COMPANY_SMOKE {key} {now}");
                        }
                    }
                }
                if matches!(status, InputStatus::Handled)
                    && (!active || live_before != ui.active_scene())
                {
                    redraw = true;
                }
                status
            }) {}
        }
        if ui.controls.take_capture()
            && ui.is_live_drill()
            && resumed
            && focused
            && window.as_ref().is_some_and(|w| w.width() > w.height())
            && photo_job.is_none()
        {
            let frame = ui.clean_photo();
            let (tx, rx) = std::sync::mpsc::channel();
            let photo_app = app.clone();
            if let Err(error) = std::thread::Builder::new()
                .name("company-photo".into())
                .spawn(move || {
                    let result = crate::photo::capture(&photo_app, &frame, 1280, 576);
                    let _ = tx.send(result);
                })
            {
                log::warn!("Company screenshot worker unavailable: {error}");
                ui.controls.capture_feedback(false);
            } else {
                photo_job = Some(rx);
            }
            // Rendering a still should not advance several combat steps at once.
            clock = Instant::now();
            accumulated = Duration::ZERO;
        }
        if let Some(job) = &photo_job {
            match job.try_recv() {
                Ok(result) => {
                    ui.controls.capture_feedback(result.is_ok());
                    match result {
                        Ok(path) => log::warn!("Company screenshot saved: {path}"),
                        Err(error) => log::warn!("Company screenshot failed: {error}"),
                    }
                    photo_job = None;
                    redraw = true;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    ui.controls.capture_feedback(false);
                    photo_job = None;
                    redraw = true;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let now = Instant::now();
        let active_now = resumed
            && focused
            && ui.active_scene()
            && window.as_ref().is_some_and(|w| w.width() > w.height());
        let foreground = resumed && focused && window.is_some();
        let prefs = ui.terminal.settings();
        if !foreground || !(prefs.sfx || prefs.music) {
            audio = None;
            audio_failed = false;
        } else if audio.is_none() && !audio_failed {
            match Mixer::new() {
                Ok(mixer) => audio = Some(mixer),
                Err(error) => {
                    log::warn!("Company audio unavailable: {error}");
                    audio_failed = true;
                }
            }
        }
        if active && active_now {
            // In vacuum the suit has no AI or live ballistics. Permit longer catch-up
            // on portable GPUs without simulating past an airlock transition.
            let vacuum = ui.exterior().is_some();
            accumulated =
                (accumulated + now.duration_since(clock)).min(TICK * if vacuum { 24 } else { 4 });
            while accumulated >= TICK {
                #[cfg(feature = "device-smoke")]
                let aiming = ui.drill.as_ref().is_some_and(|d| d.sight() >= 1.);
                let breaker = ui.drill.as_ref().is_some_and(Drill::shotgun);
                let pistol = ui.drill.as_ref().is_some_and(Drill::pistol);
                let events = ui.step_batch((accumulated.as_nanos() / TICK.as_nanos()) as u32);
                #[cfg(feature = "device-smoke")]
                {
                    if !aiming && ui.drill.as_ref().is_some_and(|d| d.sight() >= 1.) {
                        log::warn!("COMPANY_SMOKE shouldered");
                    }
                    if events.shot {
                        log::warn!("COMPANY_SMOKE shot");
                        if pistol {
                            if let Some(d) = &ui.drill {
                                let (loaded, reserve) = d.ammo();
                                log::warn!("COMPANY_SMOKE pm {loaded} {reserve}");
                            }
                        }
                    }
                    if events.reload & 1 != 0 {
                        log::warn!("COMPANY_SMOKE reload");
                    }
                }
                let cabin = ui.visor.take_signal().or_else(|| ui.ship.take_signal());
                if events.shot || events.hostile.is_some() || events.alarm {
                    contact_until = now + Duration::from_secs(5);
                }
                if ui.terminal.settings().sfx
                    && (!events.is_empty() || cabin.is_some())
                    && !audio_failed
                {
                    if let Some(mixer) = &mut audio {
                        if let Some(signal) = cabin {
                            use company_audio::Cabin;
                            use company_ui::ship::Signal;
                            mixer.cabin(match signal {
                                Signal::Burn => Cabin::Drive,
                                Signal::Beam => Cabin::Laser,
                                Signal::Winch => Cabin::Reel,
                                Signal::Cargo => Cabin::Latch,
                                Signal::Impact => Cabin::Hull,
                                Signal::Ring => Cabin::Ring,
                            });
                        }
                        if events.drill_motor {
                            mixer.cabin(company_audio::Cabin::Auger);
                        }
                        if events.alarm {
                            mixer.cabin(company_audio::Cabin::Ring);
                        }
                        mixer.emit(
                            events.shot,
                            events.reload,
                            events.footsteps,
                            pistol,
                            breaker,
                        );
                        if let Some(shot) = events.hostile {
                            mixer.emit_hostile(shot.distance, shot.pan, shot.voice);
                        }
                    }
                }
                accumulated -= TICK;
                if vacuum && ui.exterior().is_none() {
                    accumulated = Duration::ZERO;
                    break;
                }
            }
        } else {
            accumulated = Duration::ZERO;
            if !active_now {
                next_frame = now;
                ui.render_fps = 0;
                frames = 0;
                frame_sample = now;
            }
        }
        if let Some(mixer) = &audio {
            use company_audio::score::Cue;
            use wolf_engine::noon::Site;
            let cue = match ui.terminal.screen() {
                _ if !prefs.music => Cue::Off,
                Screen::Drill if ui.exterior().is_some() => Cue::Orbit,
                Screen::Drill if now < contact_until => Cue::Contact,
                Screen::Drill => match ui.drill.as_ref().and_then(Drill::site) {
                    Some(Site::Mine) => Cue::Vein,
                    Some(Site::Pit) => Cue::Furnace,
                    _ => Cue::Salvage,
                },
                Screen::Orbit | Screen::Helm | Screen::Recall => Cue::Orbit,
                Screen::Dock | Screen::Walk | Screen::Bridge(_) | Screen::Exchange => Cue::Dock,
                _ => Cue::Terminal,
            };
            if !ui.is_drill() {
                contact_until = now;
            }
            mixer.music.set(cue);
        }
        if let (Some(save), Some(dir)) = (&mut checkpoint, &preferences_dir) {
            if let Some(result) = save.flush(dir, &ui.terminal.payroll, now) {
                ui.terminal.save_error = result.is_err();
                if let Err(e) = result {
                    log::warn!("Payroll save: {e}");
                }
                redraw = true;
            }
        }
        ui.alpha = accumulated.as_secs_f32() / TICK.as_secs_f32();
        clock = now;
        if redraw || (active_now && now >= next_frame) {
            if let Some(w) = &window {
                present(&app, w, &mut ui, &mut gpu);
                if active_now {
                    frames += 1;
                    let measured = frame_sample.elapsed();
                    if measured >= Duration::from_millis(650) {
                        ui.render_fps = (f64::from(frames) / measured.as_secs_f64()).round() as u16;
                        frame_sample = Instant::now();
                        frames = 0;
                    }
                }
            }
            redraw = false;
            let default = ui.terminal.settings().fps.as_hz();
            let hz = if gpu.is_some() {
                default
            } else {
                default.min(60)
            };
            let interval = Duration::from_secs_f64(1. / f64::from(hz));
            next_frame = if next_frame > now {
                next_frame
            } else {
                // Keep the phase on minor overruns. A missed deadline must
                // not request an extra back-to-back frame on a busy device.
                let next = next_frame + interval;
                if next <= now {
                    now + interval
                } else {
                    next
                }
            };
        }
    }
}

#[cfg(target_os = "android")]
fn fit(
    app: &AndroidApp,
    width: usize,
    height: usize,
    (canvas_w, canvas_h): (usize, usize),
) -> Option<Viewport> {
    let content = app.content_rect();
    let left = (content.left.max(0) as usize).min(width);
    let top = (content.top.max(0) as usize).min(height);
    let right = (content.right.max(0) as usize).min(width);
    let bottom = (content.bottom.max(0) as usize).min(height);
    let r = if right > left && bottom > top {
        [left, top, right - left, bottom - top]
    } else {
        let x = width / 16;
        let y = height / 12;
        [x, y, width - 2 * x, height - 2 * y]
    };
    Viewport::fit_canvas(r, canvas_w, canvas_h)
}

#[cfg(target_os = "android")]
fn paint(app: &AndroidApp, window: &NativeWindow, ui: &mut AppUi) {
    ui.frame(window.width() > window.height());
    if ui.active_scene()
        && ui.exterior().is_none()
        && window.width() > window.height()
        && !ui.controls.presentation_flags().2
    {
        hud::frame_counter(&mut ui.pixels, ui.render_fps, false);
    }
    let size = ui.frame_size();
    let Ok(mut buffer) = window.lock(None) else {
        return;
    };
    if !matches!(
        buffer.format(),
        HardwareBufferFormat::R8G8B8A8_UNORM | HardwareBufferFormat::R8G8B8X8_UNORM
    ) {
        return;
    }
    let viewport = fit(app, buffer.width(), buffer.height(), size);
    #[cfg(feature = "device-smoke")]
    if let Some(v) = viewport.filter(|_| buffer.width() > buffer.height()) {
        ui.log_view(v);
    }
    let Some(lines) = buffer.lines() else {
        return;
    };
    let outside = [7, 10, 12, 255];
    // Mapping the axes once per frame avoids floating-point divisions for each
    // screen pixel. Keep reuse at the logical scene resolution.
    let xs = &mut ui.columns;
    xs.clear();
    for (y, line) in lines.enumerate() {
        if xs.is_empty() {
            xs.extend((0..line.len() / 4).map(|x| {
                let v = viewport?;
                let [u, _] = v.local_xy(x as f32 + 0.5, v.top);
                ((0.0..size.0 as f32).contains(&u)).then_some(u as usize)
            }));
        }
        let source_y = viewport.and_then(|v| {
            let [_, sy] = v.local_xy(v.left, y as f32 + 0.5);
            ((0.0..size.1 as f32).contains(&sy)).then_some(sy as usize)
        });
        for (pixel, sx) in line.as_chunks_mut::<4>().0.iter_mut().zip(xs.iter()) {
            let color = source_y
                .zip(*sx)
                .map_or(outside, |(y, x)| ui.pixels[y * size.0 + x]);
            for (dest, channel) in pixel.iter_mut().zip(color) {
                dest.write(channel);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAFE: [usize; 4] = [89, 15, 1950, 879];

    #[test]
    fn interpolate_wraps_yaw_and_samples_both_layers_together() {
        let mut a = CameraSample::current(&Drill::default());
        let mut b = a;
        a.camera.yaw = std::f32::consts::TAU - 0.1;
        b.camera.yaw = 0.1;
        b.camera.roll = 0.13;
        b.weapon.motion.lateral = 0.02;
        let mid = a.interpolate(b, 0.5);
        assert!(mid.camera.yaw.cos() > 0.9999);
        assert_eq!(mid.camera.roll, 0.065);
        assert_eq!(mid.weapon.roll, mid.camera.roll);
        assert_eq!(mid.weapon.yaw, mid.camera.yaw);
        assert_eq!(mid.weapon.motion.lateral, 0.01);
    }

    #[test]
    fn drag_on_release_survives_a_four_tick_frame_without_duplicate_fire() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        let v = viewport(&ui);
        edge(&mut ui, 2, [260., 100.], true);
        edge(&mut ui, 2, [276., 92.], false);
        let mut total = 0.;
        for remaining in (1..=4).rev() {
            ui.step_batch(remaining);
            total += 16. * v.scale * 0.004 / 4.;
            let view = ui.drill.as_ref().unwrap().view();
            assert!((view.yaw - total).abs() < 1e-5);
            assert!((view.pitch - total * 0.5).abs() < 1e-5);
        }
        assert!(!ui.step().shot);
        assert!((ui.drill.as_ref().unwrap().view().yaw - total).abs() < 1e-5);
    }

    fn viewport(ui: &AppUi) -> Viewport {
        let (w, h) = ui.frame_size();
        Viewport::fit_canvas(SAFE, w, h).unwrap()
    }

    fn physical(v: Viewport, [x, y]: [f32; 2]) -> [f32; 2] {
        [v.left + x * v.scale, v.top + y * v.scale]
    }

    fn edge(ui: &mut AppUi, id: i32, local: [f32; 2], down: bool) {
        let v = viewport(ui);
        ui.pointer_edge(id, physical(v, local), down, Some(v), true);
    }

    fn tap(ui: &mut AppUi, x: f32, y: f32) {
        edge(ui, 10, [x, y], true);
        edge(ui, 10, [x, y], false);
    }

    fn move_touch(ui: &mut AppUi, id: i32, local: [f32; 2]) {
        let v = viewport(ui);
        ui.pointer_move(id, physical(v, local), Some(v));
    }

    // Navigate by the same on-screen keys as a handset. Unknown or broken
    // collars must actually be inspected before the player moves to the next.
    fn cross_space(ui: &mut AppUi) {
        assert!(ui.exterior().is_some());
        for _ in 0..3 {
            tap(ui, 430., 100.);
            for _ in 0..2000 {
                ui.step();
                if !ui.exterior().unwrap().assist {
                    break;
                }
            }
            if ui.exterior().unwrap().ready() {
                let inbound = ui.exterior().unwrap().returning;
                tap(ui, 430., 186.);
                for _ in 0..200 {
                    ui.step();
                    if ui.exterior().is_none() {
                        break;
                    }
                }
                assert!(ui.exterior().is_none());
                if inbound {
                    assert_eq!(ui.terminal.screen(), Screen::Dock);
                }
                return;
            }
            tap(ui, 430., 60.);
        }
        panic!("no usable pressure lock");
    }

    #[test]
    fn visor_salvage_heat_pause_and_dock() {
        let mut ui = AppUi::new();
        dispatch(&mut ui);
        for (x, y) in [
            (170., 155.),
            (110., 75.),
            (285., 208.),
            (236., 190.),
            (430., 100.),
        ] {
            tap(&mut ui, x, y);
        }
        for _ in 0..1150 {
            ui.step();
        }
        assert!(ui.exterior().unwrap().can_cut());
        edge(&mut ui, 4, [430., 186.], true);
        for _ in 0..128 {
            ui.step();
        }
        let fraction = ui.exterior().unwrap().rig.progress(0);
        assert!(fraction > 0. && fraction < 1.);
        ui.frame(true);
        tap(&mut ui, 38., 20.);
        tap(&mut ui, 105., 150.);
        for _ in 0..122 {
            ui.step();
        }
        assert_eq!(ui.exterior().unwrap().rig.progress(0), fraction);
        edge(&mut ui, 4, [430., 186.], true);
        for _ in 0..620 {
            ui.step();
        }
        edge(&mut ui, 4, [430., 186.], false);
        assert!(ui.exterior().unwrap().rig.secured(0));
        tap(&mut ui, 430., 60.);
        tap(&mut ui, 430., 100.);
        for _ in 0..1600 {
            ui.step();
        }
        assert!(ui.exterior().unwrap().can_cut());
        edge(&mut ui, 4, [430., 186.], true);
        for _ in 0..235 {
            ui.step();
        }
        edge(&mut ui, 4, [430., 186.], false);
        assert!(ui.exterior().unwrap().rig.has_ice());
        tap(&mut ui, 335., 190.);
        assert!(!ui.exterior().unwrap().rig.has_ice());
        tap(&mut ui, 430., 140.);
        for _ in 0..1450 {
            ui.step();
        }
        tap(&mut ui, 430., 186.);
        for _ in 0..160 {
            ui.step();
        }
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert_eq!(ui.terminal.payroll.freight.count(9), 1);
        assert_eq!(ui.terminal.payroll.freight.count(7), 0);
        assert_eq!(ui.terminal.payroll.cash, 240);
    }

    #[test]
    fn eva_touch_pause_resume_and_tug_abort() {
        let mut ui = AppUi::new();
        dispatch(&mut ui);
        for (x, y) in [(170., 155.), (110., 75.), (285., 208.)] {
            tap(&mut ui, x, y);
        }
        ui.frame(true);
        assert!(ui.pixels.iter().all(|c| c[3] == 255));
        edge(&mut ui, 1, [55., 130.], true);
        edge(&mut ui, 2, [47., 58.], true);
        edge(&mut ui, 3, [230., 80.], true);
        move_touch(&mut ui, 3, [249., 77.]);
        for _ in 0..48 {
            assert!(!ui.step().shot);
        }
        ui.cancel();
        let e = ui.exterior().unwrap();
        let pos = e.position;
        assert!(pos[1] > 0. && pos[2] > 0. && e.yaw > 0.);
        tap(&mut ui, 38., 20.);
        assert!(ui.terminal.paused);
        tap(&mut ui, 105., 150.);
        assert_eq!(ui.exterior().unwrap().position, pos);
        tap(&mut ui, 420., 140.);
        for _ in 0..500 {
            ui.step();
        }
        assert!(ui.exterior().unwrap().ready());
        tap(&mut ui, 430., 186.);
        for _ in 0..160 {
            ui.step();
        }
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert_eq!(ui.terminal.payroll.cash, 240);
    }
    #[test]
    fn bridge_equips_each_selected_weapon_on_first_flight_and_keeps_it_on_pause() {
        for (y, weapon, mag, cost) in [
            (90., "WF516", 30, 160),
            (128., "C24", 24, 110),
            (151., "L12", 12, 210),
            (175., "VK8", 8, 185),
        ] {
            let mut ui = AppUi::new();
            dispatch(&mut ui);
            tap(&mut ui, 285., 156.);
            tap(&mut ui, 120., y);
            tap(&mut ui, 120., y);
            tap(&mut ui, 120., 210.);
            tap(&mut ui, 60., 156.);
            tap(&mut ui, 280., 210.);
            tap(&mut ui, 280., 210.);
            cross_space(&mut ui);
            let d = ui.drill.as_ref().unwrap();
            assert_eq!(d.weapon_name(), weapon);
            assert_eq!(d.ammo(), (mag, if weapon == "VK8" { 16 } else { mag }));
            assert_eq!(d.dock_balance(), Some(240 - cost));
            assert_eq!(ui.terminal.payroll.cash, 240);
            tap(&mut ui, 384., 199.);
            tap(&mut ui, 105., 150.);
            assert_eq!(ui.drill.as_ref().unwrap().weapon_name(), weapon);
            tap(&mut ui, 387., 52.);
            if ui.exterior().is_some() {
                cross_space(&mut ui);
            }
            assert_eq!(ui.terminal.payroll.cash, 240 - cost);
        }
    }
    #[test]
    fn registry_touch_cancel_purchase_reload_and_free_vault_deployment() {
        use company_game::drill::shift::{Payroll, Supply};
        let mut ui = AppUi::new();
        dispatch(&mut ui);
        ui.terminal.payroll.cash = 3180;
        for (x, y) in [(285., 155.), (260., 215.), (140., 56.), (38., 212.)] {
            tap(&mut ui, x, y);
        }
        assert_eq!(ui.terminal.payroll.cash, 3180);
        assert!(!ui.terminal.payroll.armory().licensed());
        for (x, y) in [(140., 56.), (240., 210.), (120., 175.), (250., 210.)] {
            tap(&mut ui, x, y);
        }
        assert_eq!(
            ui.terminal.payroll.armory().selected(),
            Some(Supply::Breaker)
        );
        assert_eq!(ui.terminal.payroll.cash, 0);
        let record = ui.terminal.payroll.encode();
        let mut ui = AppUi::new();
        ui.terminal.payroll = Payroll::decode(&record).unwrap();
        dispatch(&mut ui);
        for (x, y) in [(170., 155.), (117., 166.), (280., 210.)] {
            tap(&mut ui, x, y);
        }
        cross_space(&mut ui);
        let d = ui.drill.as_ref().unwrap();
        assert_eq!(d.site().unwrap().name(), "VAULT");
        assert_eq!(d.hostile_count(), 8);
        assert_eq!(d.dock_balance(), Some(0));
        assert_eq!(d.ammo(), (8, 16));
        assert!(d.shotgun());
        ui.frame(true);
        tap(&mut ui, 387., 52.);
        if ui.exterior().is_some() {
            cross_space(&mut ui);
        }
        assert_eq!(ui.terminal.payroll.cash, 0);
        assert_eq!(ui.terminal.payroll.last.unwrap().expenses, 0);
    }
    #[test]
    fn relay_touch_route_hides_supply_controls_while_aiming() {
        let mut ui = AppUi::new();
        dispatch(&mut ui);
        for (x, y) in [(170., 155.), (120., 130.), (280., 210.)] {
            tap(&mut ui, x, y);
        }
        cross_space(&mut ui);
        let d = ui.drill.as_ref().unwrap();
        assert_eq!(d.site().unwrap().name(), "RELAY");
        assert_eq!(d.hostile_count(), 6);
        tap(&mut ui, 47., 33.);
        for _ in 0..30 {
            ui.step();
        }
        assert!(hud::supply_balance(ui.drill.as_ref().unwrap()).is_none());
        tap(&mut ui, 416., 161.);
        assert!(ui.drill.as_ref().unwrap().pistol());
        tap(&mut ui, 47., 33.);
        for _ in 0..30 {
            ui.step();
        }
        tap(&mut ui, 416., 161.);
        let d = ui.drill.as_ref().unwrap();
        assert!(d.shotgun());
        assert_eq!(d.dock_balance(), Some(55));
        tap(&mut ui, 436., 31.);
        assert!(ui.step().shot);
        assert_eq!(ui.drill.as_ref().unwrap().traces().count(), 8);
        ui.frame(true);
    }

    // Drive the real stick with the wrist map. No position writes or skipped collision.
    fn follow_guide(ui: &mut AppUi) {
        let d = ui.drill.as_ref().unwrap();
        let path = d
            .site()
            .unwrap()
            .guide(d.station().unwrap().0, d.objective().map(|p| p.0));
        edge(ui, 1, [61., 162.], true);
        for (x, y) in path {
            for _ in 0..120 {
                let pos = ui.drill.as_ref().unwrap().station().unwrap().0;
                let dx = x as f32 + 0.5 - pos.x;
                let dy = y as f32 + 0.5 - pos.y;
                if dx.hypot(dy) < 0.28 {
                    break;
                }
                move_touch(ui, 1, [61. + dx * 25., 162. - dy * 25.]);
                ui.step();
            }
        }
        edge(ui, 1, [61., 162.], false);
        for _ in 0..25 {
            ui.step();
        }
        ui.frame(true);
        tap(ui, 387., 52.);
        if ui.exterior().is_some() {
            cross_space(ui);
        }
    }

    fn board() -> AppUi {
        let mut ui = AppUi::new();
        tap(&mut ui, 105., 150.);
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        tap(&mut ui, 402., 185.);
        assert_eq!(ui.terminal.screen(), Screen::Walk);
        assert!(ui.walking());
        ui
    }

    #[test]
    fn fly_from_bridge_pause_mine_and_weigh_once() {
        let mut ui = board();
        tap(&mut ui, 400., 94.);
        assert_eq!(ui.terminal.screen(), Screen::Helm);
        tap(&mut ui, 130., 85.);
        assert_eq!(ui.terminal.screen(), Screen::Orbit);
        ui.frame(true);
        assert!(ui.pixels.iter().all(|c| c[3] == 255));
        tap(&mut ui, 410., 61.);
        for _ in 0..900 {
            ui.step();
        }
        edge(&mut ui, 5, [410., 184.], true);
        for _ in 0..150 {
            ui.step();
        }
        ui.back();
        assert_eq!(ui.terminal.screen(), Screen::Recall);
        for _ in 0..250 {
            ui.step();
        }
        ui.back();
        assert_eq!(ui.terminal.screen(), Screen::Orbit);
        for _ in 0..250 {
            ui.step();
        }
        assert_eq!(ui.terminal.payroll.cash, 240);
        tap(&mut ui, 410., 100.);
        tap(&mut ui, 410., 185.);
        assert_eq!(ui.terminal.screen(), Screen::Orbit);
        for _ in 0..1000 {
            ui.step();
        }
        tap(&mut ui, 410., 185.);
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert_eq!(ui.terminal.payroll.belt.ticket.unwrap().cargo, [1, 0, 0, 0]);
        for _ in 0..2 {
            tap(&mut ui, 400., 104.);
            assert_eq!(
                ui.terminal.screen(),
                Screen::Bridge(company_ui::Deck::Appraisal)
            );
            ui.frame(true);
            ui.back();
            assert_eq!(ui.terminal.payroll.cash, 240);
            assert_eq!(ui.terminal.payroll.freight.count(6), 1);
        }
    }

    #[test]
    fn cutter_recall_discards_cargo_and_releases_controls() {
        let mut ui = board();
        let before = ui.terminal.payroll.encode();
        tap(&mut ui, 400., 94.);
        tap(&mut ui, 310., 85.);
        tap(&mut ui, 410., 61.);
        for _ in 0..750 {
            ui.step();
        }
        edge(&mut ui, 5, [410., 184.], true);
        for _ in 0..200 {
            ui.step();
        }
        edge(&mut ui, 5, [410., 184.], false);
        tap(&mut ui, 45., 20.);
        assert_eq!(ui.terminal.screen(), Screen::Recall);
        tap(&mut ui, 309., 187.);
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert_eq!(ui.terminal.payroll.encode(), before);
        tap(&mut ui, 400., 185.);
        assert_eq!(ui.terminal.screen(), Screen::Walk);
    }

    #[test]
    fn boarding_crawler_uses_real_touch_pause_rail_and_clinic() {
        let mut ui = board();
        tap(&mut ui, 378., 93.);
        tap(&mut ui, 319., 90.);
        tap(&mut ui, 154., 54.);
        for _ in 0..980 {
            ui.step();
        }
        tap(&mut ui, 154., 54.);
        assert_eq!(ui.ship.scene(), company_ui::ship::Scene::Freezer);
        ui.frame(true);
        assert!(ui.pixels.iter().all(|pixel| pixel[3] == 255));
        ui.back();
        for _ in 0..14000 {
            ui.step();
        }
        ui.back();
        for n in [98, 89, 135, 133] {
            walk_deck(&mut ui, 0., 1., n);
            if n == 135 {
                tap(&mut ui, 410., 60.);
            }
            tap(&mut ui, 410., 182.);
        }
        tap(&mut ui, 410., 23.);
        tap(&mut ui, 410., 98.);
        for _ in 0..750 {
            ui.step();
        }
        tap(&mut ui, 410., 182.);
        assert_eq!(ui.ship.scene(), company_ui::ship::Scene::Belt);
        assert_eq!(ui.terminal.payroll.market.calls, 0);
        tap(&mut ui, 410., 98.);
        for _ in 0..1050 {
            ui.step();
        }
        tap(&mut ui, 410., 182.);
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert_eq!(ui.terminal.payroll.market.calls, 1);
        tap(&mut ui, 410., 74.);
        assert_eq!(ui.terminal.screen(), Screen::Exchange);
        tap(&mut ui, 235., 194.);
        assert_eq!(ui.terminal.payroll.cash, 240);
        tap(&mut ui, 235., 194.);
        assert_eq!(ui.terminal.payroll.cash, 335);
        tap(&mut ui, 410., 20.);
        ui.frame(true);
        ui.back();
        assert_eq!(ui.terminal.screen(), Screen::Dock);
    }
    fn walk_deck(ui: &mut AppUi, x: f32, y: f32, ticks: usize) {
        edge(ui, 1, [60. + 40. * x, 158. - 40. * y], true);
        for _ in 0..ticks {
            ui.step();
        }
        edge(ui, 1, [60., 158.], false);
    }

    #[test]
    fn walk_from_bridge_to_first_job_then_sign_at_winch() {
        use company_game::ship::Port;
        use company_ui::Deck;
        let mut ui = board();
        ui.frame(true);
        assert!(ui.pixels.iter().all(|c| c[3] == 255));
        tap(&mut ui, 410., 184.);
        assert_eq!(ui.terminal.screen(), Screen::Bridge(Deck::Handover));
        tap(&mut ui, 280., 210.);
        tap(&mut ui, 280., 210.);
        assert!(ui.walking() && ui.drill.is_none());
        walk_deck(&mut ui, 0., -1., 197);
        walk_deck(&mut ui, 1., 0., 43);
        assert_eq!(ui.ship.walk.nearest(), Some(Port::Mess));
        edge(&mut ui, 2, [400., 182.], true);
        edge(&mut ui, 2, [320., 180.], false);
        assert_eq!(ui.terminal.payroll.cash, 240);
        tap(&mut ui, 400., 182.);
        tap(&mut ui, 400., 182.);
        assert_eq!(ui.terminal.payroll.cash, 120);
        walk_deck(&mut ui, -1., 0., 43);
        walk_deck(&mut ui, 0., -1., 285);
        assert_eq!(ui.ship.walk.nearest(), Some(Port::Hatch));
        tap(&mut ui, 390., 181.);
        tap(&mut ui, 280., 210.);
        cross_space(&mut ui);
        assert!(ui.is_live_drill());
        for _ in 0..3 {
            follow_guide(&mut ui);
        }
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert!(ui.terminal.payroll.book.pending());
        tap(&mut ui, 400., 104.);
        assert_eq!(ui.terminal.screen(), Screen::Bridge(Deck::Appraisal));
        tap(&mut ui, 260., 210.);
        assert_eq!(ui.terminal.screen(), Screen::Bridge(Deck::Manifest));
        ui.back();
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert!(!ui.terminal.payroll.meal);
        tap(&mut ui, 390., 181.);
        assert!(ui.walking(), "no second departure before signing");
        walk_deck(&mut ui, 0., -1., 411);
        walk_deck(&mut ui, -1., 0., 40);
        assert_eq!(ui.ship.walk.nearest(), Some(Port::Winch));
        tap(&mut ui, 390., 181.);
        assert_eq!(ui.terminal.screen(), Screen::Bridge(Deck::Manifest));
        tap(&mut ui, 130., 160.);
        assert_eq!(ui.terminal.payroll.cash, 360);
        assert_eq!(ui.terminal.payroll.book.done(), 1);
        tap(&mut ui, 53., 211.);
        assert!(ui.walking());
        assert_eq!(ui.terminal.payroll.cash, 360);
    }

    #[test]
    fn walk_and_pan_cancel_together_and_radio_returns_to_the_deck() {
        let mut ui = board();
        let scale = viewport(&ui).scale;
        edge(&mut ui, 1, [104., 158.], true);
        edge(&mut ui, 2, [210., 123.], true);
        for _ in 0..66 {
            ui.step();
        }
        move_touch(&mut ui, 2, [248., 116.]);
        assert!((ui.ship.walk.yaw - 38. * scale * 0.004).abs() < 0.001);
        ui.cancel();
        let pos = ui.ship.walk.position;
        let yaw = ui.ship.walk.yaw;
        for _ in 0..66 {
            ui.step();
        }
        move_touch(&mut ui, 2, [313., 116.]);
        assert_eq!(ui.ship.walk.position, pos);
        assert_eq!(ui.ship.walk.yaw, yaw);
        tap(&mut ui, 408., 180.);
        assert!(matches!(ui.terminal.screen(), Screen::Radio(_)));
        ui.back();
        assert!(ui.walking());
        assert_eq!(ui.ship.walk.position, pos);
        ui.back();
        assert_eq!(ui.terminal.screen(), Screen::Dock);
    }
    #[test]
    fn first_order_can_be_walked_and_signed_after_restarting_at_the_tug() {
        use company_ui::Deck;
        let mut ui = AppUi::new();
        start_job(&mut ui);
        follow_guide(&mut ui);
        assert_eq!(ui.drill.as_ref().unwrap().objective(), Some((1, false)));
        follow_guide(&mut ui);
        assert!(ui.drill.as_ref().unwrap().fulfilled());
        follow_guide(&mut ui);
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        let snapshot = ui.terminal.payroll.encode();
        for (y, cash, kept) in [(160., 480, false), (210., 240, true)] {
            let mut resumed = AppUi::new();
            resumed.terminal.payroll =
                company_game::drill::shift::Payroll::decode(&snapshot).unwrap();
            dispatch(&mut resumed);
            assert_eq!(resumed.terminal.screen(), Screen::Bridge(Deck::Manifest));
            tap(&mut resumed, 130., y);
            assert_eq!(resumed.terminal.screen(), Screen::Bridge(Deck::Journal(1)));
            assert_eq!(resumed.terminal.payroll.cash, cash);
            assert_eq!(resumed.terminal.payroll.book.kept(1), kept);
            tap(&mut resumed, 280., 210.);
            assert_eq!(resumed.terminal.payroll.book.done(), 1);
            tap(&mut resumed, 280., 210.);
            assert_eq!(
                resumed.drill.as_ref().unwrap().objective(),
                Some((3, false))
            );
        }
    }
    #[test]
    fn first_shift_scan_is_not_an_immediate_sale() {
        let mut ui = AppUi::new();
        start_job(&mut ui);
        walk(&mut ui, 0., -42., 42);
        tap(&mut ui, 387., 52.);
        if ui.exterior().is_some() {
            cross_space(&mut ui);
        }
        let d = ui.drill.as_ref().unwrap();
        assert_eq!(d.objective(), Some((1, false)));
        assert_eq!(d.cargo(), 0);
        assert_eq!(d.hostile_count(), 0);
        ui.frame(true);
    }
    #[test]
    fn touch_order_requires_release_inside_and_charges_once() {
        let mut ui = AppUi::new();
        ui.terminal.payroll.cash = 200;
        start_job(&mut ui);
        edge(&mut ui, 10, [155., 160.], true);
        edge(&mut ui, 10, [230., 160.], false);
        assert!(ui.drill.as_ref().unwrap().pistol());
        tap(&mut ui, 155., 160.);
        tap(&mut ui, 155., 160.);
        assert_eq!(ui.drill.as_ref().unwrap().ammo(), (30, 30));
        tap(&mut ui, 387., 52.);
        if ui.exterior().is_some() {
            cross_space(&mut ui);
        }
        assert_eq!(ui.terminal.payroll.cash, 40);
    }
    fn dispatch(ui: &mut AppUi) {
        tap(ui, 105., 150.);
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert!(ui.ship.walk.is_dock());
        tap(ui, 400., 138.);
    }
    fn start_job(ui: &mut AppUi) {
        dispatch(ui);
        tap(ui, 65., 155.);
        tap(ui, 285., 208.);
        tap(ui, 285., 208.);
        cross_space(ui);
    }
    #[test]
    fn shift_pauses_across_lab_and_returns_with_cargo() {
        let mut ui = AppUi::new();
        dispatch(&mut ui);
        tap(&mut ui, 170., 155.);
        tap(&mut ui, 110., 75.);
        tap(&mut ui, 285., 208.);
        cross_space(&mut ui);
        assert_eq!(ui.drill.as_ref().unwrap().site().unwrap().name(), "FERRY");
        walk(&mut ui, 0., -42., 42);
        tap(&mut ui, 387., 52.);
        if ui.exterior().is_some() {
            cross_space(&mut ui);
        }
        assert_eq!(ui.drill.as_ref().unwrap().cargo(), 80);
        tap(&mut ui, 384., 199.);
        assert!(ui.terminal.paused);
        tap(&mut ui, 285., 150.);
        tap(&mut ui, 180., 200.);
        assert!(ui.drill.as_ref().unwrap().station().is_none());
        tap(&mut ui, 384., 199.);
        ui.back();
        tap(&mut ui, 105., 150.);
        assert_eq!(ui.drill.as_ref().unwrap().cargo(), 80);
        walk(&mut ui, 0., 42., 54);
        tap(&mut ui, 387., 52.);
        if ui.exterior().is_some() {
            cross_space(&mut ui);
        }
        assert_eq!(ui.terminal.screen(), Screen::Dock);
        assert_eq!(ui.terminal.payroll.last.unwrap().gross(), 0);
        assert_eq!(ui.terminal.payroll.freight.count(0), 1);
        for _ in 0..2 {
            tap(&mut ui, 400., 104.);
            assert_eq!(
                ui.terminal.screen(),
                Screen::Bridge(company_ui::Deck::Appraisal)
            );
            tap(&mut ui, 45., 210.);
            assert_eq!(ui.terminal.screen(), Screen::Dock);
        }
        assert_eq!(ui.terminal.payroll.book.done(), 0);
        assert_eq!(ui.terminal.payroll.cash, 240);
        tap(&mut ui, 50., 64.);
        assert_eq!(
            ui.terminal.screen(),
            Screen::Bridge(company_ui::Deck::Cargo(0))
        );
        tap(&mut ui, 71., 61.);
        tap(&mut ui, 83., 84.);
        assert!(matches!(
            ui.terminal.screen(),
            Screen::Bridge(company_ui::Deck::Ship(_))
        ));
        tap(&mut ui, 43., 210.);
        assert_eq!(ui.terminal.payroll.cash, 240);
        tap(&mut ui, 44., 214.);
        tap(&mut ui, 240., 100.);
        tap(&mut ui, 200., 210.);
        assert!(matches!(
            ui.terminal.screen(),
            Screen::Bridge(company_ui::Deck::Sent(_))
        ));
        assert_eq!(ui.terminal.payroll.cash, 420);
        tap(&mut ui, 200., 210.);
        assert_eq!(ui.terminal.payroll.freight.total(), 0);
        assert_eq!(ui.terminal.payroll.cash, 420);
        assert!(!ui.terminal.paused);
    }

    fn enter(ui: &mut AppUi) {
        tap(ui, 285., 150.);
        tap(ui, 285., 200.);
        assert_eq!(ui.terminal.screen(), Screen::Briefing);
        tap(ui, 240., 200.);
        assert_eq!(ui.terminal.screen(), Screen::Suit);
        tap(ui, 240., 200.);
        assert!(ui.is_live_drill());
        assert_eq!(ui.drill.as_ref().unwrap().ammo(), (30, u16::MAX));
    }

    fn walk(ui: &mut AppUi, dx: f32, dy: f32, ticks: usize) {
        edge(ui, 1, [61., 162.], true);
        move_touch(ui, 1, [61. + dx, 162. + dy]);
        for _ in 0..ticks * 2 {
            ui.step();
        }
        edge(ui, 1, [61. + dx, 162. + dy], false);
        for _ in 0..24 {
            ui.step();
        }
    }

    #[test]
    fn native_terminal_route_shot_reload_inspection_exit_and_reentry() {
        let mut ui = AppUi::new();
        let contract = ui.readout;
        enter(&mut ui);
        ui.frame(true);
        let first = ui.pixels.clone();
        tap(&mut ui, 435., 32.);
        assert!(ui.step().shot);
        assert_eq!(ui.drill.as_ref().unwrap().ammo().0, 29);
        ui.frame(true);
        assert!(first != ui.pixels, "shot affects the rendered frame");
        tap(&mut ui, 387., 22.);
        assert_eq!(ui.step().reload, 1, "reload started from the tap");
        let mut received = 0;
        for _ in 0..290 {
            received |= ui.step().reload;
        }
        assert_eq!(received & 6, 6, "actual reload emitted insert and bolt");
        assert_eq!(ui.drill.as_ref().unwrap().ammo(), (30, u16::MAX));

        let t = ui.drill.as_ref().unwrap().elapsed();
        tap(&mut ui, 387., 52.);
        assert!(!ui.is_live_drill());
        ui.frame(true);
        let rear = ui.pixels.clone();
        edge(&mut ui, 1, [230., 110.], true);
        move_touch(&mut ui, 1, [315., 110.]);
        edge(&mut ui, 1, [315., 110.], false);
        ui.frame(true);
        assert!(
            rear != ui.pixels,
            "model drag rotates the actual rasterized wolf"
        );
        assert!(ui.step().is_empty());
        assert_eq!(
            ui.drill.as_ref().unwrap().elapsed(),
            t,
            "inspection freezes combat"
        );
        tap(&mut ui, 429., 30.);
        assert!(ui.is_live_drill());
        tap(&mut ui, 384., 199.);
        assert_eq!(ui.terminal.screen(), Screen::Suit);
        assert!(ui.drill.is_none());
        tap(&mut ui, 240., 200.);
        let d = ui.drill.as_ref().unwrap();
        assert_eq!(
            (d.ammo(), d.health(), d.hostile_count(), d.elapsed()),
            ((30, u16::MAX), 100, 4, 0.)
        );
        assert_eq!(ui.readout, contract);
    }

    #[test]
    fn dock_touch_buys_multiple_med_packs_and_opens_injector_controls() {
        let mut ui = AppUi::new();
        dispatch(&mut ui);
        for (x, y) in [(170., 155.), (120., 130.), (280., 210.)] {
            tap(&mut ui, x, y);
        }
        cross_space(&mut ui);
        ui.frame(true);
        tap(&mut ui, 147., 133.); // WRAP x2
        tap(&mut ui, 147., 133.); // another pack on the same sortie
        tap(&mut ui, 274., 133.); // EPI
        tap(&mut ui, 320., 133.); // TXA
        let drill = ui.drill.as_ref().unwrap();
        let stocks = drill.medical_telemetry();
        assert_eq!((stocks[28], stocks[41], stocks[42]), (8., 1., 1.));
        assert_eq!(drill.dock_balance(), Some(143));
        tap(&mut ui, 125., 199.);
        ui.frame(true);
        tap(&mut ui, 345., 117.); // Epinephrine
        tap(&mut ui, 350., 161.);
        ui.step();
        let m = ui.drill.as_ref().unwrap().medical_telemetry();
        assert_eq!(
            (m[31], m[41]),
            (-1., 1.),
            "no need for a dose on a fresh body"
        );
    }

    #[test]
    fn live_round_wound_and_bandage_through_the_touch_hud() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        // Round the spawn lane's corner into the original GuNTest map.
        walk(&mut ui, 0., -27., 94);
        walk(&mut ui, -27., 0., 36);
        walk(&mut ui, 0., -26., 85);
        let mut heard = false;
        for _ in 0..1080 {
            let m = ui.drill.as_ref().unwrap().medical_telemetry();
            if m[36] > 0. && m[37] > 0. {
                break;
            }
            heard |= ui.step().hostile.is_some();
        }
        let before = ui.drill.as_ref().unwrap().medical_telemetry();
        assert!(
            heard || ui.drill.as_ref().unwrap().status().0 > 0,
            "no hostile contact"
        );
        assert!(
            before[36] > 0. && before[37] > 0.,
            "no treatable wound; packet: {before:?}"
        );
        tap(&mut ui, 125., 199.);
        ui.frame(true);
        tap(&mut ui, 345., 77.); // WRAP
        tap(&mut ui, 350., 161.); // APPLY auto-selected triage zone
        assert!(!ui.step().shot);
        assert_eq!(ui.drill.as_ref().unwrap().medical_telemetry()[31], 0.);
        tap(&mut ui, 435., 32.);
        assert!(!ui.step().shot, "treatment actually locks the hands");
        for _ in 0..280 {
            if ui.drill.as_ref().unwrap().care_interrupted() {
                break;
            }
            ui.step();
        }
        assert!(
            ui.drill.as_ref().unwrap().care_interrupted(),
            "fire should interrupt treatment"
        );
        assert_eq!(
            ui.drill.as_ref().unwrap().medical_telemetry()[28],
            before[28]
        );

        walk(&mut ui, 0., 29., 126);
        walk(&mut ui, 30., 0., 64);
        // Move behind the center lane's cover before trying care again.
        walk(&mut ui, 0., 27., 123);
        let safe = ui.drill.as_ref().unwrap().medical_telemetry();
        let priority = safe[35] as usize;
        assert!(
            safe[7 + priority] > 0. && safe[37] > 0.,
            "must reach cover with a treatable wound"
        );
        tap(&mut ui, 125., 199.);
        tap(&mut ui, 345., 77.);
        tap(&mut ui, 350., 161.);
        ui.step();
        for _ in 0..320 {
            ui.step();
        }
        let after = ui.drill.as_ref().unwrap().medical_telemetry();
        assert_eq!(after[28], safe[28] - 1., "care completes behind cover");
        assert_eq!(after[7 + priority], 0.);
        assert!(after[23] <= safe[23], "bandage must not restore lost blood");
        ui.frame(true);
        tap(&mut ui, 384., 199.);
        assert_eq!(ui.terminal.screen(), Screen::Suit);
    }

    #[test]
    fn repeated_safe_area_reentry_has_no_old_inputs_or_active_enemies_from_last_round() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        let contract = ui.readout;
        for round in 0..24 {
            // Common short widescreen, tall widescreen, and an asymmetric notch.
            let safe = [[0, 0, 960, 540], [124, 12, 1932, 891], [8, 0, 1272, 688]][round % 3];
            let tap_safe = |ui: &mut AppUi, local| {
                let (w, h) = ui.frame_size();
                let v = Viewport::fit_canvas(safe, w, h).unwrap();
                for pressed in [true, false] {
                    ui.pointer_edge(2, physical(v, local), pressed, Some(v), true);
                }
            };
            tap_safe(&mut ui, [433., 30.]);
            assert!(ui.step().shot);
            assert_eq!(ui.drill.as_ref().unwrap().ammo().0, 29);
            ui.frame(true);
            tap_safe(&mut ui, [384., 199.]);
            assert!(ui.drill.is_none());
            tap_safe(&mut ui, [229., 202.]);
            assert_eq!(ui.drill.as_ref().unwrap().hostile_count(), 4);
            assert!(!ui.step().shot);
            assert_eq!(ui.drill.as_ref().unwrap().ammo().0, 30);
            assert_eq!(ui.readout, contract);
        }
    }

    #[test]
    fn lights_and_ads_use_live_raster_and_keep_authoritative_aim() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        ui.frame(true);
        let baseline = ui.pixels.clone();
        let aim = ui.drill.as_ref().unwrap().view().yaw;
        tap(&mut ui, 446., 84.);
        ui.step();
        assert!(ui.drill.as_ref().unwrap().flashlight());
        ui.frame(true);
        assert!(baseline != ui.pixels);
        tap(&mut ui, 47., 33.);
        for _ in 0..30 {
            ui.step();
        }
        assert_eq!(ui.drill.as_ref().unwrap().sight(), 1.);
        assert_eq!(ui.drill.as_ref().unwrap().view().yaw, aim);
        ui.frame(true);
        let ads_frame = ui.pixels.clone();
        tap(&mut ui, 435., 32.);
        assert!(ui.step().shot);
        tap(&mut ui, 387., 22.);
        for _ in 0..20 {
            ui.step();
        }
        assert_eq!(ui.drill.as_ref().unwrap().sight(), 0.);
        ui.frame(true);
        assert!(ads_frame != ui.pixels);
    }

    #[test]
    fn bodycam_impact_is_visual_and_recovers_through_live_gu_n_test() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        let (yaw, pitch, idle_lens) = {
            let d = ui.drill.as_ref().unwrap();
            (d.view().yaw, d.view().pitch, d.bodycam_optics().lens)
        };
        tap(&mut ui, 435., 32.);
        assert!(ui.step().shot);
        {
            let d = ui.drill.as_ref().unwrap();
            assert!(d.bodycam_optics().lens > idle_lens + 0.06);
            let view = d.view();
            assert!(view.pitch > pitch, "the PR's existing recoil still applies");
            assert!(view.roll.abs() > 0.03);
        }
        ui.frame(true);
        let active = ui.pixels.clone();
        let mut settings = ui.terminal.settings();
        settings.bodycam = false;
        ui.terminal.set_settings(settings);
        ui.frame(true);
        assert_ne!(ui.pixels, active);
        for _ in 0..120 {
            ui.step();
        }
        let d = ui.drill.as_ref().unwrap();
        assert!((d.bodycam_optics().lens - idle_lens).abs() < 1e-5);
        let yaw_delta = d.view().yaw - yaw;
        assert!(yaw_delta.sin().abs() < 0.001);
        assert!((d.view().pitch - pitch).abs() < 0.001);
    }

    #[test]
    fn full_quality_photo_captures_the_scene_without_advancing_simulation() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        ui.frame(true);
        let elapsed = ui.drill.as_ref().unwrap().elapsed();
        let hud = ui.pixels.clone();
        let still = ui.clean_photo();
        assert_eq!(still.len(), 1280 * 576);
        assert!(still.iter().all(|p| p[3] == 255));
        assert!(still.iter().any(|p| p[0] > 65));
        assert_eq!(ui.drill.as_ref().unwrap().elapsed(), elapsed);
        assert_eq!(ui.pixels, hud);
    }

    #[test]
    fn ship_radio_leaves_the_live_contract_and_lab_alone() {
        let mut ui = AppUi::new();
        let contract = ui.readout;
        tap(&mut ui, 285., 150.);
        tap(&mut ui, 285., 203.);
        for y in [170., 210.] {
            tap(&mut ui, 150., 152.);
            tap(&mut ui, 150., y);
            tap(&mut ui, 150., 170.);
            tap(&mut ui, 150., y);
            ui.frame(true);
            assert!(matches!(ui.terminal.screen(), Screen::Radio(_)));
            assert!(ui.drill.is_none());
            tap(&mut ui, 150., 170.);
            assert_eq!(ui.terminal.screen(), Screen::Briefing);
            assert_eq!(ui.readout, contract);
        }
        tap(&mut ui, 230., 203.);
        assert_eq!(ui.terminal.screen(), Screen::Suit);
        tap(&mut ui, 230., 203.);
        assert!(ui.is_live_drill());
        assert_eq!(ui.readout, contract);
    }

    #[test]
    fn bridge_from_home_and_settings_apply_without_losing_contract() {
        let mut ui = AppUi::new();
        let original = ui.readout;
        tap(&mut ui, 285., 150.);
        assert_eq!(ui.terminal.screen(), Screen::Settings);
        for y in [65., 95., 125., 155.] {
            tap(&mut ui, 80., y);
        }
        let ui_settings = ui.terminal.settings();
        assert!(!ui_settings.sfx && !ui_settings.bodycam);
        assert!(ui_settings.look.multiplier() > 1.);
        assert_eq!(ui_settings.fps.as_hz(), 30);
        ui.back();
        start_job(&mut ui);
        assert!(ui.is_live_drill());
        ui.frame(true);
        let no_bodycam = ui.pixels.clone();
        ui.terminal.set_settings(company_ui::Settings::default());
        ui.frame(true);
        assert!(
            ui.pixels != no_bodycam,
            "bodycam toggle actually changes the displayed frame"
        );
        tap(&mut ui, 384., 199.);
        assert_eq!(ui.terminal.screen(), Screen::Terminal);
        assert_eq!(ui.readout, original);
        assert!(ui.drill.is_none());
    }

    #[test]
    fn two_lean_pads_hold_correct_sides_and_recenter_while_walking() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        let origin = ui.drill.as_ref().unwrap().view();
        edge(&mut ui, 1, [105., 32.], true);
        for _ in 0..60 {
            ui.step();
        }
        let left = ui.drill.as_ref().unwrap().view();
        assert!(left.x < origin.x && left.roll < -0.1);
        edge(&mut ui, 1, [105., 32.], false);
        edge(&mut ui, 2, [145., 32.], true);
        edge(&mut ui, 3, [61., 162.], true);
        move_touch(&mut ui, 3, [61., 140.]);
        for _ in 0..80 {
            ui.step();
        }
        let right = ui.drill.as_ref().unwrap().view();
        assert!(right.x > origin.x && right.y > origin.y && right.roll > 0.09);
        edge(&mut ui, 2, [145., 32.], false);
        edge(&mut ui, 3, [61., 140.], false);
        for _ in 0..104 {
            ui.step();
        }
        let settled = ui.drill.as_ref().unwrap().view();
        assert!((settled.x - origin.x).abs() < 1e-5 && settled.roll.abs() < 0.002);
        assert_eq!(settled.yaw, origin.yaw, "lean must not turn the aim");
    }

    #[test]
    fn focus_cancel_and_portrait_gate_never_leak_a_trigger() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        edge(&mut ui, 1, [437., 29.], true);
        edge(&mut ui, 2, [61., 162.], true);
        move_touch(&mut ui, 2, [61., 131.]);
        assert!(ui.step().shot);
        let ammo = ui.drill.as_ref().unwrap().ammo();
        ui.cancel();
        for _ in 0..50 {
            assert!(!ui.step().shot);
        }
        assert_eq!(ui.drill.as_ref().unwrap().ammo(), ammo);
        let v = Viewport::fit_canvas([16, 24, 355, 660], hud::WIDTH, hud::HEIGHT).unwrap();
        let fire = physical(v, [437., 29.]);
        ui.pointer_edge(1, fire, true, Some(v), false);
        ui.pointer_edge(1, fire, false, Some(v), false);
        assert!(!ui.step().shot);
        ui.frame(false);
        let exit = physical(v, [384., 199.]);
        ui.pointer_edge(2, exit, true, Some(v), false);
        ui.pointer_edge(2, exit, false, Some(v), false);
        assert_eq!(ui.terminal.screen(), Screen::Suit);
    }

    #[test]
    fn shafts_deploy_from_scanner_and_four_pointers_drive_one_step() {
        for (row, count) in [(60., 6), (96., 8)] {
            let mut ui = AppUi::new();
            dispatch(&mut ui);
            for (x, y) in [(170., 155.), (262., row), (280., 210.)] {
                tap(&mut ui, x, y);
            }
            cross_space(&mut ui);
            let d = ui.drill.as_ref().unwrap();
            assert_eq!(d.hostile_count(), count);
            let initial = d.view();
            for (id, p) in [
                (2, [55., 160.]),
                (4, [312., 100.]),
                (0, [48., 32.]),
                (9, [442., 32.]),
            ] {
                edge(&mut ui, id, p, true);
            }
            move_touch(&mut ui, 2, [55., 120.]);
            move_touch(&mut ui, 4, [324., 96.]);
            assert!(ui.step().shot);
            for _ in 0..23 {
                ui.step();
            }
            let d = ui.drill.as_ref().unwrap();
            assert!(d.view().y > initial.y && d.view().yaw != initial.yaw && d.sight() == 1.);
            assert_eq!(d.aim_offset(), [0., 0.]);
            ui.cancel();
            for _ in 0..24 {
                assert!(!ui.step().shot);
            }
            assert_eq!(ui.drill.as_ref().unwrap().sight(), 0.);
        }
    }
}
