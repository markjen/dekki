//! Binary entrypoint for `dekki`.

fn main() {
    std::process::exit(dekki_cli::cli::run(std::env::args().skip(1).collect()));
}
