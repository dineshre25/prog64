use eframe::egui;
use env::{Environment, State, cartpole::CartPole, pcgrng::PCGRng};
use prog64::{config::NB_GENERATIONS as TOTAL_GENERATIONS, program::Program, trainer::Trainer};

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default().with_inner_size([1000.0, 620.0]),
        ..Default::default()
    };
    eframe::run_native(
        "prog64 — Live Training & CartPole Visualizer",
        options,
        Box::new(|_cc| Ok(Box::new(TrainGuiApp::new()))),
    )
}

struct TrainGuiApp {
    trainer: Trainer,
    generation: u32,
    saved: bool,
    status: String,

    best_prog: Program,
    best_score: f32,

    env: CartPole,
    rng: PCGRng,
    state: State,
    last_action: f32,
    episode_reward: f32,
    done: bool,

    playing: bool,
    steps_per_frame: usize,
}

impl TrainGuiApp {
    fn new() -> Self {
        let mut trainer = Trainer::new();
        trainer.launch();
        let (best_prog, best_score) = Self::find_best(&trainer);

        let mut rng = PCGRng::seed(rand::random());
        let mut env = CartPole::default();
        let state = env.reset(&mut rng);

        Self {
            trainer,
            generation: 1,
            saved: false,
            status: format!("Training generation 1/{TOTAL_GENERATIONS}..."),
            best_prog,
            best_score,
            env,
            rng,
            state,
            last_action: 0.0,
            episode_reward: 0.0,
            done: false,
            playing: true,
            steps_per_frame: 2,
        }
    }

    fn find_best(trainer: &Trainer) -> (Program, f32) {
        *trainer
            .programs_scores
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .unwrap()
    }

    fn restart_training(&mut self) {
        *self = Self::new();
    }

    fn reset_episode(&mut self) {
        self.state = self.env.reset(&mut self.rng);
        self.episode_reward = 0.0;
        self.last_action = 0.0;
        self.done = false;
    }

    fn advance_generation(&mut self) {
        if self.generation >= TOTAL_GENERATIONS {
            if !self.saved {
                self.saved = true;
                self.status = match self.trainer.save_to_file("out.json") {
                    Ok(()) => format!("Done ({TOTAL_GENERATIONS} gens). Saved out.json"),
                    Err(e) => format!("Done, but failed to save out.json: {e}"),
                };
            }
            return;
        }

        self.trainer.sparse();
        self.trainer.launch();
        self.generation += 1;

        let (prog, score) = Self::find_best(&self.trainer);
        self.best_prog = prog;
        self.best_score = score;

        if self.generation >= TOTAL_GENERATIONS {
            self.saved = true;
            println!(
                "Best score: {} (u64: {:#018X})",
                self.best_score,
                self.best_prog.to_u64()
            );
            for (i, line) in self.best_prog.disasm().iter().enumerate() {
                println!("  {i}: {line}");
            }
            self.status = match self.trainer.save_to_file("out.json") {
                Ok(()) => format!("Done ({TOTAL_GENERATIONS} gens). Saved out.json"),
                Err(e) => format!("Done, but failed to save out.json: {e}"),
            };
        } else {
            self.status = format!("Training generation {}/{TOTAL_GENERATIONS}...", self.generation);
        }
    }

    fn step_sim(&mut self) {
        if self.done {
            self.advance_generation();
            self.reset_episode();
            return;
        }
        let action = self.best_prog.execute_prog(self.state);
        let (next_state, reward, done) = self.env.step(action, &mut self.rng);
        self.state = next_state;
        self.last_action = action;
        self.episode_reward += reward;
        self.done = done;
    }
}

