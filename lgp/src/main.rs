//use env::{cartpole::CartPole, Environment, pcgrng::PCGRng};
mod config;
mod program;
mod trainer;

use trainer::Trainer;

/*
fn main() {
    let seed = 1;
    let mut rng = PCGRng::seed(seed);
    let mut env = CartPole::default();
    let mut total_reward = 0.0;

    let mut prog= Program::new_random(&mut rng);

    loop {
        let action = (rng.next_u32() % 4) as f32;
        let (_, reward, done) = env.step(action, &mut rng);

        total_reward += reward;
        if done {
            break;
        }
    }

    println!("Total reward: {}", total_reward)
}*/

fn main() {
    let mut trainer = Trainer::new();
    trainer.learn(config::NB_GENERATIONS);
    trainer.save_to_file("out.json").unwrap();
}
