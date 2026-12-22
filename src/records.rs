//! Records on their way from one app to another, as text on the clipboard.
//!
//! On Android, 0.1.0 was another app, `rust.mines`, and one app can't read another's files. From
//! 0.1.2 that app hands them over when it's asked (`platform::old_records`). Where the phone
//! doesn't let it, 0.1.1 and later can copy them as one text, and this one takes them in here.
//!
//! The text begins with [`HEAD`]. Each file follows a line with its name, as `== progress`, and
//! the last line is `== end` and a checksum of all that came before, so a copy that was cut
//! short or edited is told from a whole one.

/// The first line, with the number of this way of writing it.
const HEAD: &str = "FIRN RECORDS 1";
/// What begins a line that names what follows it.
const MARK: &str = "== ";

/// Whether `text` looks to hold records, whole or not.
#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn are_in(text: &str) -> bool {
    text.lines().any(|l| l.trim() == HEAD)
}

/// The label 0.1.1 gives what it copies. Android tells it to an app without counting that as
/// reading the clipboard, which it would announce.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const LABEL: &str = "Firn records";

/// What's wrong with a text that was to hold records.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// It's something else.
    Other,
    /// Some of it is missing or changed.
    Damaged,
}

/// Where bringing the old app's records over has got to, for the stats page to show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Offer {
    /// There are none to bring, or they were brought before.
    #[default]
    Nothing,
    /// They're on the clipboard.
    Waiting,
    /// They were just brought over: this many games. With none, there was nothing to bring.
    Done(u32),
    Failed,
}

/// 32-bit FNV-1a.
fn checksum(lines: &[&str]) -> u32 {
    let bytes = lines.iter().flat_map(|l| l.bytes().chain(*b"\n"));
    bytes.fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// The files in `text`, each as its name and what's in it.
pub fn unpack(text: &str) -> Result<Vec<(String, String)>, Fault> {
    // Whatever it went through may have changed the ends of its lines, or put words round it.
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let start = lines.iter().position(|&l| l == HEAD).ok_or(Fault::Other)?;
    let lines = &lines[start..];
    let named = |l: &str| l.strip_prefix(MARK).map(str::to_owned);
    let (end, sum) = lines
        .iter()
        .enumerate()
        .find_map(|(i, l)| Some((i, named(l)?.strip_prefix("end ")?.to_owned())))
        .ok_or(Fault::Damaged)?;
    if u32::from_str_radix(&sum, 16) != Ok(checksum(&lines[..end])) {
        return Err(Fault::Damaged);
    }
    let mut files: Vec<(String, String)> = Vec::new();
    for line in &lines[1..end] {
        if let Some(name) = named(line) {
            files.push((name, String::new()));
        } else {
            let (_, file) = files.last_mut().ok_or(Fault::Damaged)?;
            file.push_str(line);
            file.push('\n');
        }
    }
    Ok(files)
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// As 0.1.1 writes it.
    pub fn pack(files: &[(&str, &str)]) -> String {
        let mut out = format!("{HEAD}\n");
        for (name, text) in files {
            out += &format!("{MARK}{name}\n{text}");
        }
        let sum = checksum(&out.lines().collect::<Vec<_>>());
        out + &format!("{MARK}end {sum:08x}\n")
    }

    #[test]
    fn the_text_is_what_the_old_app_writes() {
        // 0.1.1 has this very text in its tests.
        let text = "FIRN RECORDS 1\n== progress\nstreak=2\ntheme=0\n== gallery\n\
                    == end 6ef630d3\n";
        assert_eq!(
            pack(&[("progress", "streak=2\ntheme=0\n"), ("gallery", "")]),
            text
        );
        assert_eq!(unpack(text).map(|f| f.len()), Ok(2));
    }

    #[test]
    fn files_come_out_as_they_went_in() {
        let files = [("progress", "streak=2\ntheme=0\n"), ("gallery", "")];
        let text = pack(&files);
        let want: Vec<_> = files.map(|(n, t)| (n.into(), t.into())).into();
        assert_eq!(unpack(&text), Ok(want.clone()));
        // Other ends of lines, and words round it, are no harm.
        let sent = format!("Here:\r\n{}\r\nbye", text.replace('\n', "\r\n"));
        assert_eq!(unpack(&sent), Ok(want));
    }

    #[test]
    fn a_copy_cut_short_or_changed_is_told_from_a_whole_one() {
        let text = pack(&[("progress", "beginner.wins=5\nstreak=2\n")]);
        let body = text.trim_end();
        for n in HEAD.len()..body.len() {
            assert_eq!(unpack(&body[..n]), Err(Fault::Damaged), "{n}");
        }
        assert_eq!(unpack(&text.replace("=5", "=6")), Err(Fault::Damaged));
        for other in ["", "FIRN-B-66H9-M18X", "streak=2"] {
            assert_eq!(unpack(other), Err(Fault::Other));
        }
    }
}
