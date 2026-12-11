//! CSS の形の書き方の文字列を読む読み手と、その誤り。

use super::{CssEasing, CssShape, LinearStop, StepPosition};

/// CSS の形の書き方を読めなかった所と理由。
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind} at byte {position}")]
pub struct CssParseError {
    /// 読めなかった所（入力の先頭からのバイトの位置）
    pub position: usize,
    /// 読めなかった理由
    pub kind: CssParseErrorKind,
}

/// CSS の形の書き方を読めなかった理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CssParseErrorKind {
    #[error("empty input")]
    Empty,
    #[error("unknown name")]
    UnknownName,
    #[error("unclosed parenthesis")]
    UnclosedParenthesis,
    #[error("missing argument")]
    MissingArgument,
    #[error("extra argument")]
    ExtraArgument,
    #[error("expected comma")]
    ExpectedComma,
    #[error("trailing characters")]
    TrailingCharacters,
    #[error("invalid number")]
    InvalidNumber,
    #[error("number is not finite")]
    NotFinite,
    #[error("cubic-bezier x is outside 0 to 1")]
    BezierXOutOfRange,
    #[error("invalid step count")]
    InvalidStepCount,
    #[error("linear() needs at least two stops")]
    TooFewStops,
}

pub(super) fn parse(text: &str) -> Result<CssEasing, CssParseError> {
    let mut parser = Parser { text, pos: 0 };
    parser.skip_whitespace();
    if parser.peek().is_none() {
        return Err(parser.error_here(CssParseErrorKind::Empty));
    }
    let name_at = parser.pos;
    let name = parser.ident().to_ascii_lowercase();
    let shape = if parser.peek() == Some(b'(') {
        parser.pos += 1;
        parser.skip_whitespace();
        match name.as_str() {
            "cubic-bezier" => parser.cubic_bezier()?,
            "steps" => parser.steps()?,
            "linear" => parser.linear()?,
            _ => return Err(error(CssParseErrorKind::UnknownName, name_at)),
        }
    } else {
        match name.as_str() {
            "linear" => CssShape::Linear,
            "ease" => CssShape::Ease,
            "ease-in" => CssShape::EaseIn,
            "ease-out" => CssShape::EaseOut,
            "ease-in-out" => CssShape::EaseInOut,
            "step-start" => CssShape::Steps {
                count: 1,
                position: StepPosition::Start,
            },
            "step-end" => CssShape::Steps {
                count: 1,
                position: StepPosition::End,
            },
            _ => return Err(error(CssParseErrorKind::UnknownName, name_at)),
        }
    };
    parser.skip_whitespace();
    if parser.peek().is_some() {
        return Err(parser.error_here(CssParseErrorKind::TrailingCharacters));
    }
    Ok(CssEasing { shape })
}

fn error(kind: CssParseErrorKind, position: usize) -> CssParseError {
    CssParseError { position, kind }
}

