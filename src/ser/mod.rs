//! Serialization traits.
//!
//! Serialization in miniserde works by traversing an input object and
//! decomposing it iteratively into a stream of fragments.
//!
//! ## Serializing a primitive
//!
//! ```rust
//! use miniserde::ser::{Fragment, Serialize};
//!
//! // The data structure that we want to serialize as a primitive.
//! struct MyBoolean(bool);
//!
//! impl Serialize for MyBoolean {
//!     fn begin(&self) -> Fragment {
//!         Fragment::Bool(self.0)
//!     }
//! }
//! ```
//!
//! An exact JSON number can be emitted by supplying its already formatted
//! JSON number lexeme. `RawNumber::new` validates the JSON number grammar
//! before the value can be serialized.
//!
//! ```rust
//! use miniserde::ser::{Fragment, RawNumber, Serialize};
//!
//! struct ExactNumber(String);
//!
//! impl Serialize for ExactNumber {
//!     fn begin(&self) -> Fragment {
//!         Fragment::Number(RawNumber::new(&self.0).unwrap())
//!     }
//! }
//! ```
//!
//! ## Serializing a sequence
//!
//! ```rust
//! use miniserde::ser::{Fragment, Seq, Serialize};
//!
//! // Some custom sequence type that we want to serialize.
//! struct MyVec<T>(Vec<T>);
//!
//! impl<T> Serialize for MyVec<T>
//! where
//!     T: Serialize,
//! {
//!     fn begin(&self) -> Fragment {
//!         Fragment::Seq(Box::new(SliceStream { iter: self.0.iter() }))
//!     }
//! }
//!
//! struct SliceStream<'a, T: 'a> {
//!     iter: std::slice::Iter<'a, T>,
//! }
//!
//! impl<'a, T> Seq for SliceStream<'a, T>
//! where
//!     T: Serialize,
//! {
//!     fn next(&mut self) -> Option<&dyn Serialize> {
//!         let element = self.iter.next()?;
//!         Some(element)
//!     }
//! }
//! ```
//!
//! ## Serializing a map or struct
//!
//! This code demonstrates what is generated for structs by
//! `#[derive(Serialize)]`.
//!
//! ```rust
//! use miniserde::ser::{Fragment, Map, Serialize};
//! use std::borrow::Cow;
//!
//! // The struct that we would like to serialize.
//! struct Demo {
//!     code: u32,
//!     message: String,
//! }
//!
//! impl Serialize for Demo {
//!     fn begin(&self) -> Fragment {
//!         Fragment::Map(Box::new(DemoStream {
//!             data: self,
//!             state: 0,
//!         }))
//!     }
//! }
//!
//! struct DemoStream<'a> {
//!     data: &'a Demo,
//!     state: usize,
//! }
//!
//! impl<'a> Map for DemoStream<'a> {
//!     fn next(&mut self) -> Option<(Cow<str>, &dyn Serialize)> {
//!         let state = self.state;
//!         self.state += 1;
//!         match state {
//!             0 => Some((Cow::Borrowed("code"), &self.data.code)),
//!             1 => Some((Cow::Borrowed("message"), &self.data.message)),
//!             _ => None,
//!         }
//!     }
//! }
//! ```

mod impls;

use alloc::borrow::Cow;
use alloc::boxed::Box;

/// A validated JSON number lexeme that is serialized without conversion
/// through a floating-point representation.
#[derive(Clone, Debug)]
pub struct RawNumber<'a>(Cow<'a, str>);

impl<'a> RawNumber<'a> {
    /// Creates a raw number if `value` is a valid JSON number.
    pub fn new(value: impl Into<Cow<'a, str>>) -> Option<Self> {
        let value = value.into();
        is_json_number(&value).then_some(Self(value))
    }

    /// Returns the exact JSON number lexeme.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Serialize for RawNumber<'_> {
    fn begin(&self) -> Fragment<'_> {
        Fragment::Number(self.clone())
    }
}

