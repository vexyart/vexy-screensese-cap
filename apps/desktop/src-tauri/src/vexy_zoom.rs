//! this_file: tools/overlay/apps/desktop/src-tauri/src/vexy_zoom.rs
//!
//! Vexy Cinema and Vexy Social: two ways of turning the recorded pointer into zoom segments.
//!
//! Both produce ordinary `ZoomSegment`s in manual mode, which is all the editor, the preview and
//! the exporter need to know about: no new zoom mode, no change to the renderer. A manual
//! segment's x and y are "travel": 0 is the viewport flush left (top), 1 flush right (bottom).
//! Segments that touch pan from one to the next at full size; a gap lets the zoom fall back out.
//! The renderer's own spring does the easing, so what is computed here is only where to look.
//!
//! Vexy Cinema: the recording is bigger than the video (a Retina screen on a 1920x1080 canvas).
//! The view rests on the centre; when the pointer leaves the centre it zooms out (or pans to the
//! close view that holds the pointer), and it comes back once the pointer has stayed in the centre
//! for a while. Nine close views: left, centre, right by top, middle, bottom.
//!
//! Vexy Social: a landscape recording in a portrait video. The window is as tall as the recording
//! and glides sideways after the pointer; while the pointer stays in the middle part of the
//! window (the dead zone) nothing moves.
//!
//! The same rules live in the Python exporter (`screensese`, modules `cinema` and `social`).
//! Times are seconds on the editor's timeline (cuts and speed changes included), which is the clock
//! zoom segments live on; pointer positions are 0..1 of the recorded display.

use cap_project::{
    CursorEvents, GlideDirection, ProjectConfiguration, RecordingMeta, RecordingMetaInner,
    StudioRecordingMeta, ZoomMode, ZoomSegment,
};
use cap_rendering::ProjectRecordingsMeta;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub t: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct CinemaSettings {
    /// The video's size in pixels, e.g. 1920x1080.
    pub canvas: (f64, f64),
    /// Recording pixels per video pixel in a close view. 1 shows the recording pixel for pixel.
    pub ratio: f64,
    /// On leaving the centre: pan to the close view holding the pointer, or zoom out to everything.
    pub leave_pans: bool,
    /// Seconds the pointer must stay in the centre before the view returns there.
    pub center_after: f64,
    /// The centre's edge is two edges this fraction of its size apart, so a hand resting on it changes nothing.
    pub margin: f64,
}

