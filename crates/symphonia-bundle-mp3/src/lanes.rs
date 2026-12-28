// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Eight samples that go through the same calculation together.
//!
//! The calculations are written once, for any `Eight`. Processors with AVX2 do them with `Avx2`, all
//! others with `Lanes`. Both have the same result to the last bit.
//!
//! All unsafe code of this crate is in this file. The compiler does not find the instructions for
//! eight samples by itself in calculations of this size, and there is no safe way to ask for ones
//! that not every processor has.

use core::ops::{Add, Mul, Neg, Sub};

/// Eight samples. An operation is done to each of them.
pub trait Eight:
    Copy
    + Add<Output = Self>
    + Sub<Output = Self>
    + Mul<Output = Self>
    + Mul<f32, Output = Self>
    + Neg<Output = Self>
{
    /// Shows that this processor has the instructions.
    type Proof: Copy;

    fn load(proof: Self::Proof, samples: &[f32; 8]) -> Self;

    fn store(self, samples: &mut [f32; 8]);

    /// The last sample first.
    #[cfg(feature = "mp3")]
    fn reversed(self) -> Self;

    /// Makes columns of rows.
    fn transposed(rows: [Self; 8]) -> [Self; 8];

    #[inline(always)]
    fn zero(proof: Self::Proof) -> Self {
        Self::load(proof, &[0.0; 8])
    }
}

/// Eight samples for any processor.
#[derive(Clone, Copy)]
pub struct Lanes([f32; 8]);

impl Lanes {
    #[inline(always)]
    fn with(mut self, other: Self, f: impl Fn(f32, f32) -> f32) -> Self {
        for (a, b) in self.0.iter_mut().zip(other.0) {
            *a = f(*a, b);
        }
        self
    }
}

impl Add for Lanes {
    type Output = Self;

    #[inline(always)]
    fn add(self, other: Self) -> Self {
        self.with(other, |a, b| a + b)
    }
}

impl Sub for Lanes {
    type Output = Self;

    #[inline(always)]
    fn sub(self, other: Self) -> Self {
        self.with(other, |a, b| a - b)
    }
}

impl Mul for Lanes {
    type Output = Self;

    #[inline(always)]
    fn mul(self, other: Self) -> Self {
        self.with(other, |a, b| a * b)
    }
}

impl Mul<f32> for Lanes {
    type Output = Self;

    #[inline(always)]
    fn mul(self, factor: f32) -> Self {
        self * Lanes([factor; 8])
    }
}

impl Neg for Lanes {
    type Output = Self;

    #[inline(always)]
    fn neg(self) -> Self {
        Lanes(self.0.map(|a| -a))
    }
}

impl Eight for Lanes {
    type Proof = ();

    #[inline(always)]
    fn load((): (), samples: &[f32; 8]) -> Self {
        Lanes(*samples)
    }

    #[inline(always)]
    fn store(self, samples: &mut [f32; 8]) {
        *samples = self.0;
    }

    #[inline(always)]
    #[cfg(feature = "mp3")]
    fn reversed(mut self) -> Self {
        self.0.reverse();
        self
    }

    #[inline(always)]
    fn transposed(rows: [Self; 8]) -> [Self; 8] {
        core::array::from_fn(|i| Lanes(core::array::from_fn(|j| rows[j].0[i])))
    }
}

#[cfg(target_arch = "x86_64")]
pub use avx2::{Avx2, HasAvx2};

#[cfg(target_arch = "x86_64")]
mod avx2 {
    use super::*;
    use core::arch::x86_64::*;

    /// This processor has AVX2, and what the functions of `compiled_for_processor` are compiled for.
    #[derive(Clone, Copy)]
    pub struct HasAvx2(());

    impl HasAvx2 {
        #[inline(always)]
        pub fn detect() -> Option<Self> {
            let has_all = is_x86_feature_detected!("avx2")
                && is_x86_feature_detected!("bmi1")
                && is_x86_feature_detected!("bmi2")
                && is_x86_feature_detected!("lzcnt");

            has_all.then_some(HasAvx2(()))
        }
    }

