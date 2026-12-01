//! A chart's axes: the values up its left, the times along its foot, a rule at each value.

use groove_gfx::Rect;

use super::Drawn;
use crate::base::ctx::{App, Ctx};
use crate::base::style::Role;
use crate::text::row;

/// How strong a mark's rule stands over the lines.
pub(super) const MARK_ALPHA: u8 = 150;
/// About how many values the left axis names.
const TICKS: i32 = 4;
/// About how many times the foot names.
const TIMES: i64 = 5;

/// The values the area spans, from a round number to a round number.
pub(super) struct Scale {
    lo: f64,
    hi: f64,
    step: f64,
}

impl Scale {
    pub(super) fn of(lines: &[Drawn<'_>]) -> Self {
        let values = lines
            .iter()
            .flat_map(|one| one.points.iter().map(|(_, v)| *v));
        let (lo, hi) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), v| {
            (lo.min(v), hi.max(v))
        });
        let (lo, hi) = match lo.is_finite() {
            true => (lo.min(0.0), hi.max(0.0)),
            false => (0.0, 1.0),
        };
        let span = if hi > lo { hi - lo } else { 1.0 };
        let step = round_step(span / f64::from(TICKS));
        Self {
            lo: (lo / step).floor() * step,
            hi: ((hi / step).ceil() * step).max(lo + step),
            step,
        }
    }

    pub(super) fn y(&self, area: Rect, value: f64) -> f32 {
        let share = (value - self.lo) / (self.hi - self.lo);
        area.bottom() - area.h * share as f32
    }

    fn ticks(&self) -> Vec<f64> {
        let count = ((self.hi - self.lo) / self.step).round() as i32;
        (0..=count)
            .map(|at| self.lo + self.step * f64::from(at))
            .collect()
    }
}

/// 1, 2 or 5 times a power of ten, at least `rough`.
fn round_step(rough: f64) -> f64 {
    let power = 10_f64.powf(rough.log10().floor());
    let fits = [1, 2, 5, 10].map(|one| f64::from(one) * power);
    fits.into_iter()
        .find(|one| *one >= rough)
        .unwrap_or(power * 10_f64)
}

/// The axes drawn around `rect`; the area left for the lines.
pub(super) fn draw<A: App>(
    ctx: &mut Ctx<'_, A>,
    rect: Rect,
    window: (i64, i64),
    scale: &Scale,
) -> Rect {
    let style = ctx.styles.small(Role::Ghost);
    let ticks = scale.ticks();
    let labels: Vec<String> = ticks.iter().map(|one| short(*one)).collect();
    let widest = labels
        .iter()
        .map(|one| ctx.measure(one, &style))
        .fold(0.0, f32::max);
    let (gap, foot) = (ctx.tokens.sm, ctx.tokens.row);
    let left = widest + gap;
    let area = Rect::new(
        rect.x + left,
        rect.y + gap,
        rect.w - left - gap,
        rect.h - foot - gap,
    );
    let rule = ctx.styles.color(Role::Ghost).with_alpha(MARK_ALPHA / 3);
    for (value, label) in ticks.iter().zip(&labels) {
        let y = scale.y(area, *value).round();
        ctx.quad(Rect::new(area.x, y, area.w, ctx.tokens.hairline), rule);
        let at = Rect::new(rect.x, y - foot / 2.0, widest, foot);
        let indent = widest - ctx.measure(label, &style);
        row(ctx, at, indent, label, style);
    }
    times(ctx, area, window, foot);
    area
}

fn times<A: App>(ctx: &mut Ctx<'_, A>, area: Rect, (from, to): (i64, i64), foot: f32) {
    let style = ctx.styles.small(Role::Ghost);
    let long = to - from > 86_400;
    for at in 0..=TIMES {
        let moment = from + (to - from) * at / TIMES;
        let label = clock(moment, long);
        let wide = ctx.measure(&label, &style);
        let x = area.x + area.w * at as f32 / TIMES as f32 - wide / 2.0;
        let x = x.clamp(area.x - wide / 2.0, area.right() - wide);
        row(
            ctx,
            Rect::new(x, area.bottom(), wide, foot),
            0.0,
            &label,
            style,
        );
    }
}

/// `14:30`, or `11-25 14:30` over a range longer than a day, in UTC.
fn clock(seconds: i64, long: bool) -> String {
    let stamp = groove_types::Timestamp::new(seconds).rfc3339();
    let (date, time) = stamp.split_once('T').unwrap_or_default();
    let hm = time.get(..5).unwrap_or_default();
    match long {
        true => format!("{} {hm}", date.get(5..).unwrap_or_default()),
        false => hm.to_string(),
    }
}

/// A value in four characters or so: `0.25`, `12`, `3.4k`, `1.2M`.
pub fn short(value: f64) -> String {
    let size = value.abs();
    let (scaled, suffix) = match size {
        s if s >= 1_000_000_000_f64 => (value / 1_000_000_000_f64, "G"),
        s if s >= 1_000_000_f64 => (value / 1_000_000_f64, "M"),
        s if s >= 10_000_f64 => (value / 1_000_f64, "k"),
        _ => (value, ""),
    };
    let text = match scaled.abs() {
        s if s >= 100_f64 || s == 0.0 => format!("{scaled:.0}"),
        s if s >= 10_f64 => format!("{scaled:.1}"),
        _ => format!("{scaled:.2}"),
    };
    let text = match text.contains('.') {
        true => text.trim_end_matches('0').trim_end_matches('.').to_string(),
        false => text,
    };
    format!("{text}{suffix}")
}
