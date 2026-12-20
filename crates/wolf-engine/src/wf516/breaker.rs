// SPDX-License-Identifier: GPL-3.0-or-later
//! VK8 «Волнолом» — dock salvage gun. Shared glove anchors and material
//! selectors, independent silhouette, moving breech, magazine and ghost ring.
use super::*;
pub(crate) const MUZZLE: [f32; 3] = local(1430., 277., 0.);
const OXIDE: Ink = [176, 63, 26];
const HAZARD: Ink = [254, 141, 32];
const ICE: Ink = [80, 244, 218];

pub(crate) fn build() -> Result<ViewmodelMesh, ViewmodelError> {
    let mut m = Model {
        faces: Vec::with_capacity(3200),
        part: MeshPart::Receiver,
    };
    // Skeletal yoke, shock pad and a low cheek rest.
    m.profile(
        [[130., 254.], [481., 242.], [510., 313.], [158., 322.]],
        45.,
        PARK,
    );
    m.profile(
        [[125., 245.], [171., 242.], [199., 441.], [151., 450.]],
        54.,
        RUBBER,
    );
    m.profile(
        [[183., 398.], [378., 307.], [440., 306.], [180., 438.]],
        28.,
        GUN,
    );
    m.block([206., 236., 411., 261.], 52., BLACK);
    m.block([411., 235., 458., 319.], 55., OXIDE);
    // Chamfered heavy breech and the sliding upper plate.
    let section = |x, w: f32| {
        [
            (-w, 237.),
            (-w + 21., 208.),
            (w - 21., 208.),
            (w, 237.),
            (w, 332.),
            (w - 14., 350.),
            (-w + 14., 350.),
            (-w, 332.),
        ]
        .map(|(z, y)| local(x, y, z))
    };
    m.loft(section(458., 66.), section(921., 72.), GUN);
    m.loft(section(474., 70.), section(509., 70.), OXIDE);
    m.block([526., 200., 914., 226.], 42., PARK);
    m.block([609., 239., 899., 306.], 73., BLACK);
    m.part = MeshPart::Bolt;
    m.block([660., 247., 890., 297.], 75., EDGE);
    m.block([677., 256., 712., 286.], 91., PARK);
    for i in 0..6 {
        let x = 740. + i as f32 * 20.;
        m.line([x, 256., x + 10., 287.], 6., 76., PARK);
    }
    m.part = MeshPart::Receiver;
    for i in 0..3 {
        let x = 533. + i as f32 * 21.;
        m.line([x, 255., x + 20., 299.], 10., 73., HAZARD);
    }
    // Insulated grip and trigger guard.
    m.profile(
        [[545., 337.], [644., 344.], [556., 561.], [450., 550.]],
        37.,
        RUBBER,
    );
    for j in 0..7 {
        let y = j as f32 * 20.;
        m.line(
            [533. - y * 0.41, 389. + y, 609. - y * 0.41, 401. + y],
            8.,
            38.,
            GUN,
        );
    }
    m.block([601., 406., 726., 416.], 17., PARK);
    m.profile(
        [[658., 347.], [679., 347.], [653., 393.], [645., 389.]],
        9.,
        GUN,
    );
    m.block([709., 338., 897., 389.], 61., PARK);
    m.part = MeshPart::Magazine;
    m.profile(
        [[724., 378.], [881., 378.], [911., 613.], [745., 624.]],
        48.,
        RUBBER,
    );
    for j in 0..5 {
        let y = j as f32 * 39.;
        m.block(
            [728. + y * 0.1, 401. + y, 888. + y * 0.1, 412. + y],
            52.,
            GUN,
        );
    }
    m.block([736., 595., 923., 626.], 54., OXIDE);
    m.part = MeshPart::Receiver;
    // Vented orange shroud, stepped blast collar and ribbed front grip.
    m.barrel(889., 1430., 41., PARK);
    for (a, b, r, c) in [
        (921., 968., 67., BLACK),
        (966., 1242., 58., OXIDE),
        (1242., 1274., 64., GUN),
        (1310., 1419., 53., RUBBER),
        (1330., 1340., 55., HAZARD),
        (1381., 1390., 55., EDGE),
        (1429., 1430., 32., BLACK),
    ] {
        m.barrel(a, b, r, c);
    }
    for j in 0..8 {
        let x = 976. + j as f32 * 33.;
        m.vent(x, 272., 24., 59.);
        m.top_mark(
            [[x, -13.], [x + 16., -13.], [x + 16., 13.], [x, 13.]],
            218.,
            BLACK,
        );
    }
    m.block([930., 319., 1225., 354.], 47., PARK);
    m.profile(
        [[1065., 349.], [1169., 349.], [1155., 511.], [1076., 511.]],
        37.,
        RUBBER,
    );
    for i in 0..8 {
        let y = 362. + 18. * i as f32;
        m.block([1068., y, 1164., y + 8.], 40., GUN);
    }
    // A wide annular rear sight, two luminous index marks and a front bead.
    m.block([620., 183., 705., 209.], 48., BLACK);
    m.block([618., 183., 623., 199.], 42., OXIDE);
    for i in 0..12 {
        let ring = |x| {
            [(i, 54.), (i + 1, 54.), (i + 1, 43.), (i, 43.)].map(|(k, r)| {
                let (s, c) = (k as f32 * std::f32::consts::TAU / 12.).sin_cos();
                local(x, 149. + s * r, c * r)
            })
        };
        m.loft(
            ring(635.),
            ring(677.),
            if i == 2 || i == 3 { OXIDE } else { PARK },
        );
        m.loft(
            ring(634.),
            ring(635.),
            if [0, 5, 11, 6].contains(&i) { ICE } else { GUN },
        );
    }
    m.block([1244., 182., 1270., 235.], 12., BLACK);
    m.block([1243., 174., 1261., 184.], 7., HAZARD);
    for side in [-1., 1.] {
        let notch = |z: f32| {
            [[1219., 219.], [1252., 155.], [1262., 155.], [1283., 229.]]
                .map(|[x, y]| local(x, y, side * z))
        };
        m.loft(notch(34.), notch(42.), PARK);
    }
    // Clip the reticle to the actual twelve-sided aperture, including
    // when shouldering the weapon from the hip.
    let rim = |i: usize| {
        let (s, c) = (i as f32 * std::f32::consts::TAU / 12.).sin_cos();
        local(660., 149. + s * 43., c * 43.)
    };
    for i in 0..12 {
        m.faces.push(MeshTriangle {
            points: [local(660., 149., 0.), rim(i), rim(i + 1)],
            base_color: [0.; 3],
            uv: Some([[20., 0.]; 3]),
            part: MeshPart::Receiver,
        });
    }
    // Rear-facing cap with the two exposed screws, three claw cuts and
    // a ribbed top rail. These remain visible behind the sight at hip level.
    m.block([615., 184., 618., 198.], 29., BLACK);
    for side in [-1., 1.] {
        let disc = |x, r: f32| {
            std::array::from_fn::<_, 8, _>(|i| {
                let (s, c) = (i as f32 * std::f32::consts::TAU / 8.).sin_cos();
                local(x, 191. + s * r, side * 36. + c * r)
            })
        };
        m.loft(disc(613., 6.), disc(619., 6.), GUN);
        m.loft(disc(612., 3.), disc(613., 3.), BLACK);
        let wing = |z: f32| {
            [[615., 197.], [628., 165.], [677., 165.], [700., 197.]]
                .map(|[x, y]| local(x, y, side * z))
        };
        m.loft(wing(48.), wing(56.), PARK);
        m.line([631., 171., 669., 171.], 4., 57., HAZARD);
    }
    for offset in [-14., 0., 14.] {
        let stripe = |x| {
            [
                [offset + 6., 185.],
                [offset + 10., 185.],
                [offset - 5., 197.],
                [offset - 10., 197.],
            ]
            .map(|[z, y]| local(x, y, z))
        };
        m.loft(stripe(614.), stripe(616.), FIRE);
    }
    for i in 0..5 {
        let x = 521. + i as f32 * 18.;
        m.block([x, 193., x + 12., 201.], 40., GUN);
        m.block([x, 191., x + 2., 195.], 39., EDGE);
    }
    for i in 0..3 {
        let x = 386. + i as f32 * 25.;
        m.block([x, 224., x + 12., 250.], 57., PARK);
        m.block([x, 222., x + 3., 226.], 56., GUN);
    }
    m.block([452., 232., 458., 253.], 40., BLACK);
    m.block([450., 237., 455., 247.], 25., GUN);
    for j in -2..=2 {
        let groove = |z| {
            [[448., 239.], [450., 239.], [450., 245.], [448., 245.]].map(|[x, y]| local(x, y, z))
        };
        m.loft(
            groove(j as f32 * 9. - 2.),
            groove(j as f32 * 9. + 2.),
            RUBBER,
        );
    }
    finish(m, MUZZLE)
}
