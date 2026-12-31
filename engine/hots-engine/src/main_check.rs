fn main() {
    let ports: Vec<_> = hots_engine::ports().collect();
    std::process::exit(!hots_engine::check::main(&ports) as i32)
}
