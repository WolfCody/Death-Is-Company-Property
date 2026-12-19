// SPDX-License-Identifier: GPL-3.0-or-later
use android_activity::{
    input::{InputEvent, KeyAction, Keycode, MotionAction},
    ndk::{hardware_buffer_format::HardwareBufferFormat, native_window::NativeWindow},
    AndroidApp, InputStatus, MainEvent, PollEvent,
};
use company_ui::{Screen, SuitReadout, Terminal, Viewport, HEIGHT, WIDTH};

pub fn run(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_tag("CompanyProperty"));
    let contract = company_game::Contract::default();
    // A suit check is safe at the terminal; a playable shift will own its
    // simulation clock once the 3D scene and gameplay input are connected.
    let readout = SuitReadout {
        health: contract.player.health.clamp(0.0, 100.0) as u8,
        salvage: contract.salvage,
        debt: contract.debt,
        soup_cost: contract.soup_cost,
    };
    let mut state = Terminal::default();
    let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
    let mut window: Option<NativeWindow> = None;
    let mut running = true;
    let mut redraw = false;
    while running {
        app.poll_events(None, |event| match event {
            PollEvent::Main(MainEvent::InitWindow { .. }) => {
                window = app.native_window();
                if let Some(w) = &window {
                    if let Err(error) =
                        w.set_buffers_geometry(0, 0, Some(HardwareBufferFormat::R8G8B8A8_UNORM))
                    {
                        log::warn!("Could not request RGBA window: {error}");
                    }
                }
                redraw = true;
            }
            PollEvent::Main(MainEvent::TerminateWindow { .. }) => {
                state.cancel();
                window = None;
            }
            PollEvent::Main(MainEvent::RedrawNeeded { .. }) => {
                if let Some(w) = &window {
                    paint(&app, w, &state, readout, &mut pixels);
                    redraw = false;
                }
            }
            PollEvent::Main(
                MainEvent::WindowResized { .. }
                | MainEvent::ContentRectChanged { .. }
                | MainEvent::ConfigChanged { .. }
                | MainEvent::LostFocus
                | MainEvent::Pause,
            ) => {
                state.cancel();
                redraw = true;
            }
            PollEvent::Main(MainEvent::GainedFocus | MainEvent::Resume { .. }) => redraw = true,
            PollEvent::Main(MainEvent::Destroy) => running = false,
            _ => {}
        });
        if !running {
            break;
        }
        let viewport = window
            .as_ref()
            .and_then(|w| fit(&app, w.width().max(0) as usize, w.height().max(0) as usize));
        if let Ok(mut input) = app.input_events_iter() {
            while input.next(|event| {
                match event {
                    InputEvent::MotionEvent(motion) => match motion.action() {
                        MotionAction::Cancel => {
                            redraw |= state.cancel();
                        }
                        MotionAction::Down
                        | MotionAction::Up
                        | MotionAction::PointerDown
                        | MotionAction::PointerUp => {
                            let idx = motion.pointer_index();
                            if idx < motion.pointer_count() {
                                let pointer = motion.pointer_at_index(idx);
                                let logical =
                                    viewport.and_then(|v| v.logical(pointer.x(), pointer.y()));
                                let changed = match motion.action() {
                                    MotionAction::Down | MotionAction::PointerDown => {
                                        state.touch_down(pointer.pointer_id(), logical)
                                    }
                                    _ => state.touch_up(pointer.pointer_id(), logical),
                                };
                                redraw |= changed;
                            }
                        }
                        _ => {}
                    },
                    InputEvent::KeyEvent(key) if key.key_code() == Keycode::Back => {
                        if state.screen() == Screen::Terminal {
                            return InputStatus::Unhandled;
                        }
                        if key.action() == KeyAction::Up {
                            redraw |= state.back();
                        }
                    }
                    _ => return InputStatus::Unhandled,
                }
                InputStatus::Handled
            }) {}
        }
        if redraw {
            if let Some(w) = &window {
                paint(&app, w, &state, readout, &mut pixels);
            }
            redraw = false;
        }
    }
}

fn fit(app: &AndroidApp, width: usize, height: usize) -> Option<Viewport> {
    let area = app.content_rect();
    let left = (area.left.max(0) as usize).min(width);
    let top = (area.top.max(0) as usize).min(height);
    let right = (area.right.max(0) as usize).min(width);
    let bottom = (area.bottom.max(0) as usize).min(height);
    if right > left && bottom > top {
        Viewport::fit(left, top, right - left, bottom - top)
    } else {
        // Before the first content-rect event, keep away from screen edges.
        let x = width / 16;
        let y = height / 12;
        Viewport::fit(x, y, width - 2 * x, height - 2 * y)
    }
}

fn paint(
    app: &AndroidApp,
    window: &NativeWindow,
    state: &Terminal,
    readout: SuitReadout,
    pixels: &mut [[u8; 4]],
) {
    state.render(readout, pixels);
    let Ok(mut buffer) = window.lock(None) else {
        return;
    };
    if !matches!(
        buffer.format(),
        HardwareBufferFormat::R8G8B8A8_UNORM | HardwareBufferFormat::R8G8B8X8_UNORM
    ) {
        return;
    }
    let viewport = fit(app, buffer.width(), buffer.height());
    let Some(lines) = buffer.lines() else {
        return;
    };
    let outside = [7, 10, 12, 255];
    for (y, line) in lines.enumerate() {
        for (x, pixel) in line.chunks_exact_mut(4).enumerate() {
            let color = viewport
                .and_then(|v| v.logical(x as f32 + 0.5, y as f32 + 0.5))
                .map_or(outside, |(x, y)| pixels[y * WIDTH + x]);
            for (dest, channel) in pixel.iter_mut().zip(color) {
                dest.write(channel);
            }
        }
    }
}
