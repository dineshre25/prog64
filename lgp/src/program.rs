
use crate::config::MAX_STEPS;
use env::{State, pcgrng::PCGRng};
use rand::Rng;
use rand::RngExt;

// Alias Instruction
pub type InstructionSize = u8;


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Program {
    pub inst: [InstructionSize; 8],
}

impl Program {
    pub fn new_random(rng: &mut PCGRng) -> Self {
        let hi = rng.next_u32() as u64;
        let lo = rng.next_u32() as u64;
        return Self::from_u64((hi << 32) | lo);
    }
    
    /*pub fn new_random<R: RngExt>(rng: &mut R) -> Self {
        Self::from_u64(rng.random())
    }*/
    
    pub fn from_u64(code: u64) -> Self {
        Self {
            inst: code.to_be_bytes(),
        }
    }

    pub fn to_u64(&self) -> u64 {
        return u64::from_be_bytes(self.inst);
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

    /// Decode one instruction byte into a human-readable string.
    pub fn disasm_inst(inst: u8) -> String {
        let op = (inst >> 6) & 0b11;
        let dst = (inst >> 4) & 0b11;
        let b   = (inst >> 2) & 0b11;
        let c   =  inst       & 0b11;

        // Register naming: r0..r3 are the 4 local registers,
        // s0..s3 are the 4 state inputs (see exec_inst for the mapping).
        let reg_b = ["r0", "r1", "s2", "s3"];
        let reg_c = ["r2", "r3", "s0", "s1"];

        let op_str = match op {
            0b00 => "+",
            0b01 => "-",
            0b10 => "*",
            0b11 => "jump",
            _ => unreachable!(),
        };

        if op == 0b11 {
            let jump_nb = inst & 0b111;
            let cmp = if ((inst >> 3) & 0b1) == 1 { "<" } else { ">" };
            format!("if r{} {} 0 jump +{}", dst, cmp, jump_nb)
        } else {
            format!("r{} = {} {} {}", dst, reg_b[b as usize], op_str, reg_c[c as usize])
        }
    }

    pub fn disasm(&self) -> Vec<String> {
        self.inst.iter().map(|&b| Self::disasm_inst(b)).collect()
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use env::pcgrng::PCGRng;

    #[test]
    fn from_u64_and_to_u64_roundtrip() {
        let values = [
            0u64,
            1u64,
            0x0123_4567_89AB_CDEFu64,
            0x8000_0000_0000_0001u64,
            u64::MAX,
        ];

        for &val in &values {
            let prog = Program::from_u64(val);
            assert_eq!(prog.to_u64(), val);
        }
    }

    #[test]
    fn from_u64_stores_big_endian_bytes() {
        let prog = Program::from_u64(0x1122_3344_5566_7788u64);
        assert_eq!(
            prog.inst,
            [0x11, 0x22, 0x33, 0x44, 0x55, 0x66, 0x77, 0x88]
        );
    }

    #[test]
    fn new_random_is_deterministic_for_same_seed() {
        let mut rng1 = PCGRng::seed(42);
        let mut rng2 = PCGRng::seed(42);

        let p1 = Program::new_random(&mut rng1);
        let p2 = Program::new_random(&mut rng2);

        assert_eq!(p1, p2);
    }

    #[test]
    fn new_random_produces_different_programs_across_steps_and_seeds() {
        let mut rng_a = PCGRng::seed(1);
        let mut rng_b = PCGRng::seed(2);

        let a1 = Program::new_random(&mut rng_a);
        let a2 = Program::new_random(&mut rng_a);
        let b1 = Program::new_random(&mut rng_b);

        assert_ne!(a1, a2);
        assert_ne!(a1, b1);
    }

    fn sample_state() -> State {
        // state[0]=1.0, state[1]=2.0, state[2]=3.0, state[3]=4.0
        [1.0, 2.0, 3.0, 4.0]
    }

    #[test]
    fn execute_inst_arithmetic_and_operand_mapping() {
        let state = sample_state();
        let mut reg = [10.0, 20.0, 5.0, 6.0];

        // op = 0b00 (add), dst = 0 (reg[0]), b = 0b10 (state[2] = 3.0), c = 0b10 (state[0] = 1.0)
        // inst = (0b00 << 6) | (0b00 << 4) | (0b10 << 2) | 0b10 = 0b00_00_10_10 = 0x0A
        let jump = Program::execute_inst(0x0A, &mut reg, state);
        assert_eq!(jump, 0);
        assert_eq!(reg[0], 4.0);

        // op = 0b01 (sub), dst = 1 (reg[1]), b = 0b01 (reg[1] = 20.0), c = 0b00 (reg[2] = 5.0)
        // inst = (0b01 << 6) | (0b01 << 4) | (0b01 << 2) | 0b00 = 0b01_01_01_00 = 0x54
        let jump = Program::execute_inst(0x54, &mut reg, state);
        assert_eq!(jump, 0);
        assert_eq!(reg[1], 15.0);

        // op = 0b10 (mul), dst = 2 (reg[2]), b = 0b11 (state[3] = 4.0), c = 0b11 (state[1] = 2.0)
        // inst = (0b10 << 6) | (0b10 << 4) | (0b11 << 2) | 0b11 = 0b10_10_11_11 = 0xAF
        let jump = Program::execute_inst(0xAF, &mut reg, state);
        assert_eq!(jump, 0);
        assert_eq!(reg[2], 8.0);
    }

    #[test]
    fn execute_inst_replaces_non_finite_with_zero() {
        let state = [f32::MAX, 2.0, 0.0, 0.0];
        let mut reg = [0.0; 4];

        // op = 0b10 (mul), dst = 0, b = 0b10 (state[2] = 0.0? wait: b=0b10 -> state[2]=0.0, c=0b10 -> state[0]=f32::MAX)
        // Let's multiply state[0] (f32::MAX) by reg[3] (10.0) -> inf -> clamped to 0.0
        reg[3] = 10.0;
        // op = 0b10 (mul), dst = 0, b = 0b10 (state[2] = 0.0), c = 0b01 (reg[3] = 10.0) -> 0.0
        // Instead use add: state[0] (f32::MAX) + state[0] (f32::MAX) = inf -> 0.0
        // dst = 1, b = 0b10 (state[2]=0.0), c = 0b10 (state[0]=f32::MAX) -> 0.0
        // Set b = 0b00 (reg[0]=f32::MAX), c = 0b10 (state[0]=f32::MAX)
        reg[0] = f32::MAX;
        // inst = (0b00 << 6) | (0b01 << 4) | (0b00 << 2) | 0b10 = 0b00_01_00_10 = 0x12
        let jump = Program::execute_inst(0x12, &mut reg, state);
        assert_eq!(jump, 0);
        assert_eq!(reg[1], 0.0);
    }

    #[test]
    fn execute_inst_conditional_jump_lt_and_gt() {
        let state = sample_state();
        let mut reg = [-2.5, 3.0, 0.0, 0.0];

        // op = 0b11, dst = 0 (reg[0] = -2.5), is_lt = 1 (< 0.0), jump_nb = 3
        // bits: 11 | 00 | 1 | 011 = 0b1100_1011 = 0xCB
        assert_eq!(Program::execute_inst(0xCB, &mut reg, state), 3);

        // Same instruction when reg[0] > 0.0 -> condition false -> jump 0
        reg[0] = 1.0;
        assert_eq!(Program::execute_inst(0xCB, &mut reg, state), 0);

        // op = 0b11, dst = 1 (reg[1] = 3.0), is_lt = 0 (> 0.0), jump_nb = 2
        // bits: 11 | 01 | 0 | 010 = 0b1101_0010 = 0xD2
        assert_eq!(Program::execute_inst(0xD2, &mut reg, state), 2);

        // Same instruction when reg[1] < 0.0 -> condition false -> jump 0
        reg[1] = -1.0;
        assert_eq!(Program::execute_inst(0xD2, &mut reg, state), 0);
    }

    #[test]
    fn execute_prog_skips_instructions_on_jump() {
        let state = [2.0, 3.0, 5.0, 7.0];

        // inst[0]: add dst=0, b=0b10 (state[2]=5.0), c=0b10 (state[0]=2.0) -> reg[0] = 7.0 (0x0A)
        // inst[1]: jump if reg[0] > 0.0, jump_nb = 1 -> next pc = (1 + 1 + 1) % 8 = 3 (skips inst[2])
        //          bits: 11 | 00 | 0 | 001 = 0b1100_0001 = 0xC1
        // inst[2]: sub dst=0, b=0b00 (reg[0]=7.0), c=0b10 (state[0]=2.0) -> would set reg[0] = 5.0 if executed
        //          bits: 01 | 00 | 00 | 10 = 0b0100_0010 = 0x42
        let mut bytes = [0u8; 8];
        bytes[0] = 0x0A;
        bytes[1] = 0xC1;
        bytes[2] = 0x42;

        let prog = Program { inst: bytes };
        assert_eq!(prog.execute_prog(state), 7.0);
    }

    #[test]
    fn execute_prog_terminates_on_max_steps_when_looping() {
        let state = [1.0, 1.0, 1.0, 1.0];

        // inst[0]: add dst=0, b=0b10 (1.0), c=0b10 (1.0) -> reg[0] = 2.0 (0x0A)
        // inst[1]: jump if reg[0] > 0.0, jump_nb = 7 -> (1 + 7 + 1) % 8 = 1 (loops on inst[1])
        //          bits: 11 | 00 | 0 | 111 = 0b1100_0111 = 0xC7
        let mut bytes = [0u8; 8];
        bytes[0] = 0x0A;
        bytes[1] = 0xC7;

        let prog = Program { inst: bytes };
        assert_eq!(prog.execute_prog(state), 2.0);
    }

    #[test]
    fn mutate_respects_probabilities_and_seed_determinism() {
        let base = Program::from_u64(0x0123_4567_89AB_CDEF);

        let mut rng_zero = PCGRng::seed(123);
        assert_eq!(base.mutate(&mut rng_zero, 0.0), base);

        let mut rng_all = PCGRng::seed(123);
        assert_eq!(base.mutate(&mut rng_all, 1.0), Program::from_u64(!base.to_u64()));

        let mut rng_a = PCGRng::seed(999);
        let mut rng_b = PCGRng::seed(999);
        assert_eq!(
            base.mutate(&mut rng_a, 0.25),
            base.mutate(&mut rng_b, 0.25)
        );
    }

    #[test]
    fn disasm_inst_and_disasm_format_all_ops() {
        assert_eq!(Program::disasm_inst(0x0A), "r0 = s2 + s0");
        assert_eq!(Program::disasm_inst(0x54), "r1 = r1 - r2");
        assert_eq!(Program::disasm_inst(0xAF), "r2 = s3 * s1");
        assert_eq!(Program::disasm_inst(0xC1), "if r0 > 0 jump +1");
        assert_eq!(Program::disasm_inst(0xCB), "if r0 < 0 jump +3");

        let prog = Program {
            inst: [0x0A, 0x54, 0xAF, 0xC1, 0, 0, 0, 0],
        };
        let lines = prog.disasm();
        assert_eq!(lines.len(), 8);
        assert_eq!(lines[0], "r0 = s2 + s0");
        assert_eq!(lines[1], "r1 = r1 - r2");
        assert_eq!(lines[2], "r2 = s3 * s1");
        assert_eq!(lines[3], "if r0 > 0 jump +1");
    }
}
