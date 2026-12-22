//! The pages off the title screen: the themes, the stats and the gallery.

use macroquad::prelude::*;

use super::lake::snow_pad;
use super::{format_time_exact, pal, slab, sprig, Face, Renderer, Type, View, Weight};
use crate::core::daily::format_date;
use crate::core::field::Field;
use crate::core::{daily, Difficulty};
use crate::fx::Fx;
use crate::layout::{Layout, StatsTab};
use crate::progress::{DayMark, Keeper, Picture, Progress, Tally, GOALS};
use crate::records::Offer;
use crate::theme::{self, alpha, Palette, THEMES};

/// Draws with another theme's colours for a while.
fn in_palette(p: Palette, draw: impl FnOnce()) {
    let was = theme::current();
    theme::set(p);
    draw();
    theme::set(was);
}

/// `12 of 30 won (40 %)`.
fn won_line(t: &Tally) -> String {
    match t.win_share() {
        Some(share) => format!(
            "{} of {} won ({:.0} %)",
            t.wins,
            t.games,
            (share * 100.0).round()
        ),
        None => "Not played yet".to_owned(),
    }
}

/// The line under the stats page's heading.
pub fn stats_summary(wins: u32, best_streak: u32, daily_days: u32) -> String {
    let count = |n: u32, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
    format!(
        "{} cleared · {} in a row at most · {}",
        count(wins, "lake", "lakes"),
        best_streak,
        count(daily_days, "daily lake", "daily lakes")
    )
}

/// The same on the daily lake's tab.
pub fn daily_summary(streak: u32, longest: u32, days: u32) -> String {
    if days == 0 {
        return "Clear one a day to fill the calendar".to_owned();
    }
    format!("Days in a row: {streak} now, {longest} at most · {days} cleared in all")
}

/// The lines under a kind of board's name on the stats page.
pub fn stats_lines(d: Difficulty, t: &Tally) -> Vec<String> {
    let mut first = won_line(t);
    // One best time means nothing across custom boards of every size.
    if d != Difficulty::Custom {
        if let (Some(best), Some(average)) = (t.best_time, t.average_time()) {
            first += &format!(
                " · best {} · average {}",
                format_time_exact(best),
                format_time_exact(average)
            );
        }
    }
    let mut lines = vec![first];
    if let Some(rate) = t.average_rate() {
        lines.push(format!(
            "3BV a second {:.2}, at best {:.2} · {} in a row, at most {}",
            rate, t.best_rate, t.streak, t.best_streak
        ));
    }
    lines
}

/// What the button that brings the old app's records over says, if it's there.
fn offer_lines(offer: Offer) -> Option<(&'static str, String, Face)> {
    let bring = "Bring my records over";
    match offer {
        Offer::Nothing => None,
        Offer::Waiting => Some((bring, "Copied from the old Firn".into(), Face::Main)),
        Offer::Failed => Some((bring, "Didn't work. Copy them again".into(), Face::Main)),
        Offer::Done(0) => Some((bring, "There were no games in it".into(), Face::Main)),
        Offer::Done(1) => Some(("Records added", "1 game".into(), Face::Bare)),
        Offer::Done(n) => Some(("Records added", format!("{n} games"), Face::Bare)),
    }
}

impl Renderer {
    /// A page's card, heading and Back button, which is at `back`.
    fn page(&self, title: &str, sub: &str, back: Rect, l: &Layout, view: &View) {
        let card = l.page();
        self.card(card, l);
        self.heading(card, title, Some(sub), l);
        let label = if view.touch { "Back" } else { "Back (Esc)" };
        self.button(back, label, Face::Snow, 1.0, l, view);
    }

    // ---------- themes ----------

    /// A corner of a lake in theme `p`'s colours: snow, two numbers, a sprig.
    fn swatch(&self, r: Rect, p: Palette) {
        in_palette(p, || {
            draw_rectangle(r.x, r.y, r.w, r.h, p.sky);
            let band = r.h * 0.22;
            draw_rectangle(r.x, r.y + band, r.w, r.h - band, p.shore);
            let s = ((r.h - band) * 0.78).min(r.w * 0.94 / 4.0);
            let at = vec2(r.center().x - 2.0 * s, r.y + band + (r.h - band - s) / 2.0);
            draw_rectangle(at.x, at.y, 4.0 * s, s, p.ice);
            snow_pad(at, s, (1, 1), None);
            self.number(1, at + vec2(s, 0.0), s);
            self.number(3, at + vec2(2.0 * s, 0.0), s);
            let end = at + vec2(3.0 * s, 0.0);
            snow_pad(end, s, (4, 1), None);
            sprig(end, s, (4, 1), 1.0);
        });
    }

