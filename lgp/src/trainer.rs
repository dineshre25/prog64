
use crate::config::{MUTATION_RATE, POPULATION_SIZE, SPARSE_PROB};
use crate::program::Program;
use env::cartpole::CartPole;
use env::pcgrng::PCGRng;
use env::Score;
use env::Environment;
use serde::Serialize;


#[derive(Serialize)]
struct ProgramRecord {
    /// The 8 instruction bytes, in execution order.
    instructions: [u8; 8],
    /// Instruction bytes as a single u64 (handy for reloading / debugging).
    code_u64: u64,
    /// Human-readable disassembly, one instruction per line.
    disasm: Vec<String>,
    /// Total accumulated reward for this program.
    score: Score,
}

#[derive(Serialize)]
struct SaveFile {
    n: usize,
    sparse_prob: f32,
    programs: Vec<ProgramRecord>,
}

const N: usize = POPULATION_SIZE; // Nb of programs in a batch

pub struct Trainer {
    pub sparse_prob: f32,
    pub programs_scores: [(Program, Score); N], //Array of tuples (programs, scores)
    rng: PCGRng,
}


impl Trainer {
    // Constructor
    pub fn new() -> Self {
        let mut rng = PCGRng::seed(rand::random());
        Self {
            sparse_prob: SPARSE_PROB,
            programs_scores: std::array::from_fn(|_| (Program::new_random(&mut rng), 0.0)),
            rng,
        }
    }
    
    // Executes the program batch
    pub fn launch(&mut self){
        let mut env = CartPole::default();
        let mut rng = rand::rng();
        for i in 0..N{
            let mut state = env.reset(&mut rng);
            loop {// Executed 500 times / until env says done
                let action = self.programs_scores[i].0.execute_prog(state);
                let mut rng = rand::rng();
                let (next_state, reward, done) = env.step(action, &mut rng);

                self.programs_scores[i].1 += reward;// Add the reward to the total score
                state = next_state;
                if done {
                    break;
                }
            }
            println!("Total reward: {}", self.programs_scores[i].1)
        }
    }
        
    // Elimine la proportion des plus faible scores par des copies du meilleur
    pub fn sparse(&mut self){
        // Sort by worse scores first, best last
        self.programs_scores.sort_by(|a, b| a.1.total_cmp(&b.1));
        // Elimine la proportion des plus faible scores par des copies mutées des meilleurs (meme proportion sparse_prob des premiers)
        // [ 00 00 | 01 02 04 | 05 06 ] -> [ 06' 05' | 01 02 04 | 05 06 ]
        let m=(self.sparse_prob * N as f32) as usize; // nb of programs that need to be eliminated
        for i in 0..m{
            // clone/copy the best program from the end, then mutate it
            let best = self.programs_scores[N - 1 - i].0.clone();
            self.programs_scores[i].0 = best.mutate(&mut self.rng, MUTATION_RATE);
            self.programs_scores[i].1 = 0.0;// Reset the score
        }
    }
    
    // Trains the programs nb_iter times of training steps
    pub fn learn(&mut self, nb_iter: u32){
        if nb_iter == 0 {
            return;
        }
        self.launch();
        for _ in 1..nb_iter {
            self.sparse();
            self.launch();
        }
        if let Some((best_prog, best_score)) = self
            .programs_scores
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
        {
            println!("Best score: {best_score} (u64: {:#018X})", best_prog.to_u64());
            for (i, line) in best_prog.disasm().iter().enumerate() {
                println!("  {i}: {line}");
            }
        }
    }

    pub fn save_to_file(&self, filename: &str) -> std::io::Result<()> {
        let mut programs: Vec<ProgramRecord> = self
            .programs_scores
            .iter()
            .map(|(prog, score)| ProgramRecord {
                instructions: prog.inst,
                code_u64: prog.to_u64(),
                disasm: prog.disasm(),
                score: *score,
            })
            .collect();
        programs.sort_by(|a, b| b.score.total_cmp(&a.score));

        let save = SaveFile {
            n: N,
            sparse_prob: self.sparse_prob,
            programs,
        };

        let file = std::fs::File::create(filename)?;
        let writer = std::io::BufWriter::new(file);
        serde_json::to_writer_pretty(writer, &save)?;
        Ok(())
    }
}
   





