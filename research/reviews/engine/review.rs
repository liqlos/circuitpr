pub type Real = f32;

#[derive(Clone, Copy)]
pub struct Vector(pub f32, pub f32);

impl std::ops::Sub for Vector {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self(self.0 - rhs.0, self.1 - rhs.1)
    }
}

impl Vector {
    pub fn dot(&self, rhs: &Self) -> Real {
        self.0 * rhs.0 + self.1 * rhs.1
    }
}

#[derive(Clone, Copy)]
pub struct ContactData { pub impulse: Real }

#[derive(Clone, Copy)]
pub struct SolverContact {
    pub dist: Real,
    pub restitution: Real,
    pub data: ContactData,
}

impl SolverContact {
    pub fn is_bouncy(&self) -> bool {
        let is_new = self.data.impulse == 0.0;
        if is_new {
            // Treat new collisions as bouncing at first, unless we have zero restitution.
            self.restitution > 0.0
        } else {
            // If the contact is still here one step later, it is now a resting contact.
            // The exception is very high restitutions, which can never rest
            self.restitution >= 1.0
        }
    }
}

pub fn contact_rhs(manifold_point: &SolverContact, vel1: Vector, vel2: Vector,
                   force_dir1: Vector, inv_dt: Real) -> Real {
    let rhs = if manifold_point.is_bouncy() {
        (1.0 + manifold_point.restitution) * (vel1 - vel2).dot(&force_dir1)
    } else {
        (vel1 - vel2).dot(&force_dir1) + manifold_point.dist.max(0.0) * inv_dt
    };
    rhs
}
