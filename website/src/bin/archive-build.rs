use anyhow::{Result, ensure};
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--semantic-input"] {
        return ausfigures::similarity::encoder_input();
    }
    ensure!(
        args.is_empty() || args == ["--baseline"],
        "usage: archive-build [--baseline | --semantic-input]"
    );
    let dir = ausfigures::release::build(!args.is_empty())?;
    println!("Built {}", dir.display());
    Ok(())
}
