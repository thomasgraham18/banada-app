//! The physics of the loose bricks (rapier): the ice and its unseen walls, the
//! cube as one solid block, the buddies as posts, and what bumped into what.

use std::sync::Mutex;

use rapier3d::prelude::*;

use super::camera::CZ;

/// A loose brick is a little smaller than one still in the cube.
pub(super) const B: f32 = 0.8;
pub(super) const BH: f32 = B / 2.0;
pub(super) const STEP: f32 = 1.0 / 60.0;
/// The cube stands turned by this.
pub(super) const YAW: f32 = std::f32::consts::FRAC_PI_4;

/// Who is in the way of whom.
pub(super) const FIXED: Group = Group::GROUP_1;
pub(super) const BRICK: Group = Group::GROUP_2;
pub(super) const CUBE: Group = Group::GROUP_3;

/// What a collider is, kept in its user data.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Thing {
    Floor,
    Wall,
    Cube,
    Brick(u64),
    Bud(u64),
}

impl Thing {
    fn word(self) -> u128 {
        let (kind, id) = match self {
            Thing::Floor => (0, 0),
            Thing::Wall => (1, 0),
            Thing::Cube => (2, 0),
            Thing::Brick(id) => (3, id),
            Thing::Bud(id) => (4, id),
        };
        (kind << 64) | u128::from(id)
    }

    fn read(word: u128) -> Thing {
        let id = word as u64;
        match word >> 64 {
            0 => Thing::Floor,
            2 => Thing::Cube,
            3 => Thing::Brick(id),
            4 => Thing::Bud(id),
            _ => Thing::Wall,
        }
    }
}

/// Two things that have just met, and how hard.
pub(super) struct Bump {
    pub a: Thing,
    pub b: Thing,
    pub speed: f32,
}

#[derive(Default)]
struct Met(Mutex<Vec<(ColliderHandle, ColliderHandle)>>);

impl EventHandler for Met {
    fn handle_collision_event(&self, _: &RigidBodySet, _: &ColliderSet, event: CollisionEvent, _: Option<&ContactPair>) {
        if let (CollisionEvent::Started(a, b, _), Ok(mut met)) = (event, self.0.lock()) {
            met.push((a, b));
        }
    }

    fn handle_contact_force_event(&self, _: Real, _: &RigidBodySet, _: &ColliderSet, _: &ContactPair, _: Real) {}

    fn handle_soft_body_tear_event(&self, _: &SoftBodySet, _: &SoftBodyTearEvent) {}
}

fn groups(mine: Group, against: Group) -> InteractionGroups {
    InteractionGroups::new(mine, against, InteractionTestMode::And)
}

fn surface(shape: ColliderBuilder, what: Thing) -> ColliderBuilder {
    shape.friction(0.42).restitution(0.24).user_data(what.word())
}

pub(super) struct World {
    pub phys: PhysicsWorld,
    met: Met,
    /// Floor, ceiling, left, right, back, front.
    walls: [ColliderHandle; 6],
}

impl Default for World {
    fn default() -> Self {
        let mut phys = PhysicsWorld::new();
        phys.gravity = Vector::new(0.0, -30.0, 0.0);
        phys.integration_parameters.dt = STEP;
        phys.integration_parameters.num_solver_iterations = 8;
        let walls = std::array::from_fn(|i| {
            let what = if i == 0 { Thing::Floor } else { Thing::Wall };
            let shape = surface(ColliderBuilder::cuboid(20.0, 5.0, 20.0), what);
            let shape = if (2..4).contains(&i) { surface(ColliderBuilder::cuboid(5.0, 20.0, 20.0), what) } else if i >= 4 { surface(ColliderBuilder::cuboid(20.0, 20.0, 5.0), what) } else { shape };
            phys.colliders.insert(shape.collision_groups(groups(FIXED, BRICK)))
        });
        let cube = surface(ColliderBuilder::cuboid(1.5, 1.5, 1.5), Thing::Cube)
            .translation(Vector::new(0.0, 1.5, CZ))
            .rotation(Vector::new(0.0, YAW, 0.0))
            .collision_groups(groups(CUBE, BRICK));
        phys.colliders.insert(cube);
        let mut world = World { phys, met: Met::default(), walls };
        world.fit(4.0, -3.0, 3.0, 8.0);
        world
    }
}

impl World {
    /// The walls stand where the room ends.
    pub fn fit(&mut self, hw: f32, d0: f32, d1: f32, roof: f32) {
        let at = [
            Vector::new(0.0, -5.0, 0.0),
            Vector::new(0.0, roof + 5.0, 0.0),
            Vector::new(-hw - 5.0, 0.0, 0.0),
            Vector::new(hw + 5.0, 0.0, 0.0),
            Vector::new(0.0, 0.0, d0 - 5.0),
            Vector::new(0.0, 0.0, d1 + 5.0),
        ];
        for (wall, at) in self.walls.into_iter().zip(at) {
            if let Some(wall) = self.phys.colliders.get_mut(wall) {
                wall.set_translation(at);
            }
        }
    }

