//! CLI entry point (Windows Stage 1).

use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "transcriber", about = "On-device conversation transcription (tinyasr)")]
struct Args {
    /// Input directories to scan (repeatable).
    #[arg(short, long)]
    r#in: Vec<PathBuf>,

    /// Output directory for transcript .txt files.
    #[arg(short, long)]
    out: PathBuf,

    /// Directory where models are cached.
    #[arg(long, default_value = "models_cache")]
    models_dir: PathBuf,

    /// SQLite state file (incremental re-scan).
    #[arg(long, default_value = "state.sqlite")]
    state: PathBuf,

    /// Beam width: 0 = library default (4), 1 = greedy, 2 = low-end, 4 = high-end.
    #[arg(long, default_value_t = 4)]
    beam: u32,

    /// Number of threads for tinyasr (1 = single-threaded).
    #[arg(long, default_value_t = 1)]
    threads: u32,

    /// Minimum seconds of speech for a file to count as "with voice".
    #[arg(long, default_value_t = 3.0)]
    min_speech_secs: f32,
}

fn main() {
    let args = Args::parse();
    if args.r#in.is_empty() {
        eprintln!("error: at least one --in <dir> is required");
        std::process::exit(2);
    }

    let opts = transcriber_core::orchestrator::Options {
        input_dirs: args.r#in,
        output_dir: args.out,
        models_dir: args.models_dir,
        state_path: args.state,
        beam: args.beam,
        threads: args.threads.max(1),
        min_speech_secs: args.min_speech_secs,
    };

    let mut orchestrator = match transcriber_core::orchestrator::Orchestrator::new(opts) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("init error: {e}");
            std::process::exit(1);
        }
    };

    match orchestrator.run() {
        Ok(s) => println!("done={} skipped={} errors={} total={}", s.done, s.skipped, s.errors, s.total),
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
