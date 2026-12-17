mod all_any;
mod approx_cardinality;
mod approx_quantile;
mod count;
mod extent;
mod first_last;
mod frequencies;
mod numbers;
mod sum;
mod temporal;
mod types;
mod values;
mod welford;

pub use all_any::AllAny;
pub use approx_cardinality::ApproxCardinality;
pub use approx_quantile::ApproxQuantiles;
pub use count::Count;
pub use extent::{ArgExtent, ArgTop, Extent, LexicographicExtent, NumericExtent};
pub use first_last::{First, Last};
pub use frequencies::Frequencies;
pub use numbers::{MedianType, Numbers};
pub use sum::Sum;
pub use temporal::TemporalExtent;
pub use types::{Type, Types};
pub use values::Values;
pub use welford::{
    CovarianceWelford, GeometricMeanWelford, HarmonicMeanWelford, RMSWelford, Welford,
};

/// Position of a row: the shard it was read from (the input file or file
/// chunk when running `xan parallel`, always 0 otherwise) and its index in
/// this shard. Order-dependent aggregators compare positions so that merging
/// the results of several shards yields the same result as a sequential run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowPosition {
    pub shard: usize,
    pub index: usize,
}
