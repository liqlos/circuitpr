mod review { include!(env!("CIRCUIT_RAPIER_REVIEW")); }
mod fixed { include!(env!("CIRCUIT_RAPIER_FIXED")); }

fn main() {
    use std::io::BufRead;
    for line in std::io::stdin().lock().lines() {
        let line = line.unwrap();
        let xs: Vec<_> = line.split('\t').map(|s| f32::from_bits(u32::from_str_radix(s, 16).unwrap())).collect();
        let (velocity, dist, restitution, impulse) = (xs[0], xs[1], xs[2], xs[3]);
        let a = review::SolverContact { dist, restitution, data: review::ContactData { impulse } };
        let b = fixed::SolverContact { dist, restitution, data: fixed::ContactData { impulse } };
        let old = review::contact_rhs(&a, review::Vector(velocity, 0.0), review::Vector(0.0, 0.0), review::Vector(1.0, 0.0), 8.0);
        let new = fixed::contact_rhs(&b, fixed::Vector(velocity, 0.0), fixed::Vector(0.0, 0.0), fixed::Vector(1.0, 0.0), 8.0);
        println!("{:08x}\t{:08x}", old.to_bits(), new.to_bits());
    }
}
