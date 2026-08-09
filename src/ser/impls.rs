use crate::private;
use crate::ser::{Fragment, Map, SeqFn, Serialize};
use alloc::borrow::{Cow, ToOwned};
use alloc::boxed::Box;
use alloc::collections::{btree_map, BTreeMap};
use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::str;
#[cfg(feature = "std")]
use std::collections::{hash_map, HashMap};
#[cfg(feature = "std")]
use std::hash::{BuildHasher, Hash};

impl Serialize for () {
    fn begin(&self) -> Fragment {
        Fragment::Null
    }
}

impl Serialize for bool {
    fn begin(&self) -> Fragment {
        Fragment::Bool(*self)
    }
}

impl Serialize for str {
    fn begin(&self) -> Fragment {
        Fragment::Str(Cow::Borrowed(self))
    }
}

impl Serialize for String {
    fn begin(&self) -> Fragment {
        Fragment::Str(Cow::Borrowed(self))
    }
}

macro_rules! unsigned {
    ($ty:ident) => {
        impl Serialize for $ty {
            fn begin(&self) -> Fragment {
                Fragment::U64(*self as u64)
            }
        }
    };
}
unsigned!(u8);
unsigned!(u16);
unsigned!(u32);
unsigned!(u64);
unsigned!(usize);

macro_rules! signed {
    ($ty:ident) => {
        impl Serialize for $ty {
            fn begin(&self) -> Fragment {
                Fragment::I64(*self as i64)
            }
        }
    };
}
signed!(i8);
signed!(i16);
signed!(i32);
signed!(i64);
signed!(isize);

macro_rules! float {
    ($ty:ident) => {
        impl Serialize for $ty {
            fn begin(&self) -> Fragment {
                Fragment::F64(*self as f64)
            }
        }
    };
}
float!(f32);
float!(f64);

impl<T> Serialize for &T
where
    T: ?Sized + Serialize,
{
    fn begin(&self) -> Fragment {
        (**self).begin()
    }
}

impl<T> Serialize for Box<T>
where
    T: ?Sized + Serialize,
{
    fn begin(&self) -> Fragment {
        (**self).begin()
    }
}

impl<T> Serialize for Option<T>
where
    T: Serialize,
{
    fn begin(&self) -> Fragment {
        match self {
            Some(some) => some.begin(),
            None => Fragment::Null,
        }
    }
}

impl<'a, T> Serialize for Cow<'a, T>
where
    T: ?Sized + ToOwned + Serialize,
{
    fn begin(&self) -> Fragment {
        (**self).begin()
    }
}

impl<A, B> Serialize for (A, B)
where
    A: Serialize,
    B: Serialize,
{
    fn begin(&self) -> Fragment {
        unsafe fn next<'a, A, B>(
            data: *const (),
            metadata: usize,
            lifetime: &'a (),
            state: usize,
        ) -> Option<&'a dyn Serialize>
        where
            A: Serialize + 'a,
            B: Serialize + 'a,
        {
            let data: &'a (A, B) = unsafe { &*(data as *const (A, B)) };
            let _ = metadata;
            let _ = lifetime;
            match state {
                0 => Some(&data.0),
                1 => Some(&data.1),
                _ => None,
            }
        }

        Fragment::SeqFn(unsafe { SeqFn::new(self, next::<A, B>) })
    }
}

impl<T> Serialize for [T]
where
    T: Serialize,
{
    fn begin(&self) -> Fragment {
        unsafe fn next<'a, T>(
            data: *const (),
            len: usize,
            lifetime: &'a (),
            state: usize,
        ) -> Option<&'a dyn Serialize>
        where
            T: Serialize + 'a,
        {
            let _ = lifetime;
            if state < len {
                let data = unsafe { &*((data as *const T).add(state)) };
                Some(data)
            } else {
                None
            }
        }

        Fragment::SeqFn(unsafe { SeqFn::new_slice(self, next::<T>) })
    }
}

impl<T, const N: usize> Serialize for [T; N]
where
    T: Serialize,
{
    fn begin(&self) -> Fragment {
        let slice: &[T] = self;
        Serialize::begin(slice)
    }
}

impl<T> Serialize for Vec<T>
where
    T: Serialize,
{
    fn begin(&self) -> Fragment {
        let slice: &[T] = self;
        Serialize::begin(slice)
    }
}

#[cfg(feature = "std")]
impl<K, V, H> Serialize for HashMap<K, V, H>
where
    K: Hash + Eq + ToString,
    V: Serialize,
    H: BuildHasher,
{
    fn begin(&self) -> Fragment {
        struct HashMapStream<'a, K: 'a, V: 'a>(hash_map::Iter<'a, K, V>);

        impl<'a, K, V> Map for HashMapStream<'a, K, V>
        where
            K: ToString,
            V: Serialize,
        {
            fn next(&mut self) -> Option<(Cow<str>, &dyn Serialize)> {
                let (k, v) = self.0.next()?;
                Some((Cow::Owned(k.to_string()), v as &dyn Serialize))
            }
        }

        Fragment::Map(Box::new(HashMapStream(self.iter())))
    }
}

impl<K, V> Serialize for BTreeMap<K, V>
where
    K: ToString,
    V: Serialize,
{
    fn begin(&self) -> Fragment {
        private::stream_btree_map(self)
    }
}

impl private {
    pub fn stream_btree_map<K, V>(map: &BTreeMap<K, V>) -> Fragment
    where
        K: ToString,
        V: Serialize,
    {
        struct BTreeMapStream<'a, K, V>(btree_map::Iter<'a, K, V>)
        where
            K: 'a,
            V: 'a;

        impl<'a, K, V> Map for BTreeMapStream<'a, K, V>
        where
            K: ToString,
            V: Serialize,
        {
            fn next(&mut self) -> Option<(Cow<str>, &dyn Serialize)> {
                let (k, v) = self.0.next()?;
                Some((Cow::Owned(k.to_string()), v as &dyn Serialize))
            }
        }

        Fragment::Map(Box::new(BTreeMapStream(map.iter())))
    }
}