    pub(super) fn draw_themes(&self, l: &Layout, view: &View, fx: &Fx, keeper: &Keeper) {
        let ty = Type::of(l);
        let p = pal();
        let open = (0..THEMES.len())
            .filter(|&i| keeper.progress.unlocked(i))
            .count();
        let sub = format!("{open} of {} unlocked by playing", THEMES.len());
        self.page("Themes", &sub, l.page_back(), l, view);
        for (i, r) in l.theme_tiles().into_iter().enumerate() {
            let unlocked = keeper.progress.unlocked(i);
            let chosen = fx.theme() == i;
            let text_h = ty.body * 1.25 + ty.small * 1.5;
            let sw = Rect::new(r.x, r.y, r.w, (r.h - text_h).max(r.h * 0.4));
            self.swatch(sw, THEMES[i].palette);
            if !unlocked {
                // Seen through frost until it's earned.
                draw_rectangle(sw.x, sw.y, sw.w, sw.h, alpha(p.ice, 0.72));
            }
            if chosen {
                let w = (l.unit * 0.22).max(2.0);
                draw_rectangle_lines(
                    sw.x - w,
                    sw.y - w,
                    sw.w + 2.0 * w,
                    sw.h + 2.0 * w,
                    w * 2.0,
                    p.lamp,
                );
            }
            let x = r.x;
            let mut y = sw.bottom() + ty.body * 1.05;
            let name = if unlocked {
                p.frost
            } else {
                alpha(p.frost, 0.7)
            };
            self.text_fitted(THEMES[i].name, x, y, ty.body, r.w, Weight::Bold, name);
            y += ty.small * 1.3;
            let (have, need) = keeper.progress.toward(i);
            let line = if chosen {
                "Chosen".to_owned()
            } else if unlocked {
                if view.touch {
                    "Tap to choose"
                } else {
                    "Click to choose"
                }
                .to_owned()
            } else if need > 1 {
                format!("{}: {have} of {need}", GOALS[i])
            } else {
                GOALS[i].to_owned()
            };
            let soft = alpha(p.frost, 0.8);
            self.text_fitted(&line, x, y, ty.small, r.w, Weight::Regular, soft);
        }
    }

    // ---------- stats ----------

    pub(super) fn draw_stats(&self, l: &Layout, view: &View, keeper: &Keeper) {
        let ty = Type::of(l);
        let p = pal();
        let pr = &keeper.progress;
        let sub = if view.stats_tab == StatsTab::Daily {
            daily_summary(view.daily_streak, view.longest_daily, pr.daily_days)
        } else {
            stats_summary(pr.wins(), pr.best_streak, pr.daily_days)
        };
        if let Some((label, under, face)) = offer_lines(view.offer) {
            let (back, bring) = l.stats_foot();
            self.page("Stats", &sub, back, l, view);
            self.button_two(bring, label, &under, face, 1.0, l, view);
        } else {
            self.page("Stats", &sub, l.page_back(), l, view);
        }
        for (tab, r) in StatsTab::ALL.into_iter().zip(l.stats_tabs()) {
            let face = if tab == view.stats_tab {
                Face::Main
            } else {
                Face::Snow
            };
            self.button(r, tab.name(), face, 1.0, l, view);
        }
        let kinds = view.stats_tab.kinds();
        for (&d, (row, watch)) in kinds.iter().zip(l.stats_rows()) {
            let t = pr.tally(d);
            let replay = keeper.replay(d, view.today).is_some();
            let w = if replay {
                watch.x - row.x - l.unit
            } else {
                row.w
            };
            let lines = stats_lines(d, t);
            // The row's text, centred in it top to bottom.
            let step = ty.small * 1.35;
            let block = ty.body + lines.len() as f32 * step;
            let mut y = row.y + (row.h - block) / 2.0 + ty.body * 0.85;
            self.text_fitted(d.name(), row.x, y, ty.body, w, Weight::Bold, p.frost);
            for line in &lines {
                y += step;
                self.text_fitted(
                    line,
                    row.x,
                    y,
                    ty.small,
                    w,
                    Weight::Regular,
                    alpha(p.frost, 0.82),
                );
            }
            draw_rectangle(row.x, row.bottom(), row.w, 1.0, alpha(p.score, 0.7));
            if replay {
                self.button(watch, "Watch", Face::Snow, 1.0, l, view);
            }
        }
        if view.stats_tab == StatsTab::Daily {
            self.calendar(pr, l, view);
        }
    }

