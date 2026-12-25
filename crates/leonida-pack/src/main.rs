use anyhow::Result;
use std::env;

fn main() -> Result<()> {
    leonida_pack::run(&env::args().skip(1).collect::<Vec<_>>())
}
