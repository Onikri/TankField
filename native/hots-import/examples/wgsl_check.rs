//! Parse and validate WGSL files with naga, printing the first error with
//! source context.
//!   cargo run --release -p hots-import --example wgsl_check -- <file.wgsl>...

fn main() {
    for path in std::env::args().skip(1) {
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                println!("{path}: {error}");
                continue;
            }
        };
        let module = match naga::front::wgsl::parse_str(&source) {
            Ok(module) => module,
            Err(error) => {
                println!("{path}: parse\n{}", error.emit_to_string(&source));
                continue;
            }
        };
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::all(),
        );
        match validator.validate(&module) {
            Ok(_) => println!("{path}: valid"),
            Err(error) => println!("{path}: validate\n{}", error.emit_to_string(&source)),
        }
    }
}