    /// Eight samples in one register. There is no other way to make the first of them than `load`,
    /// which takes a `HasAvx2`. So whoever has a value of this type may use AVX2.
    #[derive(Clone, Copy)]
    pub struct Avx2(__m256);

    impl Add for Avx2 {
        type Output = Self;

        #[inline(always)]
        fn add(self, other: Self) -> Self {
            // SAFETY: a value of this type shows that the processor has AVX2.
            Avx2(unsafe { _mm256_add_ps(self.0, other.0) })
        }
    }

    impl Sub for Avx2 {
        type Output = Self;

        #[inline(always)]
        fn sub(self, other: Self) -> Self {
            // SAFETY: a value of this type shows that the processor has AVX2.
            Avx2(unsafe { _mm256_sub_ps(self.0, other.0) })
        }
    }

    impl Mul for Avx2 {
        type Output = Self;

        #[inline(always)]
        fn mul(self, other: Self) -> Self {
            // SAFETY: a value of this type shows that the processor has AVX2.
            Avx2(unsafe { _mm256_mul_ps(self.0, other.0) })
        }
    }

    impl Mul<f32> for Avx2 {
        type Output = Self;

        #[inline(always)]
        fn mul(self, factor: f32) -> Self {
            // SAFETY: a value of this type shows that the processor has AVX2.
            self * Avx2(unsafe { _mm256_set1_ps(factor) })
        }
    }

    impl Neg for Avx2 {
        type Output = Self;

        #[inline(always)]
        fn neg(self) -> Self {
            // SAFETY: a value of this type shows that the processor has AVX2.
            Avx2(unsafe { _mm256_xor_ps(self.0, _mm256_set1_ps(-0.0)) })
        }
    }

    impl Eight for Avx2 {
        type Proof = HasAvx2;

        #[inline(always)]
        fn load(_: HasAvx2, samples: &[f32; 8]) -> Self {
            // SAFETY: the processor has AVX2, and there are eight samples behind the pointer.
            Avx2(unsafe { _mm256_loadu_ps(samples.as_ptr()) })
        }

        #[inline(always)]
        fn store(self, samples: &mut [f32; 8]) {
            // SAFETY: a value of this type shows that the processor has AVX2, and there is room for
            // eight samples behind the pointer.
            unsafe { _mm256_storeu_ps(samples.as_mut_ptr(), self.0) }
        }

        #[inline(always)]
        #[cfg(feature = "mp3")]
        fn reversed(self) -> Self {
            // SAFETY: a value of this type shows that the processor has AVX2.
            Avx2(unsafe {
                _mm256_permutevar8x32_ps(self.0, _mm256_setr_epi32(7, 6, 5, 4, 3, 2, 1, 0))
            })
        }

        #[inline(always)]
        fn transposed(rows: [Self; 8]) -> [Self; 8] {
            let [r0, r1, r2, r3, r4, r5, r6, r7] = rows.map(|row| row.0);

            // SAFETY: a value of this type shows that the processor has AVX2.
            let columns = unsafe {
                // Pairs of two rows, then fours of four rows, in both halves of the registers.
                let (a0, a1) = (_mm256_unpacklo_ps(r0, r1), _mm256_unpackhi_ps(r0, r1));
                let (a2, a3) = (_mm256_unpacklo_ps(r2, r3), _mm256_unpackhi_ps(r2, r3));
                let (a4, a5) = (_mm256_unpacklo_ps(r4, r5), _mm256_unpackhi_ps(r4, r5));
                let (a6, a7) = (_mm256_unpacklo_ps(r6, r7), _mm256_unpackhi_ps(r6, r7));

                let (b0, b1) =
                    (_mm256_shuffle_ps::<0x44>(a0, a2), _mm256_shuffle_ps::<0xee>(a0, a2));
                let (b2, b3) =
                    (_mm256_shuffle_ps::<0x44>(a1, a3), _mm256_shuffle_ps::<0xee>(a1, a3));
                let (b4, b5) =
                    (_mm256_shuffle_ps::<0x44>(a4, a6), _mm256_shuffle_ps::<0xee>(a4, a6));
                let (b6, b7) =
                    (_mm256_shuffle_ps::<0x44>(a5, a7), _mm256_shuffle_ps::<0xee>(a5, a7));

                // The first halves, then the second ones.
                [
                    _mm256_permute2f128_ps::<0x20>(b0, b4),
                    _mm256_permute2f128_ps::<0x20>(b1, b5),
                    _mm256_permute2f128_ps::<0x20>(b2, b6),
                    _mm256_permute2f128_ps::<0x20>(b3, b7),
                    _mm256_permute2f128_ps::<0x31>(b0, b4),
                    _mm256_permute2f128_ps::<0x31>(b1, b5),
                    _mm256_permute2f128_ps::<0x31>(b2, b6),
                    _mm256_permute2f128_ps::<0x31>(b3, b7),
                ]
            };

            columns.map(Avx2)
        }
    }
}