fn is_json_number(value: &str) -> bool {
    let bytes = value.as_bytes();
    let mut index = 0;

    if bytes.get(index) == Some(&b'-') {
        index += 1;
    }

    match bytes.get(index) {
        Some(b'0') => {
            index += 1;
            if bytes.get(index).is_some_and(u8::is_ascii_digit) {
                return false;
            }
        }
        Some(b'1'..=b'9') => {
            index += 1;
            while bytes.get(index).is_some_and(u8::is_ascii_digit) {
                index += 1;
            }
        }
        _ => return false,
    }

    if bytes.get(index) == Some(&b'.') {
        index += 1;
        let start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        if index == start {
            return false;
        }
    }

    if matches!(bytes.get(index), Some(b'e' | b'E')) {
        index += 1;
        if matches!(bytes.get(index), Some(b'+' | b'-')) {
            index += 1;
        }
        let start = index;
        while bytes.get(index).is_some_and(u8::is_ascii_digit) {
            index += 1;
        }
        if index == start {
            return false;
        }
    }

    index == bytes.len()
}

/// One unit of output produced during serialization.
///
/// [Refer to the module documentation for examples.][crate::ser]
pub enum Fragment<'a> {
    Null,
    Bool(bool),
    Str(Cow<'a, str>),
    U64(u64),
    I64(i64),
    F64(f64),
    /// An exact JSON number lexeme validated by [`RawNumber::new`].
    Number(RawNumber<'a>),
    Seq(Box<dyn Seq + 'a>),
    Map(Box<dyn Map + 'a>),
    #[doc(hidden)]
    SeqFn(SeqFn<'a>),
    #[doc(hidden)]
    MapFn(MapFn<'a>),
}

#[doc(hidden)]
pub struct SeqFn<'a> {
    data: *const (),
    metadata: usize,
    next: unsafe fn(*const (), usize, &'a (), usize) -> Option<&'a dyn Serialize>,
    state: usize,
    lifetime: &'a (),
}

impl<'a> SeqFn<'a> {
    #[doc(hidden)]
    pub unsafe fn new<T>(
        data: &'a T,
        next: unsafe fn(*const (), usize, &'a (), usize) -> Option<&'a dyn Serialize>,
    ) -> Self {
        Self {
            data: data as *const T as *const (),
            metadata: 0,
            next,
            state: 0,
            lifetime: &(),
        }
    }

    #[doc(hidden)]
    pub unsafe fn new_slice<T>(
        data: &'a [T],
        next: unsafe fn(*const (), usize, &'a (), usize) -> Option<&'a dyn Serialize>,
    ) -> Self {
        Self {
            data: data.as_ptr().cast(),
            metadata: data.len(),
            next,
            state: 0,
            lifetime: &(),
        }
    }

    pub(crate) fn next(&mut self) -> Option<&'a dyn Serialize> {
        let state = self.state;
        self.state += 1;
        unsafe { (self.next)(self.data, self.metadata, self.lifetime, state) }
    }
}

#[doc(hidden)]
pub struct MapFn<'a> {
    data: *const (),
    next: unsafe fn(*const (), &'a (), usize) -> Option<(Cow<'a, str>, &'a dyn Serialize)>,
    state: usize,
    lifetime: &'a (),
}

impl<'a> MapFn<'a> {
    #[doc(hidden)]
    pub unsafe fn new<T>(
        data: &'a T,
        next: unsafe fn(*const (), &'a (), usize) -> Option<(Cow<'a, str>, &'a dyn Serialize)>,
    ) -> Self {
        Self {
            data: data as *const T as *const (),
            next,
            state: 0,
            lifetime: &(),
        }
    }

    pub(crate) fn next(&mut self) -> Option<(Cow<'a, str>, &'a dyn Serialize)> {
        let state = self.state;
        self.state += 1;
        unsafe { (self.next)(self.data, self.lifetime, state) }
    }
}

/// Trait for data structures that can be serialized to a JSON string.
///
/// [Refer to the module documentation for examples.][crate::ser]
pub trait Serialize {
    fn begin(&self) -> Fragment;
}

/// Trait that can iterate elements of a sequence.
///
/// [Refer to the module documentation for examples.][crate::ser]
pub trait Seq {
    fn next(&mut self) -> Option<&dyn Serialize>;
}

/// Trait that can iterate key-value entries of a map or struct.
///
/// [Refer to the module documentation for examples.][crate::ser]
pub trait Map {
    fn next(&mut self) -> Option<(Cow<str>, &dyn Serialize)>;
}
