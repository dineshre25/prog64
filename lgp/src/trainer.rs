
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

const N: usize = 100;// Nb of programs in a batch

pub struct Trainer {
    pub sparse_prob: f32,
    pub programs_scores: [(Program, Score); N] //Array of tuples (programs, scores)
    // rng: 
}


impl Trainer {
    // Constructor
    pub fn new() -> Self {
        let mut rng = PCGRng::seed(0);
        Self {
            sparse_prob: 0.2,
            programs_scores: std::array::from_fn(|_| (Program::new_random(&mut rng), 0.0)),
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
        let mut rng = PCGRng::seed(0);
        for i in 0..m{
            // clone/copy the best program from the end, then mutate it
            let best = self.programs_scores[N - 1 - i].0.clone();
            self.programs_scores[i].0 = best.mutate(&mut rng, 0.05);
            self.programs_scores[i].1 = 0.0;// Reset the score
        }
    }
    
    // Trains the programs nb_iter times of training steps
    pub fn learn(&mut self, nb_iter: u32){
            for _ in 0..nb_iter{
                self.launch();
                self.sparse();
            }
    }

    pub fn save_to_file(&self, filename: &str) -> std::io::Result<()> {
        let programs: Vec<ProgramRecord> = self
            .programs_scores
            .iter()
            .map(|(prog, score)| ProgramRecord {
                instructions: prog.inst,
                code_u64: prog.to_u64(),
                disasm: prog.disasm(),
                score: *score,
            })
            .collect();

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
        
