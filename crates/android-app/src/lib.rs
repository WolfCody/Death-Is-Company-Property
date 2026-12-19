//! NativeActivity entry point. Gameplay and simulation remain in Rust crates.
#[cfg(target_os = "android")]
use android_activity::{AndroidApp, MainEvent, PollEvent};
#[cfg(target_os = "android")]
use std::time::Duration;
#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_tag("CompanyProperty"));
    log::info!("Death Is Company Property: Rust runtime booted");
    let mut contract = company_game::Contract::default();
    let mut running = true;
    while running {
        app.poll_events(Some(Duration::from_millis(16)), |event| {
            if let PollEvent::Main(MainEvent::Destroy) = event { running = false; }
        });
        contract.player.tick(1.0 / 60.0);
    }
}
#[cfg(not(target_os = "android"))]
pub fn host_entrypoint() -> &'static str { "Death Is Company Property Rust Android entrypoint" }
