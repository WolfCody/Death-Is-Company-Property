// SPDX-License-Identifier: GPL-3.0-or-later
use company_ui::{Screen, SuitReadout, Terminal, Viewport, HEIGHT, WIDTH};

#[test]
fn touch_flow_ignores_other_fingers_and_canceled_releases() {
    let mut ui = Terminal::default();
    assert!(!ui.touch_down(5, Some((30, 128))));
    assert!(ui.touch_down(5, Some((30, 200))));
    assert!(!ui.touch_down(8, Some((40, 200))));
    assert!(!ui.touch_up(8, Some((30, 200))));
    assert!(ui.touch_up(5, None));
    assert_eq!(ui.screen(), Screen::Terminal);
    assert!(ui.touch_down(1, Some((30, 150))));
    assert!(ui.touch_up(1, Some((30, 150))));
    assert_eq!(ui.screen(), Screen::Dock);
    let mut ship = company_ui::ship::Ship::default();
    ship.sync(ui.screen());
    ship.down(&ui, 1, [400., 138.]);
    ship.up(&mut ui, 1, [400., 138.]);
    assert_eq!(ui.screen(), Screen::Bridge(company_ui::Deck::Home));
    for point in [Some((55, 155)), Some((282, 212)), Some((282, 212))] {
        assert!(ui.touch_down(1, point));
        assert!(ui.touch_up(1, point));
    }
    assert_eq!(ui.screen(), Screen::Drill);
    assert!(ui.campaign);
    assert!(ui.back());
    assert_eq!(ui.screen(), Screen::Terminal);
    // Both creator links only activate on a matching release.
    assert!(ui.touch_down(1, Some((30, 200))));
    assert!(ui.touch_up(1, Some((30, 200))));
    assert_eq!(ui.take_link(), Some(company_ui::ExternalLink::Github));
    assert!(ui.touch_down(1, Some((250, 200))));
    assert!(ui.touch_up(1, Some((250, 200))));
    assert_eq!(ui.take_link(), Some(company_ui::ExternalLink::Youtube));
    assert!(!ui.back());
}

#[test]
fn safe_viewport_maps_touch_in_landscape_and_portrait() {
    for (left, top, width, height) in [(60, 24, 900, 404), (0, 40, 360, 740)] {
        let fit = Viewport::fit(left, top, width, height).unwrap();
        let map = |x, y| fit.logical(fit.left + x * fit.scale, fit.top + y * fit.scale);
        assert_eq!(map(25.5, 200.5), Some((25, 200)));
        assert_eq!(map(-1.0, 5.0), None);
        assert_eq!(map(361.0, 5.0), None);
        assert_eq!(map(5.0, -1.0), None);
    }
    assert!(Viewport::fit(0, 0, 0, 1).is_none());
}

#[test]
fn health_bar_reflects_the_readout_and_bounds() {
    let mut ui = Terminal::default();
    for point in [Some((285, 150)), Some((285, 200)), Some((150, 200))] {
        assert!(ui.touch_down(1, point));
        assert!(ui.touch_up(1, point));
    }
    let mut pixels = vec![[0; 4]; WIDTH * HEIGHT];
    let data = SuitReadout {
        health: 23,
        salvage: 17,
        debt: 450,
        soup_cost: 120,
    };
    assert!(!ui.render(data, &mut []));
    assert!(ui.render(data, &mut pixels));
    let bar = &pixels[105 * WIDTH + 16..105 * WIDTH + 344];
    assert_eq!(
        bar.iter().filter(|p| **p == [255, 116, 112, 255]).count(),
        75
    );
    assert_eq!(bar[75], [54, 66, 69, 255]);
    assert!(ui.render(
        SuitReadout {
            health: 255,
            ..data
        },
        &mut pixels
    ));
    assert_eq!(pixels[105 * WIDTH + 343], [121, 218, 207, 255]);
}
