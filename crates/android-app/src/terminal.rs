// SPDX-License-Identifier: GPL-3.0-or-later
#[cfg(target_os = "android")]
use android_activity::{
    input::{InputEvent, KeyAction, Keycode, MotionAction},
    ndk::{hardware_buffer_format::HardwareBufferFormat, native_window::NativeWindow},
    AndroidApp, InputStatus, MainEvent, PollEvent,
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

const TICK: Duration = Duration::from_nanos(16_666_667);

struct AppUi {
    terminal: Terminal,
    readout: SuitReadout,
    controls: Controls,
    drill: Option<Drill>,
    scene: SceneRenderer,
    foreground: Foreground,
    inspect: Option<Inspector>,
    dzek: Option<Result<DzekPreview, PreviewError>>,
    traces: Vec<Trace>,
    pixels: Vec<[u8; 4]>,
    #[cfg(target_os = "android")]
    columns: Vec<Option<usize>>,
    #[cfg(all(target_os = "android", feature = "device-smoke"))]
    smoke_view: Option<(Screen, Viewport)>,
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

    fn pointer_move(&mut self, id: i32, [x, y]: [f32; 2], viewport: Option<Viewport>) {
        if !self.is_drill() {
            return;
        }
        if let Some(v) = viewport {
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
        if self.is_drill() {
            let point = viewport.map_or([f32::NAN; 2], |v| v.local_xy(x, y));
            if let Some(inspect) = &mut self.inspect {
                if down {
                    inspect.down(id, point);
                } else if inspect.up(id, point) {
                    self.back();
                }
            } else {
                if down {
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
            let point = viewport.and_then(|v| v.logical(x, y));
            if down {
                self.terminal.touch_down(id, point);
            } else {
                self.terminal.touch_up(id, point);
                if self.is_drill() {
                    self.drill = Some(Drill::default());
                }
            }
        }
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
                MotionAction::Move if self.is_drill() => {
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

    fn step(&mut self) -> DrillAudio {
        if !self.is_live_drill() {
            return DrillAudio::default();
        }
        let input = self.controls.take_input();
        let sensitivity = self.terminal.settings().look.multiplier();
        if let Some(drill) = &mut self.drill {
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
            self.controls
                .sync_medical(&drill.medical_telemetry(), input.treatment > 0);
            let (_, complete, failed) = drill.status();
            if complete || failed {
                self.controls.close_med();
            }
            drill.take_audio()
        } else {
            DrillAudio::default()
        }
    }

    fn live_frame(&mut self, width: usize, height: usize) {
        let Some(drill) = &self.drill else {
            return;
        };
        let view = drill.view();
        let camera = Camera {
            x: view.x,
            y: view.y,
            z: view.z,
            yaw: view.yaw,
            pitch: view.pitch,
            roll: view.roll,
        };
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
        self.foreground.render(
            &mut self.pixels,
            width,
            height,
            Pose {
                reload: drill.reload_progress(),
                bolt: drill.bolt_progress(),
                roll: view.roll,
                motion: drill.weapon_motion(),
                sight: drill.sight(),
            },
        );
        if self.terminal.settings().bodycam {
            self.scene
                .bodycam(&mut self.pixels, width, height, drill.elapsed());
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
        if self.drill.is_some() {
            if !landscape {
                hud::rotate_notice(&mut self.pixels);
                return;
            }
            self.live_frame(hud::WIDTH, hud::HEIGHT);
            let drill = self.drill.as_ref().expect("checked before live frame");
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
                    kills: drill.kills(),
                    nearest: drill.nearest_hostile(),
                    sight: drill.sight(),
                    complete,
                    failed,
                    seconds: drill.elapsed(),
                    overheated,
                    jammed,
                    care_interrupted: drill.care_interrupted(),
                },
            );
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
            readout: SuitReadout {
                health: contract.player.health.clamp(0., 100.) as u8,
                salvage: contract.salvage,
                debt: contract.debt,
                soup_cost: contract.soup_cost,
            },
            drill: None,
            controls: Controls::default(),
            scene: SceneRenderer::default(),
            foreground: Foreground::default(),
            inspect: None,
            dzek: None,
            traces: Vec::with_capacity(4),
            #[cfg(target_os = "android")]
            columns: Vec::new(),
            #[cfg(all(target_os = "android", feature = "device-smoke"))]
            smoke_view: None,
            pixels: vec![[0; 4]; (WIDTH * HEIGHT).max(hud::WIDTH * hud::HEIGHT)],
        }
    }
}

#[cfg(target_os = "android")]
pub fn run(app: AndroidApp) {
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
    }
    let mut audio: Option<Mixer> = None;
    let mut audio_failed = false;
    let mut photo_job: Option<std::sync::mpsc::Receiver<Result<String, String>>> = None;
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
            (active || photo_job.is_some()).then_some(Duration::from_millis(8)),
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
                #[cfg(feature = "device-smoke")]
                let before = ui.controls.presentation_flags();
                let before_settings = ui.terminal.settings();
                let status = ui.route(event, view, landscape);
                let settings = ui.terminal.settings();
                if settings != before_settings {
                    if let Some(dir) = &preferences_dir {
                        if let Err(error) = crate::preferences::store(dir, settings) {
                            log::warn!("Company could not save preferences: {error}");
                        }
                    }
                    if !settings.sfx {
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
                    && (!active || live_before != ui.is_live_drill())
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
            && ui.is_live_drill()
            && window.as_ref().is_some_and(|w| w.width() > w.height());
        if active && active_now {
            accumulated = (accumulated + now.duration_since(clock)).min(TICK * 4);
            while accumulated >= TICK {
                let events = ui.step();
                #[cfg(feature = "device-smoke")]
                {
                    if events.shot {
                        log::warn!("COMPANY_SMOKE shot");
                    }
                    if events.reload & 1 != 0 {
                        log::warn!("COMPANY_SMOKE reload");
                    }
                }
                if ui.terminal.settings().sfx && !events.is_empty() && !audio_failed {
                    if audio.is_none() {
                        match Mixer::new() {
                            Ok(mixer) => audio = Some(mixer),
                            Err(error) => {
                                log::warn!("GuNTest audio unavailable: {error}");
                                audio_failed = true;
                            }
                        }
                    }
                    if let Some(mixer) = &mut audio {
                        mixer.emit(events.shot, events.reload, events.footsteps);
                        if let Some(shot) = events.hostile {
                            mixer.emit_hostile(shot.distance, shot.pan, shot.voice);
                        }
                    }
                }
                accumulated -= TICK;
            }
        } else {
            accumulated = Duration::ZERO;
            if !active_now {
                next_frame = now;
                audio = None;
                audio_failed = false;
            }
        }
        clock = now;
        if redraw || (active_now && now >= next_frame) {
            if let Some(w) = &window {
                paint(&app, w, &mut ui);
            }
            redraw = false;
            next_frame =
                now + Duration::from_secs_f64(1. / f64::from(ui.terminal.settings().fps.as_hz()));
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
    if let Some(v) = viewport {
        let screen = ui.terminal.screen();
        if ui.smoke_view != Some((screen, v)) {
            ui.smoke_view = Some((screen, v));
            log::warn!(
                "COMPANY_SMOKE viewport {:.4} {:.4} {:.6} {:?}",
                v.left,
                v.top,
                v.scale,
                screen
            );
        }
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

#[cfg(test)]
mod tests {
    use super::*;

    const SAFE: [usize; 4] = [89, 15, 1950, 879];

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

    fn enter(ui: &mut AppUi) {
        tap(ui, 169., 200.);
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
        for _ in 0..ticks {
            ui.step();
        }
        edge(ui, 1, [61. + dx, 162. + dy], false);
        for _ in 0..12 {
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
        for _ in 0..145 {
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
    fn live_round_wound_and_bandage_through_the_touch_hud() {
        let mut ui = AppUi::new();
        enter(&mut ui);
        // Round the spawn lane's corner into the original GuNTest map.
        walk(&mut ui, 0., -27., 94);
        walk(&mut ui, -27., 0., 36);
        walk(&mut ui, 0., -26., 85);
        let mut heard = false;
        for _ in 0..540 {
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
        for _ in 0..140 {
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
        walk(&mut ui, 0., 27., 55);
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
        for _ in 0..160 {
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
        tap(&mut ui, 374., 117.);
        for _ in 0..15 {
            ui.step();
        }
        assert_eq!(ui.drill.as_ref().unwrap().sight(), 1.);
        assert_eq!(ui.drill.as_ref().unwrap().view().yaw, aim);
        ui.frame(true);
        let ads_frame = ui.pixels.clone();
        tap(&mut ui, 435., 32.);
        assert!(ui.step().shot);
        tap(&mut ui, 387., 22.);
        for _ in 0..10 {
            ui.step();
        }
        assert_eq!(ui.drill.as_ref().unwrap().sight(), 0.);
        ui.frame(true);
        assert!(ads_frame != ui.pixels);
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
    fn one_tap_drill_from_home_and_settings_apply_without_losing_contract() {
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
        assert_eq!(ui_settings.fps.as_hz(), 60);
        ui.back();
        tap(&mut ui, 105., 150.);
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
        for _ in 0..30 {
            ui.step();
        }
        let left = ui.drill.as_ref().unwrap().view();
        assert!(left.x < origin.x && left.roll < -0.1);
        edge(&mut ui, 1, [105., 32.], false);
        edge(&mut ui, 2, [145., 32.], true);
        edge(&mut ui, 3, [61., 162.], true);
        move_touch(&mut ui, 3, [61., 140.]);
        for _ in 0..40 {
            ui.step();
        }
        let right = ui.drill.as_ref().unwrap().view();
        assert!(right.x > origin.x && right.y > origin.y && right.roll > 0.09);
        edge(&mut ui, 2, [145., 32.], false);
        edge(&mut ui, 3, [61., 140.], false);
        for _ in 0..52 {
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
        for _ in 0..25 {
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
}
