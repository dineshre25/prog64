/// Number of training generations.
pub const NB_GENERATIONS: u32 = 10000;

/// Number of programs in the population.
pub const POPULATION_SIZE: usize = 100;

/// Fraction of lowest-scoring programs replaced each generation.
pub const SPARSE_PROB: f32 = 0.4;

/// Per-bit flip probability during mutation.
pub const MUTATION_RATE: f64 = 0.4;

/// Maximum number of instruction steps per program execution (loop guard).
pub const MAX_STEPS: usize = 64;
