//! The settings, in `save` in the folder `platform::data_dir` gives.
//!
//! The file is `key=value` lines, so it's readable and later versions can add keys. Lines
//! it doesn't know, or can't read, are skipped. Writes are atomic: the new contents go to
//! `save.tmp` beside it, are flushed to disk, and then renamed over the old file, so a crash
//! or a full disk mid-write leaves the old save, never half of one.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::core::{Difficulty, Spec};
use crate::platform;

const FILE: &str = "save";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Save {
    /// All sound off.
    pub muted: bool,
    pub music: bool,
    /// No easing, waves or shake.
    pub reduced_motion: bool,
    /// Buzz on marking and on thin ice (touch screens).
    pub vibrate: bool,
    /// Question marks as a third mark after a sprig.
    pub questions: bool,
    /// A line showing how far the best game was at the same time.
    pub race: bool,
    /// Numbers in colours that colour-blind eyes can tell apart.
    pub safe_colours: bool,
    /// Numbers that fill their cells.
    pub large_numbers: bool,
    /// The switch, Show me and the pause button on the other side.
    pub left_handed: bool,
    /// The board last played, which Enter starts.
    pub difficulty: Difficulty,
    /// The player's own board.
    pub custom: Spec,
}

impl Save {
    /// A first run: sound on, no question marks, and motion as the platform suggests.
    pub fn new(reduced_motion: bool) -> Self {
        Self {
            muted: false,
            music: true,
            reduced_motion,
            vibrate: true,
            questions: false,
            race: false,
            safe_colours: false,
            large_numbers: false,
            left_handed: false,
            difficulty: Difficulty::Beginner,
            custom: Spec::custom(12, 12, 24),
        }
    }

    /// Reads a save file's text over the defaults.
    pub fn parse(text: &str, defaults: Save) -> Save {
        let mut s = defaults;
        let flag = |v: &str| match v {
            "1" | "true" => Some(true),
            "0" | "false" => Some(false),
            _ => None,
        };
        let (mut w, mut h, mut m) = (s.custom.width, s.custom.height, s.custom.mines);
        for line in text.lines() {
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let value = value.trim();
            match key.trim() {
                "muted" => s.muted = flag(value).unwrap_or(s.muted),
                "music" => s.music = flag(value).unwrap_or(s.music),
                "reduced_motion" => s.reduced_motion = flag(value).unwrap_or(s.reduced_motion),
                "vibrate" => s.vibrate = flag(value).unwrap_or(s.vibrate),
                "questions" => s.questions = flag(value).unwrap_or(s.questions),
                "race" => s.race = flag(value).unwrap_or(s.race),
                "safe_colours" => s.safe_colours = flag(value).unwrap_or(s.safe_colours),
                "large_numbers" => s.large_numbers = flag(value).unwrap_or(s.large_numbers),
                "left_handed" => s.left_handed = flag(value).unwrap_or(s.left_handed),
                "difficulty" => s.difficulty = Difficulty::from_key(value).unwrap_or(s.difficulty),
                "custom_width" => w = value.parse().unwrap_or(w),
                "custom_height" => h = value.parse().unwrap_or(h),
                "custom_mines" => m = value.parse().unwrap_or(m),
                _ => {}
            }
        }
        // Whatever the file says, the board is one the game can make.
        s.custom = Spec::custom(w, h, m);
        s
    }

    pub fn format(&self) -> String {
        let b = |v: bool| u8::from(v);
        format!(
            "muted={}\nmusic={}\nreduced_motion={}\nvibrate={}\nquestions={}\nrace={}\nsafe_colours={}\n\
             large_numbers={}\nleft_handed={}\ndifficulty={}\n\
             custom_width={}\ncustom_height={}\ncustom_mines={}\n",
            b(self.muted),
            b(self.music),
            b(self.reduced_motion),
            b(self.vibrate),
            b(self.questions),
            b(self.race),
            b(self.safe_colours),
            b(self.large_numbers),
            b(self.left_handed),
            self.difficulty.key(),
            self.custom.width,
            self.custom.height,
            self.custom.mines,
        )
    }

    /// The saved state, or `defaults` where there is none.
    pub fn load(defaults: Save) -> Save {
        path()
            .and_then(|p| fs::read_to_string(p).ok())
            .map_or(defaults, |text| Save::parse(&text, defaults))
    }

    /// Writes the save. Failing is not fatal to the game; the caller may ignore the error.
    pub fn store(&self) -> io::Result<()> {
        let p = path().ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no data folder"))?;
        write_atomic(&p, self.format().as_bytes())
    }
}

fn path() -> Option<PathBuf> {
    platform::data_dir().map(|dir| dir.join(FILE))
}

/// Replaces `path` with `contents` all at once, creating its folder if needed.
pub fn write_atomic(path: &Path, contents: &[u8]) -> io::Result<()> {
    let dir = path.parent().unwrap_or(Path::new("."));
    fs::create_dir_all(dir)?;
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".tmp");
    let tmp = dir.join(name);
    {
        let mut f = File::create(&tmp)?;
        f.write_all(contents)?;
        f.sync_all()?;
    }
    if let Err(e) = fs::rename(&tmp, path) {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    // Make the rename itself durable where the platform allows opening a folder.
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("firn-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn round_trips() {
        let s = Save {
            muted: true,
            music: false,
            reduced_motion: true,
            vibrate: false,
            questions: true,
            race: true,
            safe_colours: true,
            large_numbers: true,
            left_handed: true,
            difficulty: Difficulty::Expert,
            custom: Spec::custom(20, 14, 50),
        };
        assert_eq!(Save::parse(&s.format(), Save::new(false)), s);
        let d = Save::new(true);
        assert_eq!(Save::parse(&d.format(), Save::new(false)), d);
    }

    #[test]
    fn missing_bad_and_unknown_lines_keep_the_defaults() {
        let d = Save::new(true);
        assert_eq!(Save::parse("", d), d);
        let s = Save::parse(
            "muted=maybe\nvolume=11\nnonsense\n music = 0 \ndifficulty=impossible\ncustom_width=x\n",
            d,
        );
        assert_eq!(s, Save { music: false, ..d });
    }

    #[test]
    fn a_custom_board_that_cant_be_made_is_brought_within_bounds() {
        let s = Save::parse(
            "custom_width=900\ncustom_height=2\ncustom_mines=5000\n",
            Save::new(false),
        );
        assert_eq!(s.custom, Spec::custom(900, 2, 5000));
        assert!(s.custom.width <= 40 && s.custom.height >= 6);
        assert!(s.custom.mines <= Spec::max_mines(s.custom.width, s.custom.height));
    }

    #[test]
    fn writes_replace_the_file_and_leave_no_temp() {
        let dir = scratch("atomic");
        let p = dir.join("nested").join("save");
        write_atomic(&p, b"music=1\n").unwrap();
        write_atomic(&p, b"music=0\n").unwrap();
        assert_eq!(fs::read_to_string(&p).unwrap(), "music=0\n");
        let names: Vec<_> = fs::read_dir(p.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, ["save"]);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_failed_write_leaves_the_old_file() {
        let dir = scratch("fail");
        let p = dir.join("save");
        write_atomic(&p, b"music=1\n").unwrap();
        // A folder where the temp file would go makes the write fail before the rename.
        fs::create_dir(dir.join("save.tmp")).unwrap();
        assert!(write_atomic(&p, b"music=0\n").is_err());
        assert_eq!(fs::read_to_string(&p).unwrap(), "music=1\n");
        fs::remove_dir_all(dir).unwrap();
    }
}
