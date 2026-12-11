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

When the CSS syntax is wrong inside a named `[transition.name]`, the serde message includes `at byte N`. Inside an inline transition written directly in a storyboard entry, and inside a `LoopOffset` range, serde tries the enum variants in turn and folds the failures into one, so the position and the reason are lost and the message becomes `data did not match any variant of untagged enum ...` (what is accepted and rejected is the same). If you need the position, use a named transition or check the string first with `str::parse::<CssEasing>()`.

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

## Usage

Not recommended for production use at this stage. Please check back for future releases.

## License

MIT