#[cfg(test)]
mod tests {
    use super::*;
    use crate::program::InstructionSize;
    use std::fs;

    /////////////////
    // Constructor //
    /////////////////

    #[test]
    // Makes sure that the sparse_prob is set to 0.2.
    fn new_sets_sparse_prob() {
        let t = Trainer::new();
        assert!((t.sparse_prob - SPARSE_PROB).abs() < f32::EPSILON);
    }

    #[test]
    // Makes sure that the programs_scores have a score of 0.0.
    fn new_populates_all_programs_with_zero_score() {
        let t = Trainer::new();
        assert_eq!(t.programs_scores.len(), N);
        for (_, score) in &t.programs_scores {
            assert_eq!(*score, 0.0, "Scores should start at 0.0");
        }
    }

    ////////////
    // Launch //
    ////////////

    #[test]
    //*/*/*/*/*/*/*/*/*/*/*/*/*/*/*/
    // Makes sure that the launch() method accumulates non-zero rewards for each program and that sparse_prob stays the same.
    fn launch_accumulates_nonzero_rewards() {
        let mut t = Trainer::new();
        let before = t.sparse_prob;
        t.launch();

        assert_eq!(t.sparse_prob, before);
        // CartPole always gives at least some reward before termination,
        // so every program should have a strictly positive total score.
        for (i, (_, score)) in t.programs_scores.iter().enumerate() {
            assert!(
                *score > 0.0,
                "program {i} got non-positive reward {score}"
            );
        }
        assert_eq!(t.programs_scores.len(), N);
    }

    ////////////
    // sparse //
    ////////////

    #[test]
    // Test that sparse sorts the scores in ascending order (lowest first, highest last).
    fn sparse_sorts_scores_ascending() {
        let mut t = Trainer::new();
        // Assign arbitrary, unsorted scores.
        for (i, (_, score)) in t.programs_scores.iter_mut().enumerate() {
            *score = (N - i) as f32; // descending
        }
        t.sparse();

        for w in t.programs_scores.windows(2) {
            assert!(
                w[0].1 <= w[1].1,
                "scores not ascending after sparse(): {} then {}",
                w[0].1,
                w[1].1
            );
        }
    }

    #[test]
    // Test that sparse resets the scores of eliminated programs to 0.0.
    fn sparse_resets_eliminated_scores_to_zero() {
        let mut t = Trainer::new();
        for (i, (_, score)) in t.programs_scores.iter_mut().enumerate() {
            *score = (i + 1) as f32;
        }
        t.sparse();

        let m = (t.sparse_prob * N as f32) as usize;
        for i in 0..m {
            assert_eq!(
                t.programs_scores[i].1, 0.0,
                "eliminated slot {i} should have score reset to 0.0"
            );
        }
    }

    #[test]
    // Test that sparse keeps the scores of the top-performing programs.
    fn sparse_keeps_top_performers_scores() {
        let mut t = Trainer::new();
        for (i, (_, score)) in t.programs_scores.iter_mut().enumerate() {
            *score = (i + 1) as f32;
        }
        let m = (t.sparse_prob * N as f32) as usize;
        let expected_top: Vec<f32> = (N - m..N).map(|i| (i + 1) as f32).collect();
        let _ = expected_top; // computed above for clarity

        t.sparse();

        // The last m programs should retain the original top-m scores (1..=N).
        let top_scores: Vec<f32> = t.programs_scores[N - m..].iter().map(|(_, s)| *s).collect();
        let mut sorted_top = top_scores.clone();
        sorted_top.sort_by(|a, b| a.total_cmp(b));
        let expected: Vec<f32> = (N - m + 1..=N).map(|v| v as f32).collect();
        assert_eq!(sorted_top, expected, "top-m scores should be preserved");
    }

