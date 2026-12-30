//! Pattern types, `u32 is 1..=5`: a type of which only some values are allowed. The standard library has them in
//! `NonZero`, `NonNull` and the like.
use super::*;
use derust_traits::term::Primitive;

/// Numbers as the bits that stand for them in a type, both ends inclusive.
#[derive(Clone, Copy)]
struct Range {
    from: u128,
    to: u128,
}

impl<W: Door> TyParser<'_, '_, W> {
    /// `(type is pattern)`, behind its mark.
    pub(super) fn pattern_ty(&mut self) -> Res<Ty> {
        self.at += 1;
        self.expect(Kind::OpenParen)?;
        let of = self.ty()?;
        let is = self.ident()?;
        if self.sol.door.text(is) != "is" {
            return Err(Wrong::Syntax.into());
        }
        let ends = self.ends_of(of);
        // Which bits a number of this type has.
        let mask = ends.map_or(u128::MAX, |(_, mask)| mask);
        let mut ranges = Vec::new();
        self.ranges_in(of, ends.map(|ends| ends.0), mask, &mut ranges)?;
        self.expect(Kind::CloseParen)?;
        let Range { from, to } = in_one(ranges, mask).ok_or(Missing::PatternType)?;
        let text = self.sol.door.global().text(&format!("{from:x}-{to:x}"));
        Ok(self.sol.ty.mk(TermKind::Pattern(text), &[of]))
    }
    /// `1..=5 | 7..`, maybe as a macro got it: as one pattern.
    fn ranges_in(&mut self, of: Ty, ends: Option<Range>, mask: u128, ranges: &mut Vec<Range>) -> Res<()> {
        loop {
            if self.peek() == Kind::OpenNone && self.has_ranges_within() {
                self.at += 1;
                self.ranges_in(of, ends, mask, ranges)?;
                self.expect(Kind::CloseNone)?;
            } else {
                ranges.push(self.range_in(of, ends, mask)?);
            }
            if !self.eat(Kind::Or) {
                return Ok(());
            }
        }
    }
    /// Is what the brackets that open here have in them more than a number?
    fn has_ranges_within(&self) -> bool {
        let is_more = |at: u32| matches!(self.tape.kind(at), Kind::DotDot | Kind::DotDotEq | Kind::Or | Kind::Not);
        (self.at as u32 + 1..self.tape.close(self.at as u32)).any(is_more)
    }
    /// The least and the greatest value of a type of numbers, and the mask of its bits.
    fn ends_of(&self, of: Ty) -> Option<(Range, u128)> {
        match self.kind(of) {
            TyKind::Int(int) => {
                let mask = u128::MAX >> (128 - int.bits());
                let from = if int.signed() { 1 << (int.bits() - 1) } else { 0 };
                Some((Range { from, to: from.wrapping_sub(1) & mask }, mask))
            }
            _ if self.sol.ty.a.terms.kind(of) == TermKind::Primitive(Primitive::Char) => {
                Some((Range { from: 0, to: char::MAX as u128 }, u32::MAX as u128))
            }
            _ => None,
        }
    }
    /// `1..`, `..=5`, `7`, `!null`
    fn range_in(&mut self, of: Ty, ends: Option<Range>, mask: u128) -> Res<Range> {
        if self.eat(Kind::Not) {
            let null = self.ident()?;
            return match self.sol.door.text(null) {
                "null" => Ok(Range { from: 1, to: u128::MAX }),
                _ => Err(Wrong::Syntax.into()),
            };
        }
        let Some(ends) = ends else { return Err(Wrong::Syntax.into()) };
        let is_between = |kind| matches!(kind, Kind::DotDot | Kind::DotDotEq);
        let from = if is_between(self.peek()) {
            ends.from
        } else {
            self.number_in(of)? & mask
        };
        let includes_end = match self.peek() {
            Kind::DotDot => false,
            Kind::DotDotEq => true,
            _ => return Ok(Range { from, to: from }),
        };
        self.at += 1;
        if matches!(self.peek(), Kind::CloseParen | Kind::CloseNone | Kind::Or) {
            return Ok(Range { from, to: ends.to });
        }
        let to = self.number_in(of)?;
        let to = if includes_end { to } else { to.wrapping_sub(1) };
        Ok(Range { from, to: to & mask })
    }
    fn number_in(&mut self, of: Ty) -> Res<u128> {
        let end = self.end_of_constant(Unnamed::Argument);
        let value = self.constant_up_to(Some(of), end)?;
        let terms = &self.sol.ty.a.terms;
        let TermKind::Value(text) = terms.kind(value) else {
            return Err(Missing::PatternType.into());
        };
        let text = terms.global.text_of(text);
        let bits = text.split('/').next().unwrap_or_default();
        u128::from_str_radix(bits, 16).map_err(|_| Missing::PatternType.into())
    }
}

/// The ranges as one, on a circle: what goes on where another one ends is one with it.
fn in_one(mut ranges: Vec<Range>, mask: u128) -> Option<Range> {
    while ranges.len() > 1 {
        let pairs = (0..ranges.len()).flat_map(|a| (0..ranges.len()).map(move |b| (a, b)));
        let goes_on = |&(a, b): &(usize, usize)| a != b && ranges[a].to.wrapping_add(1) & mask == ranges[b].from;
        let mut pairs = pairs;
        let (a, b) = pairs.find(goes_on)?;
        ranges[a].to = ranges[b].to;
        ranges.remove(b);
    }
    ranges.pop()
}