    /// A loose brick. It isn't in the cube's way until it has left it.
    pub fn brick(&mut self, id: u64, at: Vector, vel: Vector, spin: Vector, yaw: f32) -> (RigidBodyHandle, ColliderHandle) {
        let body = RigidBodyBuilder::dynamic()
            .translation(at)
            .rotation(Vector::new(0.0, yaw, 0.0))
            .linvel(vel)
            .angvel(spin)
            .linear_damping(0.04)
            .angular_damping(0.12);
        let shape = surface(ColliderBuilder::cuboid(BH, BH, BH), Thing::Brick(id))
            .mass(1.0)
            .collision_groups(groups(BRICK, FIXED.union(BRICK)))
            .active_events(ActiveEvents::COLLISION_EVENTS);
        let (body, shape) = self.phys.insert(body, shape);
        if let Some(body) = self.phys.bodies.get_mut(body) {
            may_sleep(body, true);
        }
        (body, shape)
    }

    pub fn bud(&mut self, id: u64) -> ColliderHandle {
        let shape = surface(ColliderBuilder::cuboid(0.55, 0.9, 0.3), Thing::Bud(id)).collision_groups(groups(FIXED, BRICK));
        self.phys.colliders.insert(shape)
    }

    /// Something that stands still, its middle at `middle`.
    pub fn still(&mut self, id: u64, shape: ColliderBuilder, middle: Vector, yaw: f32) -> ColliderHandle {
        let shape = surface(shape, Thing::Bud(id))
            .translation(middle)
            .rotation(Vector::new(0.0, yaw, 0.0))
            .collision_groups(groups(FIXED, BRICK));
        self.phys.colliders.insert(shape)
    }

    pub fn put(&mut self, post: ColliderHandle, at: Vector) {
        if let Some(post) = self.phys.colliders.get_mut(post) {
            post.set_translation(at);
        }
    }

    /// What a brick's collider may run into.
    pub fn against(&mut self, shape: ColliderHandle, against: Group) {
        if let Some(shape) = self.phys.colliders.get_mut(shape) {
            shape.set_collision_groups(groups(BRICK, against));
        }
    }

    pub fn remove_body(&mut self, body: RigidBodyHandle) {
        self.phys.remove_body(body);
    }

    pub fn remove_post(&mut self, post: ColliderHandle) {
        self.phys.remove_collider(post);
    }

    fn what(&self, shape: ColliderHandle) -> Option<Thing> {
        self.phys.colliders.get(shape).map(|c| Thing::read(c.user_data))
    }

    fn speed(&self, shape: ColliderHandle, before: &[(RigidBodyHandle, Vector)]) -> Vector {
        let body = self.phys.colliders.get(shape).and_then(|c| c.parent());
        body.and_then(|b| before.iter().find(|(h, _)| *h == b)).map_or(Vector::ZERO, |(_, v)| *v)
    }

    /// One step. Says what has just met.
    pub fn step(&mut self) -> Vec<Bump> {
        let before: Vec<_> = self.phys.bodies.iter().map(|(h, b)| (h, b.linvel())).collect();
        self.phys.step_with_events(&(), &self.met);
        let met = self.met.0.lock().map(|mut m| std::mem::take(&mut *m)).unwrap_or_default();
        met.into_iter()
            .filter_map(|(a, b)| {
                let apart = self.speed(a, &before) - self.speed(b, &before);
                let normal = self.phys.narrow_phase.contact_pair(a, b).and_then(|p| p.manifolds().first().map(|m| m.data.normal));
                let speed = normal.map_or(apart.length(), |n| apart.dot(n).abs());
                Some(Bump { a: self.what(a)?, b: self.what(b)?, speed })
            })
            .collect()
    }

    /// Whether a brick is down: on the ice, or on a brick below it.
    pub fn rests(&self, shape: ColliderHandle, height: f32) -> bool {
        self.phys.narrow_phase.contact_pairs_with(shape).filter(|p| p.has_any_active_contact()).any(|p| {
            let other = if p.collider1 == shape { p.collider2 } else { p.collider1 };
            match self.what(other) {
                Some(Thing::Floor) => true,
                Some(Thing::Brick(_)) => self.phys.colliders.get(other).is_some_and(|c| c.translation().y < height - BH - 0.1),
                _ => false,
            }
        })
    }
}

/// A brick that has settled stops being worked out; a held one never does.
pub(super) fn may_sleep(body: &mut RigidBody, may: bool) {
    let activation = body.activation_mut();
    activation.normalized_linear_threshold = if may { 0.35 } else { -1.0 };
    activation.angular_threshold = if may { 0.35 } else { -1.0 };
    activation.time_until_sleep = 0.35;
}