    #[test]
    fn sparse_eliminated_programs_are_mutated_copies_of_best() {
        let mut t = Trainer::new();
        for (i, (_, score)) in t.programs_scores.iter_mut().enumerate() {
            *score = (i + 1) as f32;
        }

        let m = (t.sparse_prob * N as f32) as usize;

        // Snapshot the best m programs (in the order sparse() will clone them:
        // slot i <- programs_scores[N - 1 - i]).
        let best_codes_before: Vec<[InstructionSize; 8]> = (0..m)
            .map(|i| t.programs_scores[N - 1 - i].0.inst)
            .collect();

        t.sparse();

        // Every eliminated slot must now differ from the best program it was
        // cloned from (mutation rate 0.05 makes an exact match overwhelmingly
        // unlikely).
        for i in 0..m {
            let code = t.programs_scores[i].0.inst;
            assert_ne!(
                code, best_codes_before[i],
                "eliminated slot {i} should be a mutated (not identical) copy of best"
            );
        }
    }

    #[test]
    // Test that sparse does not change the length of programs_scores or the sparse_prob.
    fn sparse_does_not_change_len_or_sparse_prob() {
        let mut t = Trainer::new();
        let prob = t.sparse_prob;
        t.sparse();
        assert_eq!(t.programs_scores.len(), N);
        assert_eq!(t.sparse_prob, prob);
    }

    ///////////
    // learn //
    ///////////

    #[test]
    // Makes sure that learn(1) evaluates all programs and leaves non-zero scores
    fn learn_one_iteration_runs_launch_and_sparse() {
        let mut t = Trainer::new();
        t.learn(1);
        for (i, (_, score)) in t.programs_scores.iter().enumerate() {
            assert!(*score > 0.0, "slot {i} should have non-zero score after learn(1)");
        }
        // And the population size must be preserved.
        assert_eq!(t.programs_scores.len(), N);
    }

    //////////////////
    // save_to_file //
    //////////////////

    #[test]
    // Test that save_to_file creates a valid JSON file with the expected structure and values.
    fn save_to_file_creates_valid_json() {
        let mut t = Trainer::new();
        // Give each program a distinct score so we can verify round-tripping.
        for (i, (_, score)) in t.programs_scores.iter_mut().enumerate() {
            *score = i as f32 * 1.5;
        }

        let path = std::env::temp_dir().join("trainer_test_save.json");
        let path_str = path.to_str().unwrap();
        t.save_to_file(path_str).expect("Save_to_file should succeed");

        let contents = fs::read_to_string(&path).expect("Saved file should be readable");
        let parsed: serde_json::Value =
            serde_json::from_str(&contents).expect("Saved file should be valid JSON");

        assert_eq!(parsed["n"], N);
        assert!((parsed["sparse_prob"].as_f64().unwrap() - SPARSE_PROB as f64).abs() < 1e-6);

        let programs = parsed["programs"].as_array().expect("programs should be an array");
        assert_eq!(programs.len(), N, "saved program count should equal N");

        for (i, p) in programs.iter().enumerate() {
            assert_eq!(
                p["score"].as_f64().unwrap() as f32,
                (N - 1 - i) as f32 * 1.5,
                "score mismatch at index {i}"
            );
            assert!(p["code_u64"].is_u64() || p["code_u64"].is_number());
            let disasm = p["disasm"].as_array().expect("disasm should be a JSON array");
            assert!(
                disasm.iter().all(|s| s.is_string()),
                "every disasm entry should be a string at index {i}"
            );
            // Optional: check length matches the instruction count
            assert_eq!(
                disasm.len(),
                p["instructions"].as_array().map(|a| a.len()).unwrap_or(disasm.len()),
                "disasm length should match instruction count at index {i}"
            );
            assert!(p["instructions"].is_array() || p["instructions"].is_object());
        }

        let _ = fs::remove_file(&path);
    }

    #[test]
    // Test that save_to_file returns an error when given an invalid file path.
    fn save_to_file_returns_err_on_invalid_path() {
        let t = Trainer::new();
        let bad_path = "/this/directory/does/not/exist/trainer.json";
        let result = t.save_to_file(bad_path);
        assert!(result.is_err(), "saving to an invalid path should return Err");
    }
}