impl Default for CinemaSettings {
    fn default() -> Self {
        Self {
            canvas: (1920.0, 1080.0),
            ratio: 1.0,
            leave_pans: false,
            center_after: 1.5,
            margin: 0.04,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum View {
    Far,
    /// Travel on each axis: 0, 0.5 or 1.
    Close(f64, f64),
}

const CENTRE: View = View::Close(0.5, 0.5);
const ANCHORS: [f64; 3] = [0.0, 0.5, 1.0];

/// The close view's size as a fraction of the recording, per axis.
fn close_view_size(source: (f64, f64), settings: &CinemaSettings) -> (f64, f64) {
    // As the exporter's `Geometry.rect`: never wider than the largest canvas-shaped rectangle the
    // recording holds, and always of the canvas's shape. Capping width and height one by one would
    // give a view of another shape on a recording squarer or wider than the canvas asks for.
    let far_width = source.0.min(source.1 * settings.canvas.0 / settings.canvas.1);
    let width = (settings.canvas.0 * settings.ratio).min(far_width);
    let height = width * settings.canvas.1 / settings.canvas.0;
    (width / source.0, height / source.1)
}

fn holds(origin: f64, size: f64, grow: f64, p: f64) -> bool {
    p >= origin - size * grow && p <= origin + size + size * grow
}

fn best_close_view(size: (f64, f64), x: f64, y: f64) -> View {
    let mut best = (f64::INFINITY, CENTRE);
    for ax in ANCHORS {
        for ay in ANCHORS {
            if (ax, ay) == (0.5, 0.5) {
                continue;
            }
            let (left, top) = ((1.0 - size.0) * ax, (1.0 - size.1) * ay);
            let inside = holds(left, size.0, 0.0, x) && holds(top, size.1, 0.0, y);
            let (cx, cy) = (left + size.0 / 2.0, top + size.1 / 2.0);
            // A view that shows the pointer always beats one that does not.
            let distance = (cx - x).powi(2) + (cy - y).powi(2) + if inside { 0.0 } else { 10.0 };
            if distance < best.0 {
                best = (distance, View::Close(ax, ay));
            }
        }
    }
    best.1
}

/// A view's anchor (0, 0.5, 1) as the renderer's travel. The renderer's viewport is 1/amount of the
/// recording on both axes, but on the axis where the canvas is wider than the fitted recording
/// more than that is on screen; the ends are pulled in so that the edge views show no backdrop.
fn travel(anchor: f64, shown: f64, amount: f64) -> f64 {
    let viewport = 1.0 / amount;
    if viewport >= 1.0 {
        return 0.5;
    }
    let inset = ((shown - viewport) / 2.0).max(0.0) / (1.0 - viewport);
    (inset + anchor * (1.0 - 2.0 * inset)).clamp(0.0, 1.0)
}

fn manual(start: f64, end: f64, amount: f64, x: f64, y: f64) -> ZoomSegment {
    ZoomSegment {
        start,
        end,
        amount,
        mode: ZoomMode::Manual {
            x: x as f32,
            y: y as f32,
        },
        glide_direction: GlideDirection::None,
        glide_speed: 0.5,
        instant_animation: false,
        edge_snap_ratio: 0.25,
    }
}

pub fn cinema_segments(
    samples: &[Sample],
    source: (f64, f64),
    duration: f64,
    settings: &CinemaSettings,
) -> Vec<ZoomSegment> {
    let size = close_view_size(source, settings);
    // The canvas has the video's shape and the recording is fitted inside it, so the zoom counts
    // from the axis that touches the canvas: the height when the recording is the squarer of the two.
    let squarer = source.0 / source.1 < settings.canvas.0 / settings.canvas.1;
    let amount = if squarer { 1.0 / size.1 } else { 1.0 / size.0 };
    if samples.is_empty() || amount <= 1.001 {
        return Vec::new(); // the recording already fits the canvas: there is nothing to zoom into
    }
    let (left, top) = ((1.0 - size.0) / 2.0, (1.0 - size.1) / 2.0);
    let in_centre = |s: &Sample, grow: f64| holds(left, size.0, grow, s.x) && holds(top, size.1, grow, s.y);

    let mut view = CENTRE;
    let mut inside_since: Option<f64> = None;
    let mut changes = vec![(0.0, view)];
    for sample in samples {
        if view == CENTRE {
            if !in_centre(sample, settings.margin) {
                view = if settings.leave_pans {
                    best_close_view(size, sample.x, sample.y)
                } else {
                    View::Far
                };
                changes.push((sample.t, view));
            }
            continue;
        }
        if in_centre(sample, -settings.margin) {
            let since = *inside_since.get_or_insert(sample.t);
            if sample.t - since >= settings.center_after {
                view = CENTRE;
                inside_since = None;
                changes.push((sample.t, view));
            }
            continue;
        }
        inside_since = None;
        if let View::Close(ax, ay) = view {
            let (l, t) = ((1.0 - size.0) * ax, (1.0 - size.1) * ay);
            if !(holds(l, size.0, 0.0, sample.x) && holds(t, size.1, 0.0, sample.y)) {
                view = best_close_view(size, sample.x, sample.y);
                changes.push((sample.t, view));
            }
        }
    }

    let mut segments = Vec::new();
    for (index, (start, view)) in changes.iter().enumerate() {
        let end = changes.get(index + 1).map_or(duration, |next| next.0);
        if let View::Close(x, y) = view
            && end > *start
        {
            segments.push(manual(
                *start,
                end,
                amount,
                travel(*x, size.0, amount),
                travel(*y, size.1, amount),
            ));
        }
    }
    segments
}

#[derive(Clone, Copy, Debug)]
pub struct SocialSettings {
    /// Width over height of the video: 9/16 for the usual portrait.
    pub aspect: f64,
    /// Central fraction of the window in which the pointer moves nothing.
    pub dead_zone: f64,
    /// A new segment is only worth having once the window has moved this far (fraction of its travel).
    pub min_move: f64,
}

impl Default for SocialSettings {
    fn default() -> Self {
        Self {
            aspect: 9.0 / 16.0,
            dead_zone: 0.4,
            min_move: 0.02,
        }
    }
}

/// The zoom that makes a landscape recording fill a portrait canvas top to bottom.
pub fn social_amount(source: (f64, f64), settings: &SocialSettings) -> f64 {
    (source.0 / source.1) / settings.aspect
}

pub fn social_segments(
    samples: &[Sample],
    source: (f64, f64),
    duration: f64,
    settings: &SocialSettings,
) -> Vec<ZoomSegment> {
    let amount = social_amount(source, settings);
    if samples.is_empty() || amount <= 1.001 {
        return Vec::new(); // already as narrow as the canvas: nothing to follow
    }
    let window = 1.0 / amount;
    let travel = 1.0 - window;
    let half_dead = window * settings.dead_zone / 2.0;
    let mut origin = (samples[0].x - window / 2.0).clamp(0.0, travel);
    let mut stops = vec![(0.0, origin)];
    for sample in samples {
        let offset = sample.x - (origin + window / 2.0);
        if offset.abs() <= half_dead {
            continue;
        }
        // Move just far enough to put the pointer back on the dead zone's edge.
        origin = (origin + offset - half_dead.copysign(offset)).clamp(0.0, travel);
        let last = stops.last().expect("starts with one stop").1;
        if (origin - last).abs() >= settings.min_move * travel {
            stops.push((sample.t, origin));
        }
    }
    stops
        .iter()
        .enumerate()
        .filter_map(|(index, (start, at))| {
            let end = stops.get(index + 1).map_or(duration, |next| next.0);
            (end > *start).then(|| manual(*start, end, amount, at / travel, 0.5))
        })
        .collect()
}

const SAMPLE_HZ: f64 = 20.0;

/// The pointer's moves, per recording segment, each on its own clock, and as recorded: fractions
/// of that segment's own picture. When the display changed across a pause the segments differ in
/// size. The renderer knows one screen size, the first segment's (`RenderOptions::screen_size` in
/// `cap-rendering`), and places every segment's picture and pointer in it as fractions, with no
/// pillarboxing; a zoom's x and y are fractions of the same thing. So nothing is transformed here
/// (the exporter's `zoom` does the same; its `burn`, which has a renderer of its own that fits and
/// centres a smaller segment, does transform). The zoom amount comes from the first segment too.
fn moves_per_segment(meta: &RecordingMeta) -> Vec<Vec<Sample>> {
    let RecordingMetaInner::Studio(studio) = &meta.inner else {
        return Vec::new();
    };
    let per_segment: Vec<CursorEvents> = match &**studio {
        StudioRecordingMeta::SingleSegment { segment } => segment
            .cursor
            .as_ref()
            .map(|path| CursorEvents::load_from_file(&meta.path(path)).unwrap_or_default())
            .into_iter()
            .collect(),
        StudioRecordingMeta::MultipleSegments { inner, .. } => inner
            .segments
            .iter()
            .map(|segment| segment.cursor_events(meta))
            .collect(),
    };
    per_segment
        .iter()
        .map(|events| {
            let mut moves: Vec<Sample> = events
                .moves
                .iter()
                .map(|m| Sample {
                    t: m.time_ms / 1000.0,
                    x: m.x,
                    y: m.y,
                })
                .filter(|s| s.t.is_finite() && s.x.is_finite() && s.y.is_finite())
                .collect();
            moves.sort_by(|a, b| a.t.total_cmp(&b.t));
            moves
        })
        .collect()
}

/// Where the pointer was at a moment of one segment: the last move up to then, else the first.
/// A segment with no pointer data at all (a capture that failed after a pause, say) puts it in the
/// middle, as the exporter's `events.position_at` does: the view then rests on the centre instead
/// of staying wherever the segment before happened to leave it.
fn position_at(moves: &[Sample], t: f64) -> (f64, f64) {
    let after = moves.partition_point(|m| m.t <= t);
    moves
        .get(after.saturating_sub(1))
        .or_else(|| moves.first())
        .map_or((0.5, 0.5), |found| (found.x, found.y))
}

/// The pointer on the editor's clock, which is the clock zoom segments live on: `source_at` says
/// which moment of which recording segment is on screen at a moment of the edited timeline (cuts
/// and speed changes included), or None where nothing is.
pub fn samples_on_timeline(
    moves: &[Vec<Sample>],
    duration: f64,
    source_at: impl Fn(f64) -> Option<(usize, f64)>,
) -> Vec<Sample> {
    let steps = (duration * SAMPLE_HZ).round() as usize;
    (0..=steps)
        .filter_map(|n| {
            let t = n as f64 / SAMPLE_HZ;
            let (segment, source_time) = source_at(t)?;
            let (x, y) = position_at(moves.get(segment).map_or(&[], Vec::as_slice), source_time);
            Some(Sample { t, x, y })
        })
        .collect()
}

/// What the editor's buttons call. `style` is "cinema", "cinema-pan" or "social".
pub fn generate(
    style: &str,
    meta: &RecordingMeta,
    recordings: &ProjectRecordingsMeta,
    project: &ProjectConfiguration,
) -> Result<Vec<ZoomSegment>, String> {
    let display = &recordings
        .segments
        .first()
        .ok_or("the recording has no segments")?
        .display;
    let source = (f64::from(display.width), f64::from(display.height));
    let moves = moves_per_segment(meta);
    let (duration, samples) = match &project.timeline {
        Some(timeline) => {
            let duration = timeline.duration();
            let samples = samples_on_timeline(&moves, duration, |t| {
                timeline
                    .get_segment_time(t)
                    .map(|(source_time, segment)| (segment.recording_clip as usize, source_time))
            });
            (duration, samples)
        }
        None => {
            // Never edited: the timeline is the recording, one segment after the other.
            let lengths: Vec<f64> = recordings.segments.iter().map(|s| s.duration()).collect();
            let duration = lengths.iter().sum();
            let samples = samples_on_timeline(&moves, duration, |t| {
                let mut start = 0.0;
                for (index, length) in lengths.iter().enumerate() {
                    if t < start + length {
                        return Some((index, t - start));
                    }
                    start += length;
                }
                None
            });
            (duration, samples)
        }
    };
    match style {
        "cinema" | "cinema-pan" => {
            let settings = CinemaSettings {
                leave_pans: style == "cinema-pan",
                ..Default::default()
            };
            Ok(cinema_segments(&samples, source, duration, &settings))
        }
        "social" => Ok(social_segments(&samples, source, duration, &SocialSettings::default())),
        other => Err(format!("unknown style {other:?}; use cinema, cinema-pan or social")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RETINA: (f64, f64) = (2992.0, 1934.0);

    fn hold(from: f64, to: f64, x: f64, y: f64) -> Vec<Sample> {
        let steps = ((to - from) * 20.0) as usize;
        (0..steps)
            .map(|n| Sample {
                t: from + n as f64 / 20.0,
                x,
                y,
            })
            .collect()
    }

    fn travel_of(segment: &ZoomSegment) -> (f32, f32) {
        match segment.mode {
            ZoomMode::Manual { x, y } => (x, y),
            ZoomMode::Auto => panic!("these generators only make manual segments"),
        }
    }

    #[test]
    fn cinema_rests_on_the_centre_leaves_at_once_and_returns_late() {
        let mut samples = hold(0.0, 2.0, 0.5, 0.5);
        samples.extend(hold(2.0, 4.0, 0.05, 0.05));
        samples.extend(hold(4.0, 8.0, 0.5, 0.5));
        let segments = cinema_segments(&samples, RETINA, 8.0, &CinemaSettings::default());
        assert_eq!(segments.len(), 2, "centre, (far: a gap), centre again");
        assert_eq!((segments[0].start, segments[0].end), (0.0, 2.0));
        assert_eq!(segments[1].start, 5.5, "back only after 1.5 s in the centre");
        assert_eq!(segments[1].end, 8.0);
        assert!((segments[0].amount - 1934.0 / 1080.0).abs() < 1e-9, "pixel for pixel: 1080 of 1934 rows");
        assert_eq!(travel_of(&segments[0]), (0.5, 0.5));
    }

    #[test]
    fn cinema_pans_to_the_view_that_holds_the_pointer_when_asked() {
        let mut samples = hold(0.0, 1.0, 0.5, 0.5);
        samples.extend(hold(1.0, 3.0, 0.95, 0.9));
        let settings = CinemaSettings {
            leave_pans: true,
            ..Default::default()
        };
        let segments = cinema_segments(&samples, RETINA, 3.0, &settings);
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].end, segments[1].start, "touching segments pan without zooming out");
        let (x, y) = travel_of(&segments[1]);
        assert!(y == 1.0 && x > 0.85 && x < 1.0, "right-bottom, pulled in so no backdrop shows: {x}");
    }

    #[test]
    fn cinema_ignores_a_hand_trembling_on_the_centres_edge() {
        let edge = 0.5 + (1920.0 / 2992.0) / 2.0;
        let samples: Vec<Sample> = (0..200)
            .map(|n| Sample {
                t: n as f64 / 20.0,
                x: edge + if n % 2 == 0 { 0.001 } else { -0.001 },
                y: 0.5,
            })
            .collect();
        let segments = cinema_segments(&samples, RETINA, 10.0, &CinemaSettings::default());
        assert_eq!(segments.len(), 1, "one centre view, start to end");
    }

    /// The same table is in the exporter's tests (`test_zoomplan.py`): source, ratio, then the
    /// close view's width and height in recording pixels and the zoom amount.
    #[test]
    fn close_views_keep_the_canvas_shape_on_odd_recordings_like_the_exporter() {
        let table = [
            ((2992.0, 1934.0), 1.0, 1920.0, 1080.0, 1934.0 / 1080.0),
            ((3440.0, 1000.0), 1.0, 1000.0 * 16.0 / 9.0, 1000.0, 3440.0 / (1000.0 * 16.0 / 9.0)),
            ((1200.0, 2600.0), 1.0, 1200.0, 675.0, 2600.0 / 675.0),
            ((2992.0, 1934.0), 0.5, 960.0, 540.0, 1934.0 / 540.0),
            ((2992.0, 1934.0), 3.0, 2992.0, 1683.0, 1934.0 / 1683.0),
        ];
        for (source, ratio, width, height, amount) in table {
            let settings = CinemaSettings { ratio, ..Default::default() };
            let size = close_view_size(source, &settings);
            assert!((size.0 * source.0 - width).abs() < 0.01, "{source:?} x{ratio}: width");
            assert!((size.1 * source.1 - height).abs() < 0.01, "{source:?} x{ratio}: height");
            let samples = hold(0.0, 1.0, 0.5, 0.5);
            let got = cinema_segments(&samples, source, 1.0, &settings)[0].amount;
            assert!((got - amount).abs() < 1e-6, "{source:?} x{ratio}: amount {got} != {amount}");
        }
    }

    #[test]
    fn cinema_has_nothing_to_do_when_the_recording_fits_the_canvas() {
        let samples = hold(0.0, 1.0, 0.1, 0.1);
        assert!(cinema_segments(&samples, (1920.0, 1080.0), 1.0, &CinemaSettings::default()).is_empty());
    }

    #[test]
    fn social_fills_the_height_and_follows_only_past_the_dead_zone() {
        let settings = SocialSettings::default();
        assert!((social_amount(RETINA, &settings) - 2.7503).abs() < 1e-3);
        let mut samples = hold(0.0, 2.0, 0.5, 0.5);
        samples.extend(hold(2.0, 3.0, 0.53, 0.2)); // inside the dead zone: nothing moves
        samples.extend(hold(3.0, 5.0, 0.95, 0.5));
        let segments = social_segments(&samples, RETINA, 5.0, &settings);
        assert_eq!(segments.len(), 2);
        assert_eq!((segments[0].start, segments[0].end), (0.0, 3.0));
        assert_eq!(travel_of(&segments[0]), (0.5, 0.5), "starts centred on the pointer");
        let (x, y) = travel_of(&segments[1]);
        assert!(x > 0.9 && x <= 1.0 && y == 0.5, "far right, got {x}");
        assert_eq!(segments[1].end, 5.0);
    }

    #[test]
    fn samples_follow_the_editors_clock_through_a_cut_and_a_speed_change() {
        // One recording segment: pointer left for 4 s, then right. The edit drops the first 2 s and
        // plays the rest at double speed, so "right" begins at (4 - 2) / 2 = 1 s of the timeline.
        let mut moves = hold(0.0, 4.0, 0.1, 0.5);
        moves.extend(hold(4.0, 8.0, 0.9, 0.5));
        let samples = samples_on_timeline(&[moves], 3.0, |t| Some((0, 2.0 + t * 2.0)));
        let first_right = samples.iter().find(|s| s.x > 0.5).expect("the pointer does go right");
        assert_eq!(first_right.t, 1.0);
        assert_eq!(samples.len(), 61, "20 a second over 3 s, both ends included");
    }

    #[test]
    fn a_segment_without_pointer_data_brings_the_view_back_to_the_middle() {
        // Shared with the exporter's test of the same name: segment 0 ends at the far right,
        // segment 1 recorded no pointer at all. Social must recentre, not stay parked on the right.
        let moves = vec![hold(0.0, 4.0, 0.95, 0.5), Vec::new()];
        let samples = samples_on_timeline(&moves, 8.0, |t| {
            Some(if t < 4.0 { (0, t) } else { (1, t - 4.0) })
        });
        assert_eq!(samples.len(), 161, "every tick of the timeline has a sample");
        assert_eq!((samples[160].x, samples[160].y), (0.5, 0.5));
        let segments = social_segments(&samples, RETINA, 8.0, &SocialSettings::default());
        let last = segments.last().expect("segments");
        let (x, _) = travel_of(last);
        assert_eq!(last.start, 4.0, "the move happens where the empty segment begins");
        assert!(x < 0.75, "back towards the middle (as far as the dead zone asks), got {x}");
    }

    #[test]
    fn social_never_leaves_the_recording() {
        let mut samples = hold(0.0, 1.0, 0.0, 0.5);
        samples.extend(hold(1.0, 2.0, 1.0, 0.5));
        for segment in social_segments(&samples, RETINA, 2.0, &SocialSettings::default()) {
            let (x, _) = travel_of(&segment);
            assert!((0.0..=1.0).contains(&x));
        }
    }
}
