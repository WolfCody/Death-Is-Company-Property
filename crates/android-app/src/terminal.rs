// SPDX-License-Identifier: GPL-3.0-or-later
use android_activity::{
    input::{InputEvent, KeyAction, Keycode, MotionAction},
    ndk::{hardware_buffer_format::HardwareBufferFormat, native_window::NativeWindow},
    AndroidApp, InputStatus, MainEvent, PollEvent,
};
use company_audio::android::Mixer;
use company_game::drill::{Drill, DrillInput};
use company_ui::{
    dzek_preview::{DzekPreview, PreviewError},
    hud::{self, Controls, Inspector},
    test_scene::{Camera, EnemyPose, SceneRenderer, Trace},
    viewmodel::{Foreground, Pose},
    Screen, SuitReadout, Terminal, Viewport, HEIGHT, WIDTH,
};
use std::time::{Duration, Instant};

const TICK: Duration = Duration::from_nanos(16_666_667);
const FRAME: Duration = Duration::from_nanos(33_333_333);

struct AppUi {
    terminal: Terminal,
    readout: SuitReadout,
    controls: Controls,
    drill: Option<Drill>,
    scene: SceneRenderer,
    audio: Option<Mixer>,
    audio_failed: bool,
    foreground: Foreground,
    inspect: Option<Inspector>,
    dzek: Option<Result<DzekPreview, PreviewError>>,
    traces: Vec<Trace>,
    pixels: Vec<[u8; 4]>,
    columns: Vec<Option<usize>>,
}

impl AppUi {
    fn is_drill(&self) -> bool {
        self.terminal.screen() == Screen::Drill
    }

    fn is_live_drill(&self) -> bool {
        self.is_drill() && self.inspect.is_none()
    }

    fn frame_size(&self) -> (usize, usize) {
        if self.is_drill() {
            (hud::WIDTH, hud::HEIGHT)
        } else {
            (WIDTH, HEIGHT)
        }
    }

    fn cancel(&mut self) {
        self.terminal.cancel();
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
        if self.is_drill() {
            self.drill = None;
        }
        self.cancel();
        self.terminal.back();
    }

