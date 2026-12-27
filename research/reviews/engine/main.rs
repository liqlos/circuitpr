mod review;
mod fixed;

fn main() {
    let mut total = 0;
    let mut differences = 0;
    for velocity in [-8.0, -4.0, -1.0, 0.0, 1.0] {
        for dist in [-0.25, 0.0, 0.125, 0.25] {
            for restitution in [0.0, 0.5, 1.0] {
                for impulse in [0.0, 1.0] {
                    let a = review::SolverContact {
                        dist, restitution, data: review::ContactData { impulse },
                    };
                    let b = fixed::SolverContact {
                        dist, restitution, data: fixed::ContactData { impulse },
                    };
                    let old = review::contact_rhs(
                        &a, review::Vector(velocity, 0.0), review::Vector(0.0, 0.0),
                        review::Vector(1.0, 0.0), 8.0,
                    );
                    let new = fixed::contact_rhs(
                        &b, fixed::Vector(velocity, 0.0), fixed::Vector(0.0, 0.0),
                        fixed::Vector(1.0, 0.0), 8.0,
                    );
                    let bounce = a.is_bouncy();
                    let expected = (1.0 + if bounce { restitution } else { 0.0 }) * velocity
                        + dist.max(0.0) * 8.0;
                    assert_eq!(new, expected);
                    assert_eq!(old != new, bounce && dist > 0.0);
                    total += 1;
                    if old != new {
                        differences += 1;
                    }
                }
            }
        }
    }
    let old = review::contact_rhs(
        &review::SolverContact {
            dist: 0.125, restitution: 0.5, data: review::ContactData { impulse: 0.0 },
        },
        review::Vector(-4.0, 0.0), review::Vector(0.0, 0.0), review::Vector(1.0, 0.0), 8.0,
    );
    let new = fixed::contact_rhs(
        &fixed::SolverContact {
            dist: 0.125, restitution: 0.5, data: fixed::ContactData { impulse: 0.0 },
        },
        fixed::Vector(-4.0, 0.0), fixed::Vector(0.0, 0.0), fixed::Vector(1.0, 0.0), 8.0,
    );
    println!("velocity=-4 dist=0.125 restitution=0.5 impulse=0 inv_dt=8: {old} -> {new}");
    println!("{total} cases, {differences} differing RHS values");
}