/// Defines a function that calls another one, which is `#[inline(always)]`, with the `Eight` that
/// suits the processor. For processors with AVX2 it is compiled with the instructions that these
/// have.
macro_rules! compiled_for_processor {
    ($(#[$doc:meta])* $vis:vis fn $name:ident($($arg:ident: $type:ty),* $(,)?) $(-> $result:ty)? = $generic:ident;) => {
        $(#[$doc])*
        $vis fn $name($($arg: $type),*) $(-> $result)? {
            #[cfg(target_arch = "x86_64")]
            {
                #[target_feature(enable = "avx2,bmi1,bmi2,lzcnt")]
                fn recent(has: $crate::lanes::HasAvx2, $($arg: $type),*) $(-> $result)? {
                    $generic::<$crate::lanes::Avx2>(has, $($arg),*)
                }

                if let Some(has) = $crate::lanes::HasAvx2::detect() {
                    // SAFETY: the processor has every feature that the function is compiled for.
                    return unsafe { recent(has, $($arg),*) };
                }
            }

            $generic::<$crate::lanes::Lanes>((), $($arg),*)
        }
    };
}
pub(crate) use compiled_for_processor;

/// Checks a function with every `Eight` that this processor can use.
#[cfg(test)]
macro_rules! with_every_eight {
    ($function:ident) => {
        $function::<$crate::lanes::Lanes>(());

        #[cfg(target_arch = "x86_64")]
        if let Some(has) = $crate::lanes::HasAvx2::detect() {
            $function::<$crate::lanes::Avx2>(has);
        }
    };
}
#[cfg(test)]
pub(crate) use with_every_eight;

#[cfg(test)]
mod tests {
    use super::*;

    fn check<V: Eight>(proof: V::Proof) {
        let a: [f32; 8] = [1.5, -2.0, 0.0, 4.25, -0.1, 6.0, 1e-30, 8.0];
        let b: [f32; 8] = [0.3, 7.0, -3.0, 0.5, -0.0, 1e20, 2.0, -8.0];
        let (x, y) = (V::load(proof, &a), V::load(proof, &b));

        let check = |result: V, expected: fn(f32, f32) -> f32| {
            let mut samples = [0.0; 8];
            result.store(&mut samples);
            for i in 0..8 {
                assert_eq!(samples[i].to_bits(), expected(a[i], b[i]).to_bits(), "{i}");
            }
        };

        check(x + y, |a, b| a + b);
        check(x - y, |a, b| a - b);
        check(x * y, |a, b| a * b);
        check(x * 0.7, |a, _| a * 0.7);
        check(-x, |a, _| -a);
        check(V::zero(proof), |_, _| 0.0);

        #[cfg(feature = "mp3")]
        {
            let mut reversed = [0.0; 8];
            x.reversed().store(&mut reversed);
            reversed.reverse();
            assert_eq!(reversed, a);
        }

        let rows: [[f32; 8]; 8] =
            core::array::from_fn(|i| core::array::from_fn(|j| (8 * i + j) as f32));
        for (i, column) in V::transposed(rows.map(|row| V::load(proof, &row))).iter().enumerate() {
            let mut samples = [0.0; 8];
            column.store(&mut samples);
            assert_eq!(samples, rows.map(|row| row[i]));
        }
    }

    #[test]
    fn every_eight_does_the_same() {
        with_every_eight!(check);
    }
}