    fn route(
        &mut self,
        event: &InputEvent<'_>,
        viewport: Option<Viewport>,
        landscape: bool,
    ) -> InputStatus {
        match event {
            InputEvent::MotionEvent(motion) => match motion.action() {
                MotionAction::Cancel => self.cancel(),
                MotionAction::Move if self.is_drill() => {
                    if let Some(v) = viewport {
                        for p in motion.pointers() {
                            let point = v.local_xy(p.x(), p.y());
                            if let Some(inspect) = &mut self.inspect {
                                inspect.moved(p.pointer_id(), point);
                            } else {
                                self.controls.moved(p.pointer_id(), point);
                            }
                        }
                    }
                }
                MotionAction::Down
                | MotionAction::Up
                | MotionAction::PointerDown
                | MotionAction::PointerUp => {
                    let index = motion.pointer_index();
                    if index < motion.pointer_count() {
                        let p = motion.pointer_at_index(index);
                        let is_down = matches!(
                            motion.action(),
                            MotionAction::Down | MotionAction::PointerDown
                        );
                        let id = p.pointer_id();
                        if self.is_drill() {
                            let point =
                                viewport.map_or([f32::NAN; 2], |v| v.local_xy(p.x(), p.y()));
                            if let Some(inspect) = &mut self.inspect {
                                if is_down {
                                    inspect.down(id, point);
                                } else if inspect.up(id, point) {
                                    self.back();
                                }
                            } else {
                                if is_down {
                                    if landscape {
                                        self.controls.down(id, point);
                                    } else {
                                        self.controls.portrait_down(id, point);
                                    }
                                } else {
                                    self.controls.up(id, point);
                                }
                                if self.controls.take_exit() {
                                    self.back();
                                } else if self.controls.take_model() {
                                    self.cancel();
                                    self.inspect = Some(Inspector::default());
                                }
                            }
                        } else {
                            let point = viewport.and_then(|v| v.logical(p.x(), p.y()));
                            if is_down {
                                self.terminal.touch_down(id, point);
                            } else {
                                self.terminal.touch_up(id, point);
                                if self.is_drill() {
                                    self.drill = Some(Drill::default());
                                }
                            }
                        }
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

    fn step(&mut self) {
        let input = self.controls.take_input();
        if let Some(drill) = &mut self.drill {
            drill.step(
                DrillInput {
                    forward: input.forward,
                    strafe: input.strafe,
                    look_x: input.look_x,
                    look_y: input.look_y,
                    lean: input.lean,
                    fire: input.fire,
                    reload: input.reload,
                    sprint: input.sprint,
                    jump: input.jump,
                    treatment: input.treatment,
                },
                TICK.as_secs_f32(),
            );
            self.controls
                .sync_medical(&drill.medical_telemetry(), input.treatment > 0);
            let (_, complete, failed) = drill.status();
            if complete || failed {
                self.controls.close_med();
            }
            let events = drill.take_audio();
            if !events.is_empty() && !self.audio_failed {
                if self.audio.is_none() {
                    match Mixer::new() {
                        Ok(mixer) => self.audio = Some(mixer),
                        Err(error) => {
                            log::warn!("GuNTest audio unavailable: {error}");
                            self.audio_failed = true;
                        }
                    }
                }
                if let Some(mixer) = &mut self.audio {
                    mixer.emit(events.shot, events.reload, events.footsteps);
                    if let Some(shot) = events.hostile {
                        mixer.emit_hostile(shot.distance, shot.pan, shot.voice);
                    }
                }
            }
        }
    }

    fn frame(&mut self, landscape: bool) {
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
        if let Some(drill) = &self.drill {
            if !landscape {
                hud::rotate_notice(&mut self.pixels);
                return;
            }
            let view = drill.view();
            let camera = Camera {
                x: view.x,
                y: view.y,
                z: view.z,
                yaw: view.yaw,
                pitch: view.pitch,
                roll: view.roll,
            };
            self.scene.render_fighters(
                &mut self.pixels,
                hud::WIDTH,
                hud::HEIGHT,
                camera,
                drill.enemy_frames().map(|a| EnemyPose {
                    pos: [a.pos.x, a.pos.y],
                    face: [a.face.x, a.face.y],
                    lean: a.lean,
                    stride: a.stride,
                    flash: a.flash,
                    reload: a.reload,
                    plates: a.plates,
                    down: a.down,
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
            self.scene.traces(
                &mut self.pixels,
                hud::WIDTH,
                hud::HEIGHT,
                camera,
                &self.traces,
            );
            self.foreground.render(
                &mut self.pixels,
                hud::WIDTH,
                hud::HEIGHT,
                Pose {
                    reload: drill.reload_progress(),
                    bolt: drill.bolt_progress(),
                    roll: view.roll,
                    motion: drill.weapon_motion(),
                },
            );
            let (loaded, reserve) = drill.ammo();
            let (reports, complete, failed) = drill.status();
            let (overheated, jammed) = drill.weapon_warnings();
            hud::overlay_trauma(
                &mut self.pixels,
                &self.controls,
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
                    complete,
                    failed,
                    seconds: drill.elapsed(),
                    overheated,
                    jammed,
                },
            );
        } else {
            self.terminal.render(self.readout, &mut self.pixels);
        }
    }
}

pub fn run(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_tag("CompanyProperty"));
    let contract = company_game::Contract::default();
    let mut ui = AppUi {
        terminal: Terminal::default(),
        readout: SuitReadout {
            health: contract.player.health.clamp(0., 100.) as u8,
            salvage: contract.salvage,
            debt: contract.debt,
            soup_cost: contract.soup_cost,
        },
        drill: None,
        controls: Controls::default(),
        scene: SceneRenderer::default(),
        audio: None,
        audio_failed: false,
        foreground: Foreground::default(),
        inspect: None,
        dzek: None,
        traces: Vec::with_capacity(4),
        columns: Vec::new(),
        pixels: vec![[0; 4]; (WIDTH * HEIGHT).max(hud::WIDTH * hud::HEIGHT)],
    };
    let mut window: Option<NativeWindow> = None;
    let mut running = true;
    let mut focused = false;
    let mut resumed = false;
    let mut redraw = false;
    let mut clock = Instant::now();
    let mut next_frame = clock;
    let mut accumulated = Duration::ZERO;
    while running {
        let active = resumed
            && focused
            && ui.is_live_drill()
            && window.as_ref().is_some_and(|w| w.width() > w.height());
        app.poll_events(
            active.then_some(Duration::from_millis(8)),
            |event| match event {
                PollEvent::Main(MainEvent::InitWindow { .. }) => {
                    window = app.native_window();
                    if let Some(w) = &window {
                        if let Err(e) =
                            w.set_buffers_geometry(0, 0, Some(HardwareBufferFormat::R8G8B8A8_UNORM))
                        {
                            log::warn!("Could not request RGBA window: {e}");
                        }
                    }
                    redraw = true;
                }
                PollEvent::Main(MainEvent::TerminateWindow { .. }) => {
                    ui.cancel();
                    window = None;
                }
                PollEvent::Main(MainEvent::RedrawNeeded { .. }) => {
                    if let Some(w) = &window {
                        paint(&app, w, &mut ui);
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
            },
        );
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
                let live_before = ui.is_live_drill();
                let landscape = window.as_ref().is_some_and(|w| w.width() > w.height());
                let status = ui.route(event, view, landscape);
                if matches!(status, InputStatus::Handled)
                    && (!active || live_before != ui.is_live_drill())
                {
                    redraw = true;
                }
                status
            }) {}
        }
        let now = Instant::now();
        let active_now = resumed
            && focused
            && ui.is_live_drill()
            && window.as_ref().is_some_and(|w| w.width() > w.height());
        if active && active_now {
            accumulated = (accumulated + now.duration_since(clock)).min(TICK * 4);
            while accumulated >= TICK {
                ui.step();
                accumulated -= TICK;
            }
        } else {
            accumulated = Duration::ZERO;
            if !active_now {
                next_frame = now;
                ui.audio = None;
                ui.audio_failed = false;
            }
        }
        clock = now;
        if redraw || (active_now && now >= next_frame) {
            if let Some(w) = &window {
                paint(&app, w, &mut ui);
            }
            redraw = false;
            next_frame = now + FRAME;
        }
    }
}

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

fn paint(app: &AndroidApp, window: &NativeWindow, ui: &mut AppUi) {
    ui.frame(window.width() > window.height());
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
        for (pixel, sx) in line.chunks_exact_mut(4).zip(xs.iter()) {
            let color = source_y
                .zip(*sx)
                .map_or(outside, |(y, x)| ui.pixels[y * size.0 + x]);
            for (dest, channel) in pixel.iter_mut().zip(color) {
                dest.write(channel);
            }
        }
    }
}
