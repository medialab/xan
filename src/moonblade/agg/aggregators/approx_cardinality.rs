use std::hash::{BuildHasherDefault, DefaultHasher};

use hyperloglogplus::{HyperLogLog, HyperLogLogPlus};

// NOTE: registers can only be merged if they were built using the same hash function, so
// we cannot use a hasher that is randomly seeded each time a register is created.
type Register = HyperLogLogPlus<String, BuildHasherDefault<DefaultHasher>>;

fn new_register() -> Register {
    HyperLogLogPlus::new(16, BuildHasherDefault::default()).unwrap()
}

#[derive(Debug, Clone)]
pub struct ApproxCardinality {
    register: Register,
    count: Option<usize>,
}

impl ApproxCardinality {
    pub fn new() -> Self {
        Self {
            register: new_register(),
            count: None,
        }
    }

    pub fn clear(&mut self) {
        self.register = new_register();
        self.count = None;
    }

    pub fn add(&mut self, string: &str) {
        self.register.insert(string);
    }

    pub fn finalize(&mut self) {
        self.count = Some(self.register.count().trunc() as usize);
    }

    pub fn get(&self) -> usize {
        self.count.expect("not finalized!")
    }

    pub fn merge(&mut self, other: Self) {
        self.register.merge(&other.register).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_approx_cardinality_merge() {
        let mut a = ApproxCardinality::new();
        let mut b = ApproxCardinality::new();

        for i in 0..1000 {
            let string = i.to_string();
            a.add(&string);
            b.add(&string);
        }

        let mut single = a.clone();
        single.finalize();

        a.merge(b);
        a.finalize();

        // Merging registers having seen the same values must not change anything
        assert_eq!(a.get(), single.get());
        assert!((990..=1010).contains(&a.get()));
    }
}
