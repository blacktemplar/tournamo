//! An unsigned integer of a fixed number of 64-bit limbs, wider than the standard library's, see
//! [`Wide`].

use std::{
    cmp::Ordering,
    fmt::{self, Debug},
    ops::{Add, Shl, Sub},
};

use super::Weight;

/// An unsigned integer of `LIMBS` 64-bit limbs, as wide as the weights of a matching need.
///
/// Its arithmetic panics where the result does not fit, as the standard library's does with
/// debug assertions: adding beyond its width, subtracting below zero, shifting bits out of it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Wide<const LIMBS: usize>([u64; LIMBS]); // the least significant limb first

impl<const LIMBS: usize> Wide<LIMBS> {
    /// The number of bits it holds.
    pub const BITS: u32 = 64 * LIMBS as u32;

    /// The number of bits needed to write `self`: 0 for 0.
    pub fn bits(&self) -> u32 {
        self.0.iter().rposition(|&limb| limb != 0).map_or(0, |top| {
            64 * top as u32 + (64 - self.0[top].leading_zeros())
        })
    }

    /// `self << shift`, [`None`] if a bit set would be shifted out.
    pub fn checked_shl(self, shift: u32) -> Option<Self> {
        if self.bits() + shift > Self::BITS {
            return (self == Self::ZERO).then_some(self);
        }
        let (limbs, bits) = ((shift / 64) as usize, shift % 64);
        let mut result = [0; LIMBS];
        for i in (limbs..LIMBS).rev() {
            let from = i - limbs;
            result[i] = self.0[from] << bits;
            if bits > 0 && from > 0 {
                result[i] |= self.0[from - 1] >> (64 - bits);
            }
        }
        Some(Self(result))
    }

    /// `self - other`, [`None`] below zero.
    pub fn checked_sub(self, other: Self) -> Option<Self> {
        let mut result = [0; LIMBS];
        let mut borrow = false;
        for (i, limb) in result.iter_mut().enumerate() {
            let (difference, below) = self.0[i].overflowing_sub(other.0[i]);
            let (difference, below_again) = difference.overflowing_sub(u64::from(borrow));
            *limb = difference;
            borrow = below || below_again;
        }
        (!borrow).then_some(Self(result))
    }
}

impl<const LIMBS: usize> From<u64> for Wide<LIMBS> {
    fn from(value: u64) -> Self {
        let mut limbs = [0; LIMBS];
        limbs[0] = value;
        Self(limbs)
    }
}

impl<const LIMBS: usize> Ord for Wide<LIMBS> {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.iter().rev().cmp(other.0.iter().rev())
    }
}

impl<const LIMBS: usize> PartialOrd for Wide<LIMBS> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<const LIMBS: usize> Add for Wide<LIMBS> {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        self.checked_add(other).expect("the sum fits")
    }
}

impl<const LIMBS: usize> Sub for Wide<LIMBS> {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self.checked_sub(other)
            .expect("the difference is not negative")
    }
}

impl<const LIMBS: usize> Shl<u32> for Wide<LIMBS> {
    type Output = Self;

    fn shl(self, shift: u32) -> Self {
        self.checked_shl(shift).expect("no bit set is shifted out")
    }
}

impl<const LIMBS: usize> Weight for Wide<LIMBS> {
    const ZERO: Self = Self([0; LIMBS]);
    const ONE: Self = {
        let mut limbs = [0; LIMBS];
        limbs[0] = 1;
        Self(limbs)
    };

    fn checked_add(self, other: Self) -> Option<Self> {
        let mut result = [0; LIMBS];
        let mut carry = false;
        for (i, limb) in result.iter_mut().enumerate() {
            let (sum, over) = self.0[i].overflowing_add(other.0[i]);
            let (sum, over_again) = sum.overflowing_add(u64::from(carry));
            *limb = sum;
            carry = over || over_again;
        }
        (!carry).then_some(Self(result))
    }

    fn half(self) -> Self {
        let mut result = [0; LIMBS];
        for (i, limb) in result.iter_mut().enumerate() {
            *limb = self.0[i] >> 1;
            if let Some(&above) = self.0.get(i + 1) {
                *limb |= above << 63;
            }
        }
        Self(result)
    }
}

impl<const LIMBS: usize> Debug for Wide<LIMBS> {
    /// In hexadecimal, without leading zeros.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut limbs = self.0.iter().rev().skip_while(|&&limb| limb == 0);
        match limbs.next() {
            None => write!(f, "0x0"),
            Some(top) => {
                write!(f, "{top:#x}")?;
                limbs.try_for_each(|limb| write!(f, "{limb:016x}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    use super::*;

    type W = Wide<2>;

    /// The value of `w` as a `u128`.
    fn value(w: W) -> u128 {
        u128::from(w.0[0]) | u128::from(w.0[1]) << 64
    }

    /// `value` as a `W`.
    fn of(value: u128) -> W {
        Wide([value as u64, (value >> 64) as u64])
    }

    const SAMPLES: [u128; 9] = [
        0,
        1,
        2,
        u64::MAX as u128,
        1 << 64,
        (1 << 64) + 1,
        0x1234_5678_9abc_def0_0fed_cba9_8765_4321,
        u128::MAX - 1,
        u128::MAX,
    ];

    #[test]
    fn computes_as_a_u128_does() {
        for a in SAMPLES {
            assert_eq!(value(W::from(a as u64)), u128::from(a as u64));
            assert_eq!(value(of(a).half()), a / 2);
            assert_eq!(of(a).bits(), 128 - a.leading_zeros());
            for shift in [0, 1, 7, 63, 64, 65, 127, 128] {
                let expected = (shift < 128 && a.leading_zeros() >= shift).then(|| a << shift);
                let expected = expected.or((a == 0).then_some(0));
                assert_eq!(
                    of(a).checked_shl(shift).map(value),
                    expected,
                    "{a} << {shift}"
                );
            }
            for b in SAMPLES {
                assert_eq!(of(a).cmp(&of(b)), a.cmp(&b), "{a} <=> {b}");
                assert_eq!(of(a).checked_add(of(b)).map(value), a.checked_add(b));
                assert_eq!(of(a).checked_sub(of(b)).map(value), a.checked_sub(b));
            }
        }
    }

    #[test]
    #[should_panic(expected = "the sum fits")]
    #[cfg_attr(target_arch = "wasm32", ignore = "a panic aborts in wasm")]
    fn panics_on_a_sum_too_large() {
        let _ = of(u128::MAX) + W::ONE;
    }

    #[test]
    #[should_panic(expected = "no bit set is shifted out")]
    #[cfg_attr(target_arch = "wasm32", ignore = "a panic aborts in wasm")]
    fn panics_on_shifting_bits_out() {
        let _ = of(1 << 100) << 28;
    }

    #[test]
    fn writes_itself_in_hexadecimal() {
        assert_eq!(format!("{:?}", W::ZERO), "0x0");
        assert_eq!(format!("{:?}", of(0xab)), "0xab");
        assert_eq!(format!("{:?}", of(1 << 64 | 0xab)), "0x100000000000000ab");
    }
}