    /// A month of daily lakes: the cleared days are pads of snow, the missed ones struck
    /// through, and today has the lamp on it.
    fn calendar(&self, pr: &Progress, l: &Layout, view: &View) {
        let ty = Type::of(l);
        let p = pal();
        let c = l.calendar();
        let start = daily::month_start(view.today, view.months_back);
        let face = |more: bool| if more { Face::Snow } else { Face::Bare };
        let more = view.months_back < pr.months_back(view.today);
        for (r, face, way) in [
            (c.earlier, face(more), -1.0),
            (c.later, face(view.months_back > 0), 1.0),
        ] {
            let (top, ink) = self.button_face(r, face, 1.0, l, view);
            let (at, s) = (top.center(), top.h * 0.2);
            draw_triangle(
                at + vec2(-0.6 * s * way, -s),
                at + vec2(-0.6 * s * way, s),
                at + vec2(0.8 * s * way, 0.0),
                ink,
            );
        }
        let mid = (c.earlier.right() + c.later.x) / 2.0;
        let y = c.earlier.center().y + ty.body * 0.34;
        let room = c.later.x - c.earlier.right() - l.unit;
        let month = daily::format_month(start);
        self.text_centered(&month, mid, y, ty.body, room, Weight::Bold, p.frost);
        let size = (c.names[0].h * 0.72).min(ty.small);
        for (r, name) in c.names.iter().zip(["M", "T", "W", "T", "F", "S", "S"]) {
            let (x, y) = (r.center().x, r.center().y + size * 0.34);
            let soft = alpha(p.frost, 0.7);
            self.text_centered(name, x, y, size, r.w, Weight::Regular, soft);
        }
        for i in 0..daily::month_length(start) {
            let day = start + i;
            let r = c.days[daily::weekday(start) + i as usize];
            let (x, y) = (r.center().x, r.center().y + size * 0.34);
            let w = (r.h * 1.6).min(r.w * 0.86);
            let pad = Rect::new(x - w / 2.0, r.y + r.h * 0.05, w, r.h * 0.86);
            let mark = pr.daily_mark(day, view.today);
            let (ink, weight) = match mark {
                DayMark::Cleared => {
                    slab(pad, pad.h * 0.25, 0.0, p.snow, p.snow);
                    (p.trace, Weight::Bold)
                }
                DayMark::Missed => (alpha(p.frost, 0.8), Weight::Regular),
                DayMark::Plain => (alpha(p.frost, 0.6), Weight::Regular),
            };
            let text = (i + 1).to_string();
            self.text_centered(&text, x, y, size, r.w, weight, ink);
            let line = (l.unit * 0.1).max(1.5);
            if mark == DayMark::Missed {
                let (a, b) = (pad.w * 0.3, pad.h * 0.3);
                let mid = r.y + r.h * 0.48;
                draw_line(x - a, mid + b, x + a, mid - b, line, alpha(p.frost, 0.7));
            }
            if day == view.today {
                draw_rectangle_lines(pad.x, pad.y, pad.w, pad.h, line * 2.0, p.lamp);
            }
        }
    }

    // ---------- the gallery ----------

    /// A whole cleared lake, small: sprigs where the mines were, the numbers round them.
    pub fn miniature(&self, field: &Field, r: Rect) {
        let p = pal();
        let (cols, rows) = (field.width(), field.height());
        let s = (r.w / cols as f32).min(r.h / rows as f32).floor().max(1.0);
        let at = vec2(
            (r.center().x - s * cols as f32 / 2.0).round(),
            (r.center().y - s * rows as f32 / 2.0).round(),
        );
        draw_rectangle(at.x, at.y, s * cols as f32, s * rows as f32, p.ice);
        for i in 0..field.len() {
            let c = at + vec2((i % cols) as f32, (i / cols) as f32) * s;
            if field.is_mine(i) {
                if s >= 9.0 {
                    snow_pad(c, s, (i as i32, 0), None);
                    sprig(c, s, (i as i32, 0), 1.0);
                } else {
                    draw_rectangle(c.x, c.y, s, s, p.snow);
                    draw_rectangle(c.x + s * 0.25, c.y + s * 0.2, s * 0.5, s * 0.6, p.sprig);
                }
            } else if field.count(i) > 0 {
                if s >= 11.0 {
                    self.number(field.count(i), c, s);
                } else {
                    // Too small for figures: a fleck of the number's colour.
                    let colour = p.numbers[usize::from(field.count(i) - 1).min(7)];
                    let d = (s * 0.5).max(1.0);
                    draw_rectangle(c.x + (s - d) / 2.0, c.y + (s - d) / 2.0, d, d, colour);
                }
            }
        }
    }

