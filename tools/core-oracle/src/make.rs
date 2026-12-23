//! Makes files of random calls, most of which are right but for one thing.
use std::path::Path;

mod pipelines;
mod render;
mod rays;

pub struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// Less than `n`.
    pub fn below(&mut self, n: u64) -> u64 { self.next() % n }
    /// Once in `n` times.
    pub fn one_in(&mut self, n: u64) -> bool { self.below(n) == 0 }
    pub fn pick<'a, T>(&mut self, all: &'a [T]) -> &'a T { &all[self.below(all.len() as u64) as usize] }
}

pub fn all(what: &str, to: &Path, seed: u64, files: u64) {
    let make = match what {
        "pipelines" => pipelines::file,
        "render" => render::file,
        "rays" => rays::file,
        _ => panic!("nothing makes {what}"),
    };
    std::fs::create_dir_all(to).unwrap();
    for i in 0..files {
        let mut r = Rng(seed.wrapping_mul(1_000_003).wrapping_add(i));
        std::fs::write(to.join(format!("{what}-{seed}-{i:04}.calls")), make(&mut r)).unwrap();
    }
}
