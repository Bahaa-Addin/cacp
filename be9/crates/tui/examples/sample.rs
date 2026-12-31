//! The sample project: `cargo run -p be9-tui --example sample`, with `-- --still` for no motion.
//! With a folder as the argument it opens that project instead.

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let still = args.iter().any(|a| a == "--still");
    let folder = args.iter().find(|a| !a.starts_with("--"));
    let store = folder.map(|f| be9_core::Store::find(f.as_ref())).transpose()?;
    be9_tui::run(store.clone(), be9_tui::Options { sample: store.is_none(), still })
}
