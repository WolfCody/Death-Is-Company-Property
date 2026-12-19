// SPDX-License-Identifier: GPL-3.0-or-later
//! App-private, versioned settings. Never modifies a contract or a save.
use company_ui::{FrameRate, LookSensitivity, Settings};
use std::{fs, io, path::Path};

const FILE: &str = "preferences-v1";
const HEADER: &str = "company-preferences-v1";

pub(crate) fn load(dir: &Path) -> Settings {
    fs::read_to_string(dir.join(FILE)).map_or_else(|_| Settings::default(), |raw| decode(&raw))
}

fn decode(raw: &str) -> Settings {
    let mut lines = raw.lines();
    let mut out = Settings::default();
    if lines.next() != Some(HEADER) {
        return out;
    }
    for entry in lines {
        match entry {
            "sfx=0" => out.sfx = false,
            "sfx=1" => out.sfx = true,
            "bodycam=0" => out.bodycam = false,
            "bodycam=1" => out.bodycam = true,
            "look=low" => out.look = LookSensitivity::Low,
            "look=default" => out.look = LookSensitivity::Default,
            "look=high" => out.look = LookSensitivity::High,
            "fps=30" => out.fps = FrameRate::Fps30,
            "fps=60" => out.fps = FrameRate::Fps60,
            _ => {}
        }
    }
    out
}

pub(crate) fn store(dir: &Path, prefs: Settings) -> io::Result<()> {
    use std::io::Write;
    let file = dir.join(FILE);
    let tmp = file.with_extension("tmp");
    let look = match prefs.look {
        LookSensitivity::Low => "low",
        LookSensitivity::Default => "default",
        LookSensitivity::High => "high",
    };
    let write = (|| {
        let mut f = fs::File::create(&tmp)?;
        writeln!(
            f,
            "{HEADER}\nsfx={}\nlook={look}\nbodycam={}\nfps={}",
            u8::from(prefs.sfx),
            u8::from(prefs.bodycam),
            prefs.fps.as_hz()
        )?;
        f.sync_all()?;
        fs::rename(&tmp, &file)
    })();
    if write.is_err() {
        let _ = fs::remove_file(tmp);
    }
    write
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
            look: LookSensitivity::High,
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
        assert_eq!(recovered.look, LookSensitivity::Low);
        assert_eq!(recovered.fps, FrameRate::Fps30);
        fs::write(dir.join(FILE), "corrupt").unwrap();
        assert_eq!(load(&dir), Settings::default());
        fs::remove_dir_all(dir).unwrap();
    }
}
