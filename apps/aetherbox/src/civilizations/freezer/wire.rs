//! Private, little-endian frames. A decoder cannot allocate a declared
//! collection until its minimum wire length and memory budget both fit.
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub(crate) trait Wire: Sized {
    fn put(&self, out: &mut Vec<u8>);
    fn get(r: &mut Reader<'_>) -> Option<Self>;
}

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    left: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self::with_budget(bytes, 256 * 1024 * 1024)
    }

    pub(crate) fn with_budget(bytes: &'a [u8], left: usize) -> Self {
        Self { bytes, left }
    }

    pub(crate) fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let head = self.bytes.get(..n)?;
        self.bytes = &self.bytes[n..];
        Some(head)
    }

    pub(crate) fn blob(&mut self, max: usize) -> Option<&'a [u8]> {
        let n = u32::get(self)? as usize;
        (n <= max).then_some(())?;
        self.take(n)
    }

    pub(crate) fn finished(&self) -> bool {
        self.bytes.is_empty()
    }

    fn count<T>(&mut self, overhead: usize) -> Option<usize> {
        let count = u32::get(self)? as usize;
        // All repeated types consume at least one byte, including Option.
        (count <= self.bytes.len()).then_some(())?;
        let unit = std::mem::size_of::<T>().checked_add(overhead)?;
        self.left = self.left.checked_sub(unit.checked_mul(count)?)?;
        Some(count)
    }
}

macro_rules! number {
    ($($t:ty),+) => {
        $(impl Wire for $t {
            fn put(&self, out: &mut Vec<u8>) { out.extend_from_slice(&self.to_le_bytes()); }
            fn get(r: &mut Reader<'_>) -> Option<Self> {
                Some(Self::from_le_bytes(r.take(std::mem::size_of::<Self>())?.try_into().ok()?))
            }
        })+
    };
}
number!(u8, u16, u32, u64, i8, i32);

impl Wire for f32 {
    fn put(&self, out: &mut Vec<u8>) {
        self.to_bits().put(out);
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        let value = Self::from_bits(u32::get(r)?);
        value.is_finite().then_some(value)
    }
}

impl Wire for usize {
    fn put(&self, out: &mut Vec<u8>) {
        (*self as u64).put(out);
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        Self::try_from(u64::get(r)?).ok()
    }
}
impl Wire for bool {
    fn put(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        match u8::get(r)? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }
}
impl<T: Wire> Wire for Option<T> {
    fn put(&self, out: &mut Vec<u8>) {
        self.is_some().put(out);
        if let Some(v) = self {
            v.put(out);
        }
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        if bool::get(r)? {
            Some(Some(T::get(r)?))
        } else {
            Some(None)
        }
    }
}
impl<A: Wire, B: Wire> Wire for (A, B) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        Some((A::get(r)?, B::get(r)?))
    }
}
impl<A: Wire, B: Wire, C: Wire> Wire for (A, B, C) {
    fn put(&self, out: &mut Vec<u8>) {
        self.0.put(out);
        self.1.put(out);
        self.2.put(out);
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        Some((A::get(r)?, B::get(r)?, C::get(r)?))
    }
}
impl<T: Wire + Copy + Default, const N: usize> Wire for [T; N] {
    fn put(&self, out: &mut Vec<u8>) {
        for value in self {
            value.put(out);
        }
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        let mut values = [T::default(); N];
        for slot in &mut values {
            *slot = T::get(r)?;
        }
        Some(values)
    }
}
impl<T: Wire> Wire for Vec<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        for value in self {
            value.put(out);
        }
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        let n = r.count::<T>(0)?;
        let mut values = Self::new();
        values.try_reserve_exact(n).ok()?;
        for _ in 0..n {
            values.push(T::get(r)?);
        }
        Some(values)
    }
}
impl<T: Wire> Wire for VecDeque<T> {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        for value in self {
            value.put(out);
        }
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        Some(Vec::<T>::get(r)?.into())
    }
}
impl<K: Wire + Ord, V: Wire> Wire for BTreeMap<K, V> {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        for (k, v) in self {
            k.put(out);
            v.put(out);
        }
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        let n = r.count::<(K, V)>(48)?;
        let mut values = Self::new();
        for _ in 0..n {
            let k = K::get(r)?;
            if values
                .last_key_value()
                .is_some_and(|(prior, _)| prior >= &k)
            {
                return None;
            }
            values.insert(k, V::get(r)?);
        }
        Some(values)
    }
}
impl<K: Wire + Ord> Wire for BTreeSet<K> {
    fn put(&self, out: &mut Vec<u8>) {
        (self.len() as u32).put(out);
        for k in self {
            k.put(out);
        }
    }
    fn get(r: &mut Reader<'_>) -> Option<Self> {
        let n = r.count::<K>(48)?;
        let mut values = Self::new();
        for _ in 0..n {
            let k = K::get(r)?;
            if values.last().is_some_and(|prior| prior >= &k) {
                return None;
            }
            values.insert(k);
        }
        Some(values)
    }
}

// Both directions share the same field order. Exhaustive destructuring
// makes adding a field or a variant without updating the schema an error.
macro_rules! fields {
    ($ty:ty { $($field:ident),+ $(,)? }) => {
        impl $crate::civilizations::freezer::Wire for $ty {
            fn put(&self, out:&mut Vec<u8>) {
                let Self { $($field),+ } = self;
                $($crate::civilizations::freezer::Wire::put($field,out);)+
            }
            fn get(r:&mut $crate::civilizations::freezer::Reader<'_>)->Option<Self> {
                Some(Self { $($field:$crate::civilizations::freezer::Wire::get(r)?),+ })
            }
        }
    };
}
macro_rules! variants {
    ($ty:ty { $($id:literal => $case:ident $({ $($field:ident),+ })?),+ $(,)? }) => {
        impl $crate::civilizations::freezer::Wire for $ty {
            fn put(&self,out:&mut Vec<u8>) {
                match self {
                    $(Self::$case $({$($field),+})? => {
                        out.push($id);
                        $($($crate::civilizations::freezer::Wire::put($field,out);)+)?
                    })+
                }
            }
            fn get(r:&mut $crate::civilizations::freezer::Reader<'_>)->Option<Self> {
                let id:u8 = $crate::civilizations::freezer::Wire::get(r)?;
                Some(match id {
                    $($id => Self::$case $({ $($field:$crate::civilizations::freezer::Wire::get(r)?),+ })?,)+
                    _ => return None,
                })
            }
        }
    };
}
pub(crate) use {fields, variants};
