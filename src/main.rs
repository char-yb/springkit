#![forbid(unsafe_code)]
mod app;
mod domain;
mod initializr;
mod project;
mod runtime;
mod security;
mod terminal;
#[cfg(test)]
mod tests;
mod ui;

fn main() -> anyhow::Result<()> {
    if let Some(dest) = runtime::run()? {
        println!("Created {}", dest.display());
    }
    Ok(())
}