enum Separator {
    Comma(usize),
    Close(usize),
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }

    fn error_here(&self, kind: CssParseErrorKind) -> CssParseError {
        error(kind, self.pos)
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r' | b'\x0C')) {
            self.pos += 1;
        }
    }

    fn skip_while(&mut self, accept: impl Fn(u8) -> bool) -> usize {
        let start = self.pos;
        while self.peek().is_some_and(&accept) {
            self.pos += 1;
        }
        self.pos - start
    }

    fn ident(&mut self) -> &'a str {
        let start = self.pos;
        self.skip_while(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        &self.text[start..self.pos]
    }

    /// CSS の `<number-token>` の字句を読み、続く `%` の有無を返す。
    fn number_token(
        &mut self,
        allow_percent: bool,
    ) -> Result<(usize, &'a str, bool), CssParseError> {
        let start = self.pos;
        match self.peek() {
            None => return Err(self.error_here(CssParseErrorKind::UnclosedParenthesis)),
            Some(b',' | b')') => return Err(self.error_here(CssParseErrorKind::MissingArgument)),
            Some(_) => {}
        }
        if matches!(self.peek(), Some(b'+' | b'-')) {
            self.pos += 1;
        }
        let mut digits = self.skip_while(|b| b.is_ascii_digit());
        let bytes = self.text.as_bytes();
        if self.peek() == Some(b'.') && bytes.get(self.pos + 1).is_some_and(u8::is_ascii_digit) {
            self.pos += 1;
            digits += self.skip_while(|b| b.is_ascii_digit());
        }
        if digits == 0 {
            return Err(error(CssParseErrorKind::InvalidNumber, start));
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            let mark = self.pos;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            if self.skip_while(|b| b.is_ascii_digit()) == 0 {
                self.pos = mark;
            }
        }
        let token = &self.text[start..self.pos];
        let percent = allow_percent && self.peek() == Some(b'%');
        if percent {
            self.pos += 1;
        }
        if self.peek().is_some_and(|b| {
            b.is_ascii_alphanumeric() || matches!(b, b'.' | b'%' | b'_') || !b.is_ascii()
        }) {
            return Err(error(CssParseErrorKind::InvalidNumber, start));
        }
        Ok((start, token, percent))
    }

    fn number(&mut self, allow_percent: bool) -> Result<(usize, f64, bool), CssParseError> {
        let (start, token, percent) = self.number_token(allow_percent)?;
        let value: f64 = token
            .parse()
            .map_err(|_| error(CssParseErrorKind::InvalidNumber, start))?;
        if !value.is_finite() {
            return Err(error(CssParseErrorKind::NotFinite, start));
        }
        Ok((start, value, percent))
    }

    fn separator(&mut self) -> Result<Separator, CssParseError> {
        self.skip_whitespace();
        let at = self.pos;
        match self.peek() {
            None => Err(self.error_here(CssParseErrorKind::UnclosedParenthesis)),
            Some(b',') => {
                self.pos += 1;
                self.skip_whitespace();
                Ok(Separator::Comma(at))
            }
            Some(b')') => {
                self.pos += 1;
                Ok(Separator::Close(at))
            }
            Some(_) => Err(self.error_here(CssParseErrorKind::ExpectedComma)),
        }
    }

    fn cubic_bezier(&mut self) -> Result<CssShape, CssParseError> {
        let mut values = [0.0; 4];
        for (index, value) in values.iter_mut().enumerate() {
            let (at, number, _) = self.number(false)?;
            if index % 2 == 0 && !(0.0..=1.0).contains(&number) {
                return Err(error(CssParseErrorKind::BezierXOutOfRange, at));
            }
            *value = number;
            match self.separator()? {
                Separator::Comma(at) if index == 3 => {
                    return Err(error(CssParseErrorKind::ExtraArgument, at));
                }
                Separator::Close(at) if index < 3 => {
                    return Err(error(CssParseErrorKind::MissingArgument, at));
                }
                _ => {}
            }
        }
        let [x1, y1, x2, y2] = values;
        Ok(CssShape::CubicBezier { x1, y1, x2, y2 })
    }

    fn steps(&mut self) -> Result<CssShape, CssParseError> {
        let (count_at, token, _) = self.number_token(false)?;
        let count = token
            .parse::<u32>()
            .ok()
            .filter(|&count| count > 0)
            .ok_or(error(CssParseErrorKind::InvalidStepCount, count_at))?;
        let position = match self.separator()? {
            Separator::Close(_) => StepPosition::End,
            Separator::Comma(_) => {
                let word_at = self.pos;
                let position = match self.ident().to_ascii_lowercase().as_str() {
                    "jump-start" => StepPosition::JumpStart,
                    "jump-end" => StepPosition::JumpEnd,
                    "jump-none" => StepPosition::JumpNone,
                    "jump-both" => StepPosition::JumpBoth,
                    "start" => StepPosition::Start,
                    "end" => StepPosition::End,
                    "" if self.peek().is_none() => {
                        return Err(self.error_here(CssParseErrorKind::UnclosedParenthesis));
                    }
                    "" if matches!(self.peek(), Some(b',' | b')')) => {
                        return Err(self.error_here(CssParseErrorKind::MissingArgument));
                    }
                    _ => return Err(error(CssParseErrorKind::UnknownName, word_at)),
                };
                if let Separator::Comma(at) = self.separator()? {
                    return Err(error(CssParseErrorKind::ExtraArgument, at));
                }
                position
            }
        };
        if position == StepPosition::JumpNone && count < 2 {
            return Err(error(CssParseErrorKind::InvalidStepCount, count_at));
        }
        Ok(CssShape::Steps { count, position })
    }

    fn linear(&mut self) -> Result<CssShape, CssParseError> {
        let mut written = Vec::new();
        loop {
            if written.is_empty() && self.peek() == Some(b')') {
                return Err(self.error_here(CssParseErrorKind::TooFewStops));
            }
            let stop_at = self.pos;
            let mut output = None;
            let mut percents = Vec::with_capacity(2);
            loop {
                let (at, number, percent) = self.number(true)?;
                if percent && percents.len() < 2 {
                    percents.push(number);
                } else if !percent && output.is_none() {
                    output = Some(number);
                } else {
                    return Err(error(CssParseErrorKind::ExpectedComma, at));
                }
                self.skip_whitespace();
                if matches!(self.peek(), None | Some(b',' | b')')) {
                    break;
                }
            }
            let output = output.ok_or(error(CssParseErrorKind::MissingArgument, stop_at))?;
            written.push((output, percents));
            if let Separator::Close(at) = self.separator()? {
                if written.len() < 2 {
                    return Err(error(CssParseErrorKind::TooFewStops, at));
                }
                break;
            }
        }
        let raw: Vec<(f64, Option<f64>)> = written
            .into_iter()
            .flat_map(|(output, percents)| match percents[..] {
                [] => vec![(output, None)],
                [input] => vec![(output, Some(input))],
                _ => percents
                    .into_iter()
                    .map(|input| (output, Some(input)))
                    .collect(),
            })
            .collect();
        Ok(CssShape::LinearPoints(resolve_inputs(&raw)))
    }
}