impl eframe::App for TrainGuiApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if self.playing {
            for _ in 0..self.steps_per_frame {
                self.step_sim();
                if self.done {
                    break;
                }
            }
            ctx.request_repaint();
        }

        egui::SidePanel::right("controls")
            .min_width(280.0)
            .show(ctx, |ui| {
                ui.heading("Live Training");
                ui.separator();
                ui.label(&self.status);

                ui.horizontal(|ui| {
                    if ui
                        .button(if self.playing { "Pause" } else { "Play" })
                        .clicked()
                    {
                        self.playing = !self.playing;
                    }
                    if ui.button("Next Gen").clicked() {
                        self.advance_generation();
                        self.reset_episode();
                    }
                    if ui.button("Restart").clicked() {
                        self.restart_training();
                    }
                });

                ui.add(egui::Slider::new(&mut self.steps_per_frame, 1..=20).text("Speed"));

                ui.separator();
                ui.heading("Stats");
                ui.label(format!("Generation: {} / {}", self.generation, TOTAL_GENERATIONS));
                ui.label(format!("Best Trainer Score: {:.0}", self.best_score));
                ui.label(format!("Current Episode Reward: {:.0}", self.episode_reward));
                ui.label(format!(
                    "Force: {}",
                    if self.last_action > 0.0 {
                        "RIGHT (+10)"
                    } else {
                        "LEFT (-10)"
                    }
                ));

                ui.add_space(6.0);
                ui.label(format!("x:         {:+.3}", self.state[0]));
                ui.label(format!("x_dot:     {:+.3}", self.state[1]));
                ui.label(format!("theta:     {:+.2}°", self.state[2].to_degrees()));
                ui.label(format!("theta_dot: {:+.3}", self.state[3]));

                ui.separator();
                ui.heading("Best Program (disasm)");
                ui.monospace(format!("u64: {:#018X}", self.best_prog.to_u64()));
                for (i, line) in self.best_prog.disasm().iter().enumerate() {
                    ui.monospace(format!("{i}: {line}"));
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            let rect = ui.available_rect_before_wrap();
            let painter = ui.painter_at(rect);

            painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(18, 22, 30));

            let center_x = rect.center().x;
            let track_y = rect.center().y + rect.height() * 0.2;
            let scale = (rect.width() * 0.8) / 4.8;

            let left_x = center_x - 2.4 * scale;
            let right_x = center_x + 2.4 * scale;
            painter.line_segment(
                [egui::pos2(left_x, track_y), egui::pos2(right_x, track_y)],
                egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(90, 100, 120)),
            );
            for bx in [left_x, right_x] {
                painter.line_segment(
                    [egui::pos2(bx, track_y - 12.0), egui::pos2(bx, track_y + 12.0)],
                    egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(200, 80, 80)),
                );
            }

            let cart_x = center_x + self.state[0] * scale;
            let cart_w = 64.0;
            let cart_h = 34.0;
            let cart_rect = egui::Rect::from_center_size(
                egui::pos2(cart_x, track_y - cart_h * 0.5 - 6.0),
                egui::vec2(cart_w, cart_h),
            );
            painter.rect_filled(cart_rect, 6.0, egui::Color32::from_rgb(65, 135, 220));
            painter.rect_stroke(
                cart_rect,
                6.0,
                egui::Stroke::new(2.0_f32, egui::Color32::from_rgb(140, 195, 255)),
                egui::StrokeKind::Outside,
            );

            for wx in [cart_x - 18.0, cart_x + 18.0] {
                painter.circle_filled(
                    egui::pos2(wx, track_y - 6.0),
                    6.0,
                    egui::Color32::from_rgb(210, 220, 235),
                );
            }

            let pivot = egui::pos2(cart_x, cart_rect.top() + 6.0);
            let pole_len = 140.0;
            let theta = self.state[2];
            let tip = egui::pos2(
                pivot.x + pole_len * theta.sin(),
                pivot.y - pole_len * theta.cos(),
            );
            let danger = (theta.abs() / (12.0_f32.to_radians())).clamp(0.0, 1.0);
            let pole_color = egui::Color32::from_rgb(
                (80.0 + 175.0 * danger) as u8,
                (220.0 - 140.0 * danger) as u8,
                90,
            );
            painter.line_segment([pivot, tip], egui::Stroke::new(8.0_f32, pole_color));
            painter.circle_filled(pivot, 5.0, egui::Color32::WHITE);
            painter.circle_filled(tip, 7.0, pole_color);

            let dir = if self.last_action > 0.0 { 1.0 } else { -1.0 };
            let arrow_start = egui::pos2(cart_x + dir * (cart_w * 0.5 + 8.0), cart_rect.center().y);
            let arrow_end = egui::pos2(arrow_start.x + dir * 28.0, arrow_start.y);
            painter.line_segment(
                [arrow_start, arrow_end],
                egui::Stroke::new(3.0_f32, egui::Color32::from_rgb(255, 200, 70)),
            );
        });
    }
}
