// SPDX-License-Identifier: GPL-3.0-or-later
//! App-private, versioned settings. Never modifies a contract or a save.
use company_ui::{FrameRate, LookSensitivity, Settings};
use std::{fs, io, path::Path};

const FILE: &str = "preferences-v1";
const HEADER: &str = "company-preferences-v2";

pub(crate) fn load(dir: &Path) -> Settings {
    fs::read_to_string(dir.join(FILE)).map_or_else(|_| Settings::default(), |raw| decode(&raw))
}

fn decode(raw: &str) -> Settings {
    let mut lines = raw.lines();
    let mut out = Settings::default();
    let legacy = match lines.next() {
        Some(HEADER) => false,
        Some("company-preferences-v1") => true,
        _ => return out,
    };
    for entry in lines {
        match entry {
            "music=0" => out.music = false,
            "music=1" => out.music = true,
            "four=0" => out.four = false,
            "four=1" => out.four = true,
            "sfx=0" => out.sfx = false,
            "sfx=1" => out.sfx = true,
            "bodycam=0" => out.bodycam = false,
            "bodycam=1" => out.bodycam = true,
            "look=low" => out.look = LookSensitivity::from_percent(50),
            "look=default" => out.look = LookSensitivity::default(),
            "look=high" => out.look = LookSensitivity::from_percent(150),
            "fps=30" if !legacy => out.fps = FrameRate::Fps30,
            "fps=120" => out.fps = FrameRate::Fps120,
            "fps=60" => out.fps = FrameRate::Fps60,
            _ => {
                if let Some(look) = entry
                    .strip_prefix("look=")
                    .and_then(|s| s.parse::<u8>().ok())
                {
                    out.look = LookSensitivity::from_percent(look);
                }
            }
        }
    }
    out
}

pub(crate) fn store(dir: &Path, prefs: Settings) -> io::Result<()> {
    let contents = format!(
        "{HEADER}\nsfx={}\nlook={}\nbodycam={}\nfps={}\nmusic={}\nfour={}\n",
        u8::from(prefs.sfx),
        prefs.look.percent(),
        u8::from(prefs.bodycam),
        prefs.fps.as_hz(),
        u8::from(prefs.music),
        u8::from(prefs.four)
    );
    crate::storage::replace(&dir.join(FILE), &contents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atomic_round_trip_and_default_on_missing_or_invalid_values() {
        let dir = std::env::temp_dir().join(format!("company-settings-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        assert_eq!(load(&dir), Settings::default());
        let changed = Settings {
            sfx: false,
            music: false,
            four: false,
            look: LookSensitivity::from_percent(150),
            bodycam: false,
            fps: FrameRate::Fps60,
        };
        store(&dir, changed).unwrap();
        assert_eq!(load(&dir), changed);
        fs::write(
            dir.join(FILE),
            format!("{HEADER}\nsfx=bogus\nlook=low\nfps=240\nother=99"),
        )
        .unwrap();
        let recovered = load(&dir);
        assert!(recovered.sfx);
        assert_eq!(recovered.look, LookSensitivity::from_percent(50));
        assert_eq!(recovered.fps, FrameRate::Fps120);
        fs::write(dir.join(FILE), "corrupt").unwrap();
        assert_eq!(load(&dir), Settings::default());
        fs::remove_dir_all(dir).unwrap();
    }
}
