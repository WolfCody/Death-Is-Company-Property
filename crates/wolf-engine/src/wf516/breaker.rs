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
    let glass =
        [(-39., 110.), (39., 110.), (39., 188.), (-39., 188.)].map(|(z, y)| local(660., y, z));
    for idx in [[0, 1, 2], [0, 2, 3]] {
        m.faces.push(MeshTriangle {
            points: idx.map(|i| glass[i]),
            base_color: [0.; 3],
            uv: Some([[20., 0.]; 3]),
            part: MeshPart::Receiver,
        });
    }
    finish(m, MUZZLE)
}
