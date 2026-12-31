pub mod rt;
pub mod helpers;
pub mod auto;
pub mod check;
pub mod host;
pub mod ported;
pub mod raw;
/// Every port, one per RVA: the raw ports listed in raw/prefer.txt, then those written by hand, then the converted ones,
/// then the rest of the ones made from machine code.
pub fn ports() -> impl Iterator<Item = &'static rt::Port> {
    let mut met = std::collections::HashSet::new();
    let prefer: std::collections::HashSet<u32> = include_str!("raw/prefer.txt").split_whitespace().filter_map(|x| u32::from_str_radix(x, 16).ok()).collect();
    let first = raw::PORTS.iter().copied().filter(move |p| prefer.contains(&p.rva));
    first.chain(ported::PORTS.iter().chain(auto::PORTS).chain(raw::PORTS).copied()).filter(move |p| met.insert(p.rva))
}
