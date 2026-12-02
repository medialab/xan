use std::cell::RefCell;

use serde::ser::{Serialize, SerializeSeq, Serializer};

pub struct IteratorSerializer<I>(RefCell<I>);

impl<I> IteratorSerializer<I> {
    pub fn new(iterator: I) -> Self {
        Self(RefCell::new(iterator))
    }
}

impl<I, T> Serialize for IteratorSerializer<I>
where
    I: Iterator<Item = T> + ExactSizeIterator,
    T: Serialize,
{
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut iter = self.0.borrow_mut();

        let mut seq = serializer.serialize_seq(Some(iter.len()))?;

        for item in iter.by_ref() {
            seq.serialize_element(&item)?;
        }

        seq.end()
    }
}
