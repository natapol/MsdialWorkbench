//! Binary searches with the exact semantics of `CompMs.Common.Utility.SearchCollection`.

use std::cmp::Ordering;

/// The first index in `start..end` whose element does not compare below `value`
/// (`SearchCollection.LowerBound`). Like the C#, it assumes the range is sorted and does not
/// check: on unsorted data it returns whatever the bisection reaches.
pub fn lower_bound<T, U>(items: &[T], value: U, start: usize, end: usize, compare: impl Fn(&T, &U) -> Ordering) -> usize {
    let (mut lo, mut hi) = (start, end);
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if compare(&items[mid], &value) == Ordering::Less {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The first index in `start..end` whose element compares above `value`
/// (`SearchCollection.UpperBound`).
pub fn upper_bound<T, U>(items: &[T], value: U, start: usize, end: usize, compare: impl Fn(&T, &U) -> Ordering) -> usize {
    let (mut lo, mut hi) = (start, end);
    while lo < hi {
        let mid = (lo + hi) >> 1;
        if compare(&items[mid], &value) == Ordering::Greater {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    lo
}

/// `double.CompareTo(double)`: a total order in which NaN is below every number and equal to itself.
pub fn compare_f64(a: f64, b: f64) -> Ordering {
    match (a.is_nan(), b.is_nan()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => a.partial_cmp(&b).unwrap_or(Ordering::Equal),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_on_sorted_data() {
        let v = [1.0, 2.0, 2.0, 3.0];
        let cmp = |a: &f64, b: &f64| compare_f64(*a, *b);
        assert_eq!(lower_bound(&v, 2.0, 0, v.len(), cmp), 1);
        assert_eq!(upper_bound(&v, 2.0, 0, v.len(), cmp), 3);
        assert_eq!(lower_bound(&v, 0.0, 0, v.len(), cmp), 0);
        assert_eq!(upper_bound(&v, 9.0, 0, v.len(), cmp), 4);
    }

    #[test]
    fn nan_is_below_everything() {
        assert_eq!(compare_f64(f64::NAN, -1e300), Ordering::Less);
        assert_eq!(compare_f64(f64::NAN, f64::NAN), Ordering::Equal);
    }
}