/// CSS の点の列の作り方で、書かれていない入力と前より小さい入力を決める。
fn resolve_inputs(raw: &[(f64, Option<f64>)]) -> Vec<LinearStop> {
    let last = raw.len() - 1;
    let mut stops: Vec<LinearStop> = Vec::with_capacity(raw.len());
    let mut largest = f64::NEG_INFINITY;
    let mut last_known = 0;
    for (index, &(output, input)) in raw.iter().enumerate() {
        let input_percent = match input {
            Some(input) => input.max(largest),
            None if index == 0 => 0.0,
            None if index == last => largest.max(100.0),
            None => {
                stops.push(LinearStop {
                    output,
                    input_percent: 0.0,
                });
                continue;
            }
        };
        if index > last_known + 1 {
            let from = stops[last_known].input_percent;
            let span = (index - last_known) as f64;
            for (offset, stop) in stops[last_known + 1..].iter_mut().enumerate() {
                let t = (offset + 1) as f64 / span;
                // Each form is non-decreasing in `t` under rounding and never forms inf - inf:
                // across zero `input_percent - from` can overflow, and on one side of zero
                // the weighted sum can step down by an ulp.
                let filled = if from <= 0.0 && input_percent >= 0.0 {
                    from * (1.0 - t) + input_percent * t
                } else {
                    from + (input_percent - from) * t
                };
                stop.input_percent = filled.clamp(from, input_percent);
            }
        }
        largest = input_percent;
        last_known = index;
        stops.push(LinearStop {
            output,
            input_percent,
        });
    }
    stops
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
