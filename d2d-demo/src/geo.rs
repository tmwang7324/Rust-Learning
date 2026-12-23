//! Basic 3-D vector maths and positions on a spherical Earth.

use std::fmt;
use std::ops::{Add, Mul, Neg, Sub};

/// Mean Earth radius in metres (the Earth is a sphere in this model).
pub const EARTH_RADIUS_M: f64 = 6_371_000.0;
/// Earth's gravitational parameter (GM) in m^3/s^2.
pub const MU_EARTH_M3_S2: f64 = 3.986_004_418e14;
/// Speed of light in m/s.
pub const SPEED_OF_LIGHT_M_S: f64 = 299_792_458.0;

/// A 3-D vector in the Earth-centred frame, in metres (or m/s for velocities).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    /// Component along x.
    pub x: f64,
    /// Component along y.
    pub y: f64,
    /// Component along z.
    pub z: f64,
}

impl Vec3 {
    /// Builds a vector from its components.
    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// Dot product.
    pub fn dot(self, other: Vec3) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// Length of the vector.
    pub fn norm(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// Vector of length 1 pointing the same way. The caller guarantees `self` is not the zero
    /// vector; otherwise the result is NaN.
    pub fn unit(self) -> Vec3 {
        self * (1.0 / self.norm())
    }

    /// Angle between two non-zero vectors, in degrees.
    pub fn angle_between_deg(self, other: Vec3) -> f64 {
        let cos = self.dot(other) / (self.norm() * other.norm());
        // Rounding can leave the cosine a hair outside [-1, 1], where acos would return NaN.
        cos.clamp(-1.0, 1.0).acos().to_degrees()
    }
}

impl Add for Vec3 {
    type Output = Vec3;
    fn add(self, rhs: Vec3) -> Vec3 {
        Vec3::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vec3 {
    type Output = Vec3;
    fn sub(self, rhs: Vec3) -> Vec3 {
        Vec3::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Vec3;
    fn mul(self, k: f64) -> Vec3 {
        Vec3::new(self.x * k, self.y * k, self.z * k)
    }
}

impl Neg for Vec3 {
    type Output = Vec3;
    fn neg(self) -> Vec3 {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

/// A point on the Earth's surface in degrees (north and east positive).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GeoPoint {
    /// Latitude in degrees, north positive.
    pub lat_deg: f64,
    /// Longitude in degrees, east positive.
    pub lon_deg: f64,
}

impl GeoPoint {
    /// Builds a point from latitude and longitude in degrees.
    pub const fn new(lat_deg: f64, lon_deg: f64) -> Self {
        Self { lat_deg, lon_deg }
    }

    /// Position on the spherical Earth at altitude 0.
    // SIMPLIFICATION: non-rotating spherical Earth, so ECI == ECEF and this point never moves.
    pub fn to_ecef(self) -> Vec3 {
        let lat = self.lat_deg.to_radians();
        let lon = self.lon_deg.to_radians();
        Vec3::new(lat.cos() * lon.cos(), lat.cos() * lon.sin(), lat.sin()) * EARTH_RADIUS_M
    }
}

impl fmt::Display for GeoPoint {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let ns = if self.lat_deg >= 0.0 { 'N' } else { 'S' };
        let ew = if self.lon_deg >= 0.0 { 'E' } else { 'W' };
        write!(
            f,
            "{:.2}°{ns} {:.2}°{ew}",
            self.lat_deg.abs(),
            self.lon_deg.abs()
        )
    }
}

/// Elevation of `target` above the local horizon at `ground` (spherical Earth), in degrees.
///
/// The local "up" at a point on a sphere is the direction from the centre, so the elevation is
/// 90 degrees minus the angle between up and the line of sight.
pub fn elevation_deg(ground: Vec3, target: Vec3) -> f64 {
    90.0 - ground.angle_between_deg(target - ground)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_util::assert_close;

    #[test]
    fn point_directly_above_has_elevation_90() {
        let ground = GeoPoint::new(10.0, 20.0).to_ecef();
        let above = ground.unit() * (EARTH_RADIUS_M + 550_000.0);
        assert_close(elevation_deg(ground, above), 90.0, 1e-9);
    }

    #[test]
    fn point_on_the_horizon_has_elevation_0() {
        let ground = Vec3::new(EARTH_RADIUS_M, 0.0, 0.0);
        let target = Vec3::new(EARTH_RADIUS_M, 1_000_000.0, 0.0);
        assert_close(elevation_deg(ground, target), 0.0, 1e-9);
    }

    #[test]
    fn x_and_y_axes_are_90_degrees_apart() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        let y = Vec3::new(0.0, 1.0, 0.0);
        assert_close(x.angle_between_deg(y), 90.0, 1e-9);
    }

    #[test]
    fn parallel_vectors_do_not_produce_nan() {
        // Rounding can push the cosine slightly above 1; the clamp keeps acos defined.
        let v = Vec3::new(0.1, 0.2, 0.3);
        assert_close((v * 3.0).angle_between_deg(v), 0.0, 1e-6);
    }

    #[test]
    fn vector_operators_work() {
        let a = Vec3::new(1.0, 2.0, 3.0);
        let b = Vec3::new(4.0, 5.0, 6.0);
        assert_eq!(a + b, Vec3::new(5.0, 7.0, 9.0));
        assert_eq!(b - a, Vec3::new(3.0, 3.0, 3.0));
        assert_eq!(a * 2.0, Vec3::new(2.0, 4.0, 6.0));
        assert_eq!(-a, Vec3::new(-1.0, -2.0, -3.0));
        assert_close(a.dot(b), 32.0, 0.0);
        assert_close(Vec3::new(3.0, 4.0, 0.0).norm(), 5.0, 1e-12);
    }

    #[test]
    fn to_ecef_lies_on_the_sphere() {
        let p = GeoPoint::new(38.9, -100.5).to_ecef();
        assert_close(p.norm(), EARTH_RADIUS_M, 1e-6);
        // Equator at longitude 0 is on the +x axis.
        let q = GeoPoint::new(0.0, 0.0).to_ecef();
        assert_close(q.x, EARTH_RADIUS_M, 1e-6);
    }

    #[test]
    fn geo_point_display() {
        assert_eq!(GeoPoint::new(38.9, -100.5).to_string(), "38.90°N 100.50°W");
        assert_eq!(
            GeoPoint::new(-33.87, 151.21).to_string(),
            "33.87°S 151.21°E"
        );
    }
}
