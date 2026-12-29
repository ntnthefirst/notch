//! The geometry of a chart: a line or a row of bars inside a box.

use crate::geometry::Point;
use crate::json::Value;
use crate::theme::widgets::{AMOUNT_MAX, CHART_BAR_GAP, CHART_BAR_MIN, CHART_POINTS_MAX, GRID};
use crate::widgets::model::{Chart, ChartKind, Series};

use super::{Item, Rect};

pub(super) fn item(chart: &Chart, rect: Rect, data: Option<&Value>) -> Item {
    let values = values(&chart.values, data);
    match chart.kind {
        ChartKind::Line => Item::Line {
            rect,
            points: line(&values, scale(chart, &values, false), rect),
        },
        ChartKind::Bars => Item::Bars {
            rect,
            bars: bars(&values, scale(chart, &values, true), rect),
        },
    }
}

/// The numbers to draw. From data, anything that is not a usable number is
/// passed over and only the first [`CHART_POINTS_MAX`] count.
fn values(series: &Series, data: Option<&Value>) -> Vec<f64> {
    match series {
        Series::Fixed(values) => values.clone(),
        Series::Path(path) => data
            .and_then(|data| data.lookup(path))
            .and_then(Value::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Value::as_f64)
            .filter(|value| value.abs() <= AMOUNT_MAX)
            .take(CHART_POINTS_MAX)
            .collect(),
    }
}

/// The bottom and the top of the scale. What the widget does not fix
/// follows the numbers; bars then stand on zero. A scale without height,
/// as for numbers that are all the same, is opened up around them.
fn scale(chart: &Chart, values: &[f64], from_zero: bool) -> (f64, f64) {
    let lowest = values.iter().copied().fold(f64::INFINITY, f64::min);
    let highest = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let floor = if from_zero { lowest.min(0.0) } else { lowest };
    let low = chart.min.unwrap_or(floor);
    let high = chart.max.unwrap_or(highest);
    if high > low {
        (low, high)
    } else {
        (low - 1.0, low + 1.0)
    }
}

/// How far up the scale `value` is, from 0 to 1.
fn share(value: f64, (low, high): (f64, f64)) -> f32 {
    ((value - low) / (high - low)).clamp(0.0, 1.0) as f32
}

fn line(values: &[f64], scale: (f64, f64), rect: Rect) -> Vec<Point> {
    let last = values.len().saturating_sub(1).max(1) as f32;
    values
        .iter()
        .enumerate()
        .map(|(index, value)| {
            let along = if values.len() == 1 {
                0.5
            } else {
                index as f32 / last
            };
            Point::new(
                rect.x + rect.width * along,
                rect.bottom() - rect.height * share(*value, scale),
            )
        })
        .collect()
}

fn bars(values: &[f64], scale: (f64, f64), rect: Rect) -> Vec<Rect> {
    // More bars than fit at their thinnest: show evenly spread ones.
    let most = (rect.width / CHART_BAR_MIN).floor().max(1.0) as usize;
    let count = values.len().min(most);
    if count == 0 {
        return Vec::new();
    }
    let slot = rect.width / count as f32;
    let gap = if slot >= GRID + CHART_BAR_GAP {
        CHART_BAR_GAP
    } else {
        0.0
    };
    (0..count)
        .map(|index| {
            let value = values[index * values.len() / count];
            let height = rect.height * share(value, scale);
            Rect::new(
                rect.x + slot * index as f32,
                rect.bottom() - height,
                slot - gap,
                height,
            )
        })
        .collect()
}
