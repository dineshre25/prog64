use env::{State, pcgrng::PCGRng};
//use rand::Rng;

// Alias Instruction
pub type InstructionSize = u8;

//Max loop
const MAX_STEPS: usize = 64;

#[derive(Debug, Clone, Copy)]
pub struct Program {
    pub inst: [InstructionSize; 8],
}

impl Program {
    pub fn from_u64(code: u64) -> Self {
        Self {
            inst: code.to_be_bytes(),
        }
    }

    pub fn to_u64(&self) -> u64 {
        return u64::from_be_bytes(self.inst);
    }

    pub fn new_random(rng: &mut PCGRng) -> Self {
        let hi = rng.next_u32() as u64;
        let lo = rng.next_u32() as u64;
        return Self::from_u64((hi << 32) | lo);
    }

    //dst = b op c
    // Operators:
    // 00 -> add
    // 01 -> subs
    // 10 -> mult
    // 11 -> jump
    //decode and execute a single instruction, return the jump length if any
    fn execute_inst(inst: u8, reg: &mut [f32; 4], state: State) -> usize {

        let op = (inst >> 6) & 0b11;
        let dst = ((inst >> 4) & 0b11) as usize;
        
        //jump with condition, 3 bits for jump and bit 4 to choose btw < / >
        if op == 0b11 {
            let jump_nb = (inst & 0b111) as usize;
            let is_lt = ((inst >> 3) & 0b1) == 1;
            let cond = if is_lt { reg[dst] < 0.0 } else { reg[dst] > 0.0 };
            return if cond { jump_nb } else { 0 };
        }

        let b = ((inst >> 2) & 0b11) as usize;
        let c = (inst & 0b11) as usize;

        let reg_b: [f32; 4] = [
            reg[0], reg[1], state[2], state[3], 
        ];

        let reg_c: [f32; 4] = [
            reg[2], reg[3], state[0], state[1], 
        ];

        let val_b = reg_b[b];
        let val_c = reg_c[c];
        
        let result = match op {
            0b00 => val_b + val_c,  //add
            0b01 => val_b - val_c,  //sub
            0b10 => val_b * val_c,  //mult
            _ => unreachable!(),
        };

        reg[dst] = if result.is_finite() { result } else { 0.0 };
        return 0;
    }

    pub fn execute_prog(&self, state: State) -> f32 {
        let mut reg = [0.0f32; 4];
       
        let mut pc = 0usize;
        let mut steps = 0usize;

        while steps < MAX_STEPS && pc < self.inst.len() {
            steps += 1;
            let jump = Self::execute_inst(self.inst[pc], &mut reg, state);

            if jump > 0 {
                pc = (pc + jump + 1) % self.inst.len();
            } else {
                pc += 1;
            }
        }

        return reg[0];
    }

    pub fn mutate(&self, rng: &mut PCGRng, bit_flip_prob: f64) -> Self {
        let mut bits = self.to_u64();
        for bit in 0..64 {
            let p = (rng.next_u32() as f64) / (u32::MAX as f64 + 1.0);
            if p < bit_flip_prob {
                bits ^= 1u64 << bit;
            }
        }
        Self::from_u64(bits)
    }
}

