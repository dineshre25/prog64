# prog64

64-bit Linear Genetic Programming (LGP) agent trained on a CartPole environment in Rust.

## Workspace Structure

- `env/` — `Environment` trait, `CartPole` physics simulation, and deterministic `PCGRng`.
- `lgp/` (`prog64`) — 64-bit `Program` representation, `Trainer` evolutionary loop, and CLI entry point.

## Run the Code

Train the LGP agent and save the final population to `out.json`:

```powershell
cargo run --bin prog64
```

## GUI Visualizers

Run live training in real time (uses `NB_GENERATIONS` from `lgp/src/config.rs` and saves `out.json` when finished):

```powershell
cargo run --bin train_gui
```

Run the saved best program from `out.json` in the visualizer:

```powershell
cargo run --bin gui
```

## Configuration (`lgp/src/config.rs`)

- `NB_GENERATIONS` — number of training generations
- `POPULATION_SIZE` — number of programs in the population
- `SPARSE_PROB` — fraction of lowest-scoring programs replaced each generation
- `MUTATION_RATE` — per-bit flip probability during mutation
- `MAX_STEPS` — max instruction steps per program execution (loop guard)

## Run Tests

Run all tests across the workspace:

```powershell
cargo test
```

## Linting (Clippy)

```powershell
cargo clippy
```

## GitHub Actions CI

The workflow in `.github/workflows/ci.yml` runs on `push` and `pull_request` to `main` and `dev`, and can be triggered manually via `workflow_dispatch`.

Trigger CI manually from your terminal (requires [GitHub CLI](https://cli.github.com/)):

```powershell
gh workflow run ci.yml --ref <BRANCH_NAME>
```

Check and inspect CI runs:

```powershell
gh run list
gh run watch
gh run view <RUN_ID> --log
```
