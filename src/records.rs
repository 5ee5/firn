//! The records as one text, to go to another app by the clipboard.
//!
//! From 0.2.0 on Firn is another app on Android, `rust.firn`, and one app can't read
//! another's files. So this one copies what it kept, and 0.2.1 takes it in from there.
//!
//! The text begins with [`HEAD`]. Each file follows a line with its name, as `== progress`, and
//! the last line is `== end` and a checksum of all that came before, so a copy that was cut
//! short or edited is told from a whole one. 0.2.1's `records.rs` reads it: change neither
//! without the other.

/// The first line, with the number of this way of writing it.
const HEAD: &str = "FIRN RECORDS 1";
/// What begins a line that names what follows it.
const MARK: &str = "== ";

/// The clip's label, by which the new app knows it without reading the clipboard.
#[cfg_attr(not(target_os = "android"), allow(dead_code))]
pub const LABEL: &str = "Firn records";

/// 32-bit FNV-1a.
fn checksum(text: &str) -> u32 {
    text.bytes().fold(0x811c_9dc5, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// `files`, each its name and what's in it, as one text.
pub fn pack(files: &[(String, String)]) -> String {
    let mut out = format!("{HEAD}\n");
    for (name, text) in files {
        out += &format!("{MARK}{name}\n");
        for line in text.lines() {
            out += line.trim();
            out.push('\n');
        }
    }
    let sum = checksum(&out);
    out + &format!("{MARK}end {sum:08x}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_is_what_the_new_app_reads() {
        // The new app has this very text in its tests.
        let files = [("progress", "streak=2\ntheme=0\n"), ("gallery", "")];
        let text = pack(&files.map(|(n, t)| (n.to_owned(), t.to_owned())));
        assert_eq!(
            text,
            "FIRN RECORDS 1\n== progress\nstreak=2\ntheme=0\n== gallery\n== end 6ef630d3\n"
        );
    }
}
