# dola

Declarative Orchestration for Live Animation

## Status

⚠️ **Early Development**

This crate is usable, but it is still an early release. The API is not stable yet and may change significantly in future versions.

## About

**dola** is a platform-independent declarative animation framework inspired by Windows Animation Manager. It provides a data model for defining animations (variables, transitions, keyframes, storyboards) that can be serialized with serde (the optional `toml` feature reads and writes TOML via `DolaDocument::from_toml_str` / `to_toml_string`; any other format can be handled through the serde derives with a crate of your choice).

The optional `test-support` feature exposes `dola::cue::test_support`, a helper that builds a canonical command-carrier `TalkCue` for tests. Enable it only from `[dev-dependencies]`; it is not part of the stable API and is not meant for production builds.

Key features:
- Declarative animation definitions (variables, transitions, storyboards)
- Serde-serializable data model (TOML via the optional `toml` feature; other formats through the serde derives with a crate of your choice)
- Easing function library (ease-in, ease-out, parametric curves)
- Cue sheets: scripts of offsets from an origin stamped at dispatch (`absolute_start_time: Option<TimePoint>`), broadcast to subscribers (the playback engine behind areka's Sakura Script runner)
- Validation system for animation consistency

## Time

All times in dola are integers of 100 ns ticks. Three types keep their meanings apart:

- `TimePoint`: a moment on the clock (`i64` ticks).
- `TimeSpan`: a length, never negative.
- `TimeDelta`: a signed difference between two moments.

`TimeScale` is a playback speed (finite and positive). It maps elapsed time to script time, rounding toward negative infinity so that a moment is never reported before it has arrived.

### Reading "now"

On Windows, `dola::now()` is the single clock. It reads `QueryUnbiasedInterruptTimePrecise` and returns a `TimePoint`. Time while the machine sleeps or hibernates is not counted, so deadlines and cue playback measured on this clock do not advance across a sleep. The clock has no per-process origin and no scale. On other targets `now()` does not exist; the types, conversions and serde adapters compile everywhere.

### Converting from author units

| From | To | Rule |
| --- | --- | --- |
| milliseconds (`u32`) | `TimeSpan::from_millis` | exact (1 ms = 10,000 ticks) |
| milliseconds (`u64`) | `TimeSpan::try_from_millis` | `Err` when out of range |
| milliseconds (`i64`) | `TimeDelta::from_millis_saturating` | clamps to the ends |
| `std::time::Duration` | `TimeSpan::try_from` | rounds to the nearest 100 ns; `Err` only when out of range |
| seconds as a real number | `try_from_secs_f64` on `TimeSpan` / `TimeDelta` | multiplied by 10^7 and rounded to the nearest tick |

Rounding goes to the nearest 100 ns, and an exact tie goes away from zero. Failures are reported as `TimeRangeError`: `NotFinite` (NaN or infinity), `Negative` (a negative `TimeSpan`) and `OutOfRange`. A ratio multiplication that builds a length (`TimeSpan::mul_div`, `mul_unit`) uses the same rounding.

### Text form

`Display` writes seconds with exactly 7 decimal places (`1.5000000`, `-0.0000001`). `FromStr` reads `[-]integer[.fraction]` with at most 7 fraction digits (`3`, `-2`, `1.5`, `0.0000001`). Parsing fails with `TimeParseError` (`Malformed` or `OutOfRange`).

### Serialization

- Storyboard documents write `TimeSpan` / `TimeDelta` fields as seconds. A document value must satisfy `|ticks| < 2^51`; within that range, writing seconds and rounding back to the nearest tick returns the original integer.
- Cue sheets write `TimePoint` / `TimeSpan` / `TimeDelta` fields as integer ticks.

## CSS easing

Besides a name (`quadratic_in_out` and so on) or a parametric object, a document's `easing` field accepts a string in the syntax of CSS `<easing-function>`. From Rust, put a `CssEasing` (`"ease-in-out".parse::<CssEasing>()`) into `EasingFunction::Css`.

### Syntax

| Form | Meaning |
| --- | --- |
| `linear` / `ease` / `ease-in` / `ease-out` / `ease-in-out` | The keywords CSS defines; `ease` is `cubic-bezier(0.25, 0.1, 0.25, 1)`, and so on |
| `cubic-bezier(x1, y1, x2, y2)` | A cubic Bezier curve. `x1` and `x2` must lie in 0..=1; `y1` and `y2` are unbounded (overshoot and bounce-back are allowed) |
| `steps(n)` / `steps(n, position)` | A staircase. `n` is an integer of at least 1. `position` is `jump-start`, `jump-end` (the default), `jump-none`, `jump-both`, `start` or `end` |
| `step-start` / `step-end` | `steps(1, start)` / `steps(1, end)` |
| `linear(output [input% [input%]], ...)` | A polyline of at least 2 stops. A stop with two input percentages stands for two stops at the same output. Stops without an input are spaced evenly between their neighbours, and an input smaller than the previous one is raised to the previous one |

Keywords, function names and position words are case-insensitive. Evaluation clamps the progress to 0..=1 before mapping it.

`CssEasing::evaluate(progress)` returns the value, and `Display` writes the CSS syntax back (`jump-end` is written as `steps(n)`).

The following are rejected with `CssParseError` (`position` is the byte offset from the start of the input, `kind` is a `CssParseErrorKind`):

- an empty string, a keyword or position word CSS does not define, an unclosed parenthesis, missing or extra arguments, a missing comma, trailing characters after a function
- a token that is not a number, a non-finite number (`1e999` and the like)
- `cubic-bezier` with `x1` or `x2` outside 0..=1
- `steps` with `n` that is 0, negative, fractional or does not fit in `u32`, or `n` = 1 with `jump-none`
- `linear()` with fewer than 2 stops

### Not the one-dimensional Bezier

`ParametricEasing::CubicBezier { x0, x1, x2, x3 }` (`type = "cubic_bezier"` in a document) is a one-dimensional Bezier that connects four numbers over the progress `t`. It is not CSS `cubic-bezier(x1, y1, x2, y2)`, which is a two-dimensional curve over the time axis (x) and the value axis (y) and maps `x` to `y`. Both remain; neither replaces the other.

### In a document

```toml
schema_version = "1.0"

[transition.fade_in]
to = 1.0
duration = 0.5
easing = "cubic-bezier(0.4, 0, 0.2, 1)"
```

A word spelled like a name is read as the name first (`linear` becomes `EasingName::Linear`); it evaluates the same. Writing a loaded document back turns a CSS easing into its CSS syntax string again.

When the CSS syntax is wrong, the serde message includes `at byte N` (the position inside the easing string) and the reason, wherever the easing is written: a named `[transition.name]`, an inline transition in a storyboard entry, or a `loop_offset` table.

## Direct transitions

Variables can be animated from runtime values without loading a document. `dola::runtime::DolaRuntime` has four entry points:

| Method | Effect |
| --- | --- |
| `start_direct(DirectRequest)` | Starts transitions toward a target per variable; returns a `StartResult` |
| `conclude_tagged(tag)` | Ends every transition whose `tag` matches, at the value it would have reached at its end time, and returns how many it ended |
| `stop_variable(variable, at)` | Stops the transition driving the variable at its value at time `at` |
| `value(variable)` | Reads the last value produced (by a tick, a stop, a conclude or an interruption) as `Option<&EvaluatedValue>` |

```rust
use dola::runtime::{DirectRequest, DirectTarget, DolaRuntime, EvaluatedValue};
use dola::{CssEasing, EasingFunction, TimePoint};

let mut runtime = DolaRuntime::new();
let t0 = TimePoint::from_ticks(0);
let t1 = TimePoint::from_ticks(10_000_000); // 1 second later

let request = DirectRequest {
    targets: vec![DirectTarget { variable: "x".to_string(), to: 100.0, from: Some(0.0) }],
    start_time: t0,
    end_time: t1,
    easing: Some(EasingFunction::Css("ease-out".parse::<CssEasing>().unwrap())),
    range: None,
    tag: 1,
};
runtime.start_direct(request).unwrap();

runtime.tick(TimePoint::from_ticks(5_000_000));
assert!(matches!(runtime.value("x"), Some(EvaluatedValue::Float(v)) if *v > 50.0));

assert_eq!(runtime.conclude_tagged(1), 1);
assert_eq!(runtime.value("x"), Some(&EvaluatedValue::Float(100.0)));
```

Leaving `easing` out (`None`) gives a constant speed. `range` is the range the value is clamped to.

### Timing and starting value

- The length of a transition is `end_time - start_time`; a length of 0 or less is treated as 0 (the first tick at or after the start time produces the target value and ends it). At or after the end time it ends at the value of its curve evaluated at progress 1.
- On a tick before the start time the transition does not change the variable; the variable keeps the value it has.
- When the start time is in the future, an earlier transition already driving the same variable is cut off when `start_direct` is called. From the cut until the start time the variable appears frozen at the last value produced before the cut, and at the start time it may jump to the value evaluated afresh from the starting value. Normally, pass "now" as the start time.
- If `from` is `Some`, that is the starting value. If it is `None`, the starting value is what the variable holds once interruptions are settled: the value at the start time of a running direct transition, the value given by the interruption policy for a document transition, or the last value produced when nothing is running.
- A request that leaves out the starting value for a variable that has no value yet is rejected.

A rejected request changes nothing and returns `RuntimeError::DirectRejected { variable, reason }`. `reason` (a `DirectRejection`) is one of `NoTargets`, `DuplicateVariable`, `NotFinite`, `RangeInverted`, `NotNumericVariable`, `NoStartValue` and `NeverInterrupt { group_id }`.

## Keyframe playback

`DolaRuntime` can also play a list of keyframe points on one variable, with CSS-like timing (delay, iterations, a gap between iterations, fill mode). No document is needed.

| Method | Effect |
| --- | --- |
| `start_keyframe(KeyframeRequest)` | Starts the playback; returns a `StartResult`, or `RuntimeError::KeyframeRejected { variable, reason }` |
| `stop_keyframe(variable)` | Ends the playback at once; the variable becomes unapplied |
| `fade_keyframe(variable, at, length, easing, tag)` | Keeps the value at time `at` and lowers the weight to 0 over `length`, then the variable becomes unapplied |
| `next_change()` | Returns a `NextChange`: when the next tick can change a value or a state |
| `value(variable)` | Reads the last sample as `EvaluatedValue::Keyframe(KeyframeSample)` |

```rust
use dola::runtime::{
    DolaRuntime, EvaluatedValue, IterationCount, IterationDelay, KeyframePoint,
    KeyframeRequest, KeyframeSample, NextChange, PointValue, SampleValue,
};
use dola::{TimePoint, TimeSpan};

let mut runtime = DolaRuntime::with_seed(42);
let t0 = TimePoint::from_ticks(0);

// A 150 ms blink every 2 to 6 seconds, forever.
let mut request = KeyframeRequest::new(
    "blink",
    vec![
        KeyframePoint { offset: 0.0, value: PointValue::Scalar(0.0), easing: None },
        KeyframePoint { offset: 0.5, value: PointValue::Scalar(1.0), easing: None },
        KeyframePoint { offset: 1.0, value: PointValue::Scalar(0.0), easing: None },
    ],
    TimeSpan::from_millis(150),
    t0,
);
request.iterations = IterationCount::Infinite;
request.iteration_delay = IterationDelay::Range {
    min: TimeSpan::from_millis(2_000),
    max: TimeSpan::from_millis(6_000),
};
runtime.start_keyframe(request).unwrap();

// Mid-iteration: a value with weight 1.
runtime.tick(TimePoint::from_ticks(750_000)); // 75 ms
assert!(matches!(
    runtime.value("blink"),
    Some(EvaluatedValue::Keyframe(KeyframeSample::Applied { value: SampleValue::Scalar(_), .. }))
));

// Waiting in the gap: nothing changes until the next iteration starts.
runtime.tick(TimePoint::from_ticks(3_000_000)); // 300 ms
assert_eq!(runtime.value("blink"), Some(&EvaluatedValue::Keyframe(KeyframeSample::Unapplied)));
assert!(matches!(runtime.next_change(), NextChange::At(_)));

runtime.stop_keyframe("blink");
```

### Request fields and defaults

`KeyframeRequest::new(variable, points, duration, start_time)` fills the other fields with these defaults:

| Field | Meaning | Default |
| --- | --- | --- |
| `variable` | Variable name | (given) |
| `points` | `KeyframePoint { offset, value, easing }` list; `offset` is 0 to 1; a point's `easing` shapes the segment that starts at it | (given) |
| `easing` | Shape of the segments whose start point has no `easing` | CSS `ease` |
| `duration` | Length of one iteration before `time_scale` is applied | (given) |
| `time_scale` | `TimeScale` multiplier | `TimeScale::ONE` |
| `delay` | `TimeDelta` before the first iteration; a negative delay starts that far into the playback, as if it had begun earlier | `TimeDelta::ZERO` |
| `iterations` | `IterationCount::Finite(NonZeroU32)` or `Infinite` | 1 |
| `iteration_delay` | `IterationDelay::None`, `Fixed(span)` or `Range { min, max }` (uniformly random per gap) | `None` |
| `fill_mode` | `FillMode::None`, `Forwards`, `Backwards` or `Both` | `None` |
| `range` | Range a numeric value is clamped to; the weight is never clamped | `None` |
| `tag` | A number dola does not interpret; `conclude_tagged(tag)` ends every finite playback with that tag (infinite ones keep running) | 0 |
| `start_time` | When the request starts | (given) |

`PointValue` is `Scalar(f64)`, `Pair([f64; 2])`, `Quad([f64; 4])`, `Discrete(DynamicValue)` or `Default`. A pair or a quad is interpolated as one value. A `Discrete` value is not interpolated: it switches exactly at its point's time and is shown until the next point.

### Rejected requests

A rejected request changes nothing. The `reason` (a `KeyframeRejection`) is one of:

- `MissingEdgePoint`: no point at offset 0 or none at offset 1 (an empty list too). Fill in omitted points with `Default` points yourself.
- `OffsetOutOfRange`: an offset outside 0 to 1 or not finite.
- `NotFinite`: a non-finite number in a point or in `range`.
- `IterationDelayInverted`: `IterationDelay::Range` with `min` greater than `max`.
- `RangeInverted`: `range` with the lower bound above the upper bound.
- `MixedValueKinds`: the points other than `Default` do not all have the same kind (scalar, pair, quad, discrete).
- `NotNumericVariable` / `NotDiscreteVariable`: the loaded document declares the variable as an object and the request is numeric, or as a number and the request is discrete.
- `TimeOutOfRange`: the first start or an iteration length does not fit the time type.
- `TooShortInfiniteLap { lap }`: `Infinite` iterations with an iteration shorter than 100 ms (the gap is not counted, and the iteration is never stretched).
- `NeverInterrupt { group_id }`: a document transition with a `Never` interruption policy is running on the variable.

### What a variable holds

A tick stores a `KeyframeSample` for the variable:

- `Applied { value, weight }`: a value (`SampleValue::Scalar`, `Pair`, `Quad` or `Discrete`) and a weight that is never 0. The weight is 1 for an ordinary segment. It can go outside 0 to 1 when the easing overshoots, and `range` does not clamp it.
- `Unapplied`: the playback applies nothing now. This is a state of its own, different from any number or discrete value. dola does not decide what to show then; the layer that composites the value decides.

State by phase and fill mode:

| `fill_mode` | During the delay | In a gap between iterations | After the last iteration |
| --- | --- | --- | --- |
| `None` | unapplied | unapplied | unapplied |
| `Forwards` | unapplied | the value at offset 1 | the value at offset 1, until a new playback or a direct transition starts or the playback is stopped |
| `Backwards` | the value at offset 0 | unapplied | unapplied |
| `Both` | the value at offset 0 | the value at offset 1 | the value at offset 1 |

During an iteration the fill mode does not matter. Where a row says "the value at offset 0" or "at offset 1" and that point is `Default`, the result is unapplied. An iteration of length 0 with a finite count finishes every iteration at the start of the first one, even with a gap.

### `Default` points

A `Default` point stands for "the value when this playback applies nothing". For numbers it stands for all numbers of a pair or quad at once. dola never invents that value; it returns a weight and the layer that composites the playback mixes it with the unapplied value.

- A segment from a `Default` point to a value point: the value stays that of the value point and the weight goes from 0 to 1, shaped by the segment's easing.
- A segment from a value point to a `Default` point: the weight goes from 1 to 0.
- A segment between two `Default` points: unapplied.
- At the exact time of a `Default` point the sample is unapplied.
- A `Discrete` value next to a `Default` point has no weight to move: the stretch that shows the `Default` point is unapplied and every other stretch has weight 1.

### Stopping

For keyframes, stop with these two methods, not with `stop_variable(variable, at)`; `stop_variable` is the way to stop a direct transition or a document transition.

- `stop_keyframe(variable)` ends the playback (a fade included) now and leaves the variable unapplied.
- `fade_keyframe(variable, at, length, easing, tag)` keeps the value the variable has at `at` and lowers the weight from its value then to 0 over `length`, with `easing` (`None` means `ease`); after that the variable is unapplied. `tag` is the tag of the fade. It behaves like `stop_keyframe` when the variable is already unapplied or `length` is 0. Holding the value without fading is not offered.

`conclude_tagged(tag)` also ends a keyframe playback with that tag, and the variable then holds what it holds at its end: the value at offset 1 with a `forwards` or `both` fill mode, unapplied otherwise. A playback with infinite iterations is left running (the count it returns does not include it), so one tag can be used for finite and infinite playbacks alike.

### Next change and waking up

`next_change()` answers after a tick, so the caller can sleep while nothing changes:

- `NextChange::EveryFrame`: something changes continuously (numbers moving between two points, a fade, or anything that is not a keyframe playback, such as a direct or document transition). Tick every frame.
- `NextChange::At(time)`: the earliest time anything changes: the end of a delay or a gap, the time a `Discrete` or `Default` point is reached, the end of a stretch where numbers hold still (equal points, a `steps()` step, a flat part of `linear()`), or a finish deadline. The caller needs to tick at that time and not before.
- `NextChange::Never`: nothing is running.

Only keyframe playback is made cheap this way; direct and document transitions answer `EveryFrame` while they run.

### Seeded construction

`DolaRuntime::new()` takes its random numbers (for `IterationDelay::Range`) from the system. `DolaRuntime::with_seed(seed)` takes a `u64`: the same seed, the same requests and the same tick times give the same gap lengths. Use it in tests. A runtime has one random generator, and document playback uses it too.

### Keyframes or a direct transition

- Use `start_keyframe` when the shape of the motion is a list of points (a blink, a loop, a value that switches at a time) or needs repetition, delay, gaps or a fill mode, or when "applies nothing now" must be told apart from a value.
- Use `start_direct` when you only need to move a variable to a target with one easing.

A direct transition may start on a variable that a keyframe playback drives. If the sample at that time is a single number with weight exactly 1, the playback ends and the transition starts from that value when `from` is `None`. Otherwise (a weight below 1, a pair or quad, a discrete value, or unapplied), the request is rejected as if the variable had no starting value (`DirectRejection::NoStartValue`); give `from`.

## Usage

Not recommended for production use at this stage. Please check back for future releases.

## License

MIT