    fn frame(&self, r: Rect, picture: Option<&Picture>, place: usize, l: &Layout) {
        let ty = Type::of(l);
        let p = pal();
        let text_h = ty.small * 2.9;
        let inner = Rect::new(r.x, r.y, r.w, (r.h - text_h).max(r.h * 0.4));
        let Some(pic) = picture else {
            // An empty hook.
            draw_rectangle_lines(inner.x, inner.y, inner.w, inner.h, 2.0, alpha(p.score, 0.9));
            let note = format!("{}", place + 1);
            let y = inner.center().y + ty.large * 0.35;
            let faint = alpha(p.score, 0.9);
            self.text_centered(
                &note,
                inner.center().x,
                y,
                ty.large,
                inner.w,
                Weight::Bold,
                faint,
            );
            return;
        };
        let theme = THEMES[pic.theme.min(THEMES.len() - 1)].palette;
        in_palette(theme, || {
            draw_rectangle(inner.x, inner.y, inner.w, inner.h, theme.shore);
            let m = l.unit * 0.5;
            let room = Rect::new(
                inner.x + m,
                inner.y + m,
                inner.w - 2.0 * m,
                inner.h - 2.0 * m,
            );
            self.miniature(&pic.field(), room);
        });
        let mut y = inner.bottom() + ty.small * 1.25;
        let head = format!(
            "{} · {}",
            pic.difficulty.name(),
            format_time_exact(pic.time)
        );
        self.text_fitted(&head, r.x, y, ty.small, r.w, Weight::Bold, p.frost);
        y += ty.small * 1.3;
        let rate = crate::core::score::per_second(pic.bv, pic.time);
        let foot = format!(
            "3BV {} at {:.2} a second · {}",
            pic.bv,
            rate,
            format_date(daily::day_of(pic.when))
        );
        self.text_fitted(
            &foot,
            r.x,
            y,
            ty.small,
            r.w,
            Weight::Regular,
            alpha(p.frost, 0.8),
        );
    }

    pub(super) fn draw_gallery(&self, l: &Layout, view: &View, keeper: &Keeper) {
        let sub = if keeper.gallery.0.is_empty() {
            "Your best cleared lakes will hang here"
        } else {
            "Your best lakes: the hardest, cleared fastest"
        };
        self.page("Gallery", sub, l.page_back(), l, view);
        for (i, r) in l.gallery_frames().into_iter().enumerate() {
            self.frame(r, keeper.gallery.0.get(i), i, l);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stats_read_plainly() {
        let mut t = Tally::default();
        assert_eq!(stats_lines(Difficulty::Beginner, &t), ["Not played yet"]);
        t.games = 3;
        assert_eq!(stats_lines(Difficulty::Beginner, &t), ["0 of 3 won (0 %)"]);
        t = Tally {
            games: 30,
            wins: 12,
            streak: 2,
            best_streak: 6,
            best_time: Some(42.13),
            win_time: 660.0,
            win_bv: 792,
            best_rate: 1.52,
        };
        assert_eq!(
            stats_lines(Difficulty::Beginner, &t),
            [
                "12 of 30 won (40 %) · best 0:42.1 · average 0:55.0",
                "3BV a second 1.20, at best 1.52 · 2 in a row, at most 6"
            ]
        );
        assert_eq!(
            stats_summary(1, 1, 1),
            "1 lake cleared · 1 in a row at most · 1 daily lake"
        );
        assert_eq!(
            stats_summary(7, 4, 0),
            "7 lakes cleared · 4 in a row at most · 0 daily lakes"
        );
        // A custom board has no best time to speak of.
        assert_eq!(
            stats_lines(Difficulty::Custom, &t)[0],
            "12 of 30 won (40 %)"
        );
    }
}
