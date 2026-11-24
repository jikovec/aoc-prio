//! Checked integer arithmetic, finite enumeration, and half-open intervals.

use std::num::NonZeroU64;
use std::ops::Range;

/// Returns the greatest common divisor, with `gcd(0, 0) == 0`.
///
/// Euclid's algorithm takes logarithmically many remainder operations.
pub fn gcd(mut a: u64, mut b: u64) -> u64 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// Returns the least common multiple, or `None` if it exceeds `u64::MAX`.
///
/// An operand of zero always yields zero. Takes one [`gcd`] call.
pub fn checked_lcm(a: u64, b: u64) -> Option<u64> {
    if a == 0 || b == 0 {
        Some(0)
    } else {
        (a / gcd(a, b)).checked_mul(b)
    }
}

/// Returns the least nonnegative residue of a signed value.
pub fn modulo(value: i64, modulus: NonZeroU64) -> u64 {
    i128::from(value).rem_euclid(i128::from(modulus.get())) as u64
}

/// Adds two values modulo the given nonzero modulus, without intermediate overflow.
pub fn add_mod(a: u64, b: u64, modulus: NonZeroU64) -> u64 {
    ((u128::from(a) + u128::from(b)) % u128::from(modulus.get())) as u64
}

/// Multiplies two values modulo the given nonzero modulus, without intermediate overflow.
pub fn mul_mod(a: u64, b: u64, modulus: NonZeroU64) -> u64 {
    ((u128::from(a) * u128::from(b)) % u128::from(modulus.get())) as u64
}

/// Raises a base to an exponent modulo the given nonzero modulus.
///
/// Uses O(log exponent) modular multiplications. Exponent zero yields
/// `1 % modulus`, including for a base of zero.
pub fn pow_mod(mut base: u64, mut exponent: u64, modulus: NonZeroU64) -> u64 {
    let mut result = 1 % modulus;
    base %= modulus;
    while exponent != 0 {
        if exponent & 1 == 1 {
            result = mul_mod(result, base, modulus);
        }
        exponent >>= 1;
        if exponent != 0 {
            base = mul_mod(base, base, modulus);
        }
    }
    result
}

/// Returns `n!`, or `None` when it exceeds `u64::MAX`.
///
/// Zero has factorial one. The O(n) loop stops at the first overflowing product.
pub fn checked_factorial(n: u32) -> Option<u64> {
    (2..=u64::from(n)).try_fold(1_u64, u64::checked_mul)
}

/// Returns `n` choose `k`, or `None` when it exceeds `u64::MAX`.
///
/// Returns zero for `k > n` and one for `k == 0`. Takes O(min(k, n-k))
/// steps with constant space, stopping early on overflow.
///
/// ```
/// use aoc_rust::math::checked_binomial;
/// assert_eq!(checked_binomial(8, 3), Some(56));
/// ```
pub fn checked_binomial(n: u64, k: u64) -> Option<u64> {
    if k > n {
        return Some(0);
    }
    let k = k.min(n - k);
    (1..=k).try_fold(1_u64, |previous, i| {
        let next = u128::from(previous) * u128::from(n - k + i) / u128::from(i);
        u64::try_from(next).ok()
    })
}

/// Advances to the next lexicographic permutation in O(n) time and O(1) space.
///
/// Returns `false` and preserves the slice at the last arrangement, including
/// for slices of length zero or one. Repeated values follow ordinary ordering.
pub fn next_permutation<T: Ord>(values: &mut [T]) -> bool {
    let Some(pivot) = values.windows(2).rposition(|pair| pair[0] < pair[1]) else {
        return false;
    };
    let successor = (pivot + 1..values.len())
        .rfind(|&index| values[index] > values[pivot])
        .expect("a rising pair has a successor");
    values.swap(pivot, successor);
    values[pivot + 1..].reverse();
    true
}

/// Yields sorted, distinct lexicographic arrangements of the input multiset.
///
/// An empty input yields one empty arrangement. Sorting takes O(n log n)
/// comparisons and each output takes O(n) work and one cloned vector.
pub fn permutations<T: Ord + Clone>(mut values: Vec<T>) -> impl Iterator<Item = Vec<T>> {
    values.sort_unstable();
    let mut current = Some(values);
    std::iter::from_fn(move || {
        let values = current.as_mut()?;
        let result = values.clone();
        if !next_permutation(values) {
            current = None;
        }
        Some(result)
    })
}

/// Yields index combinations from `0..n`, in lexicographic order.
///
/// `k == 0` yields one empty choice. `k > n` yields nothing. Each item
/// takes O(k) time and has O(k) size. The iterator stores one choice.
pub fn combinations(n: usize, k: usize) -> impl Iterator<Item = Vec<usize>> {
    let mut current = (k <= n).then(|| (0..k).collect::<Vec<_>>());
    std::iter::from_fn(move || {
        let choice = current.as_mut()?;
        let result = choice.clone();
        if let Some(index) = (0..k).rfind(|&index| choice[index] < n - k + index) {
            choice[index] += 1;
            for i in index + 1..k {
                choice[i] = choice[i - 1] + 1;
            }
        } else {
            current = None;
        }
        Some(result)
    })
}

/// Returns the nonempty intersection of two half-open intervals.
///
/// Empty or reversed inputs, and intervals that only touch, yield `None`.
pub fn intersection(a: Range<i64>, b: Range<i64>) -> Option<Range<i64>> {
    let start = a.start.max(b.start);
    let end = a.end.min(b.end);
    (start < end).then_some(start..end)
}

/// Produces the sorted union of half-open intervals in O(n log n) time.
///
/// Drops empty or reversed ranges and coalesces overlaps and touching bounds.
pub fn merge_intervals(ranges: impl IntoIterator<Item = Range<i64>>) -> Vec<Range<i64>> {
    let mut ranges: Vec<_> = ranges
        .into_iter()
        .filter(|range| !range.is_empty())
        .collect();
    ranges.sort_unstable_by_key(|range| range.start);
    let mut union: Vec<Range<i64>> = Vec::new();
    for range in ranges {
        if let Some(last) = union.last_mut()
            && range.start <= last.end
        {
            last.end = last.end.max(range.end);
        } else {
            union.push(range);
        }
    }
    union
}
