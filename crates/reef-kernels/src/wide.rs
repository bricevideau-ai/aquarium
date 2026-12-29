//! Several numbers worked on at once, written so that the compiler turns each operation into one
//! instruction for all of them. Every number goes through the same operations, in the same order, as
//! it would alone, so results are the same to the last bit whatever the processor offers.

use core::array::from_fn;
use core::ops::{Add, Div, Mul, Sub};

/// `N` numbers side by side.
#[derive(Clone, Copy, Debug, PartialEq)]
#[repr(transparent)]
pub struct Wide<T, const N: usize>(pub [T; N]);

macro_rules! each {
    ($op:ident, $f:ident) => {
        impl<T: Copy + $op<Output = T>, const N: usize> $op for Wide<T, N> {
            type Output = Self;
            #[inline(always)]
            fn $f(self, o: Self) -> Self {
                Self(from_fn(|i| self.0[i].$f(o.0[i])))
            }
        }
    };
}
each!(Add, add);
each!(Sub, sub);
each!(Mul, mul);
each!(Div, div);

impl<T: Copy, const N: usize> Wide<T, N> {
    /// The same number `N` times.
    #[inline(always)]
    pub fn all(v: T) -> Self {
        Self([v; N])
    }

    /// The first `N` numbers of `from`.
    #[inline(always)]
    pub fn load(from: &[T]) -> Self {
        let from = &from[..N];
        Self(from_fn(|i| from[i]))
    }

    #[inline(always)]
    pub fn map(self, f: impl Fn(T) -> T) -> Self {
        Self(from_fn(|i| f(self.0[i])))
    }
}

/// Defines a function twice, for any processor and for those with 256-bit instructions (AVX2), and
/// calls the one that fits the processor it runs on.
#[macro_export]
macro_rules! for_this_processor {
    ($(#[$meta:meta])* $vis:vis fn $name:ident $([$($gen:tt)*])? ($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)? $body:block) => {
        $(#[$meta])*
        #[allow(clippy::too_many_arguments)]
        $vis fn $name $(<$($gen)*>)? ($($arg: $ty),*) $(-> $ret)? {
            #[inline(always)]
            #[allow(clippy::too_many_arguments)]
            fn plain $(<$($gen)*>)? ($($arg: $ty),*) $(-> $ret)? $body

            #[cfg(all(feature = "std", target_arch = "x86_64"))]
            {
                #[target_feature(enable = "avx2")]
                #[allow(clippy::too_many_arguments)]
                fn avx2 $(<$($gen)*>)? ($($arg: $ty),*) $(-> $ret)? {
                    plain($($arg),*)
                }
                if std::is_x86_feature_detected!("avx2") {
                    // SAFETY: the processor has just been found to have these instructions
                    return unsafe { avx2($($arg),*) };
                }
            }
            plain($($arg),*)
        }
    };
}
