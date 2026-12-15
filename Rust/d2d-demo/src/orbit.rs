//! Circular two-body orbits and the broadcast ephemeris.

use crate::error::ConfigError;
use crate::geo::{EARTH_RADIUS_M, GeoPoint, MU_EARTH_M3_S2, Vec3};
use crate::ids::SatId;

/// Position and velocity of a satellite at one instant.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StateVector {
    /// Position in metres.
    pub position: Vec3,
    /// Velocity in m/s.
    pub velocity: Vec3,
}

/// A circular two-body orbit. Fields are private so they stay mutually consistent
/// (for example `mean_motion_rad_s` always matches `radius_m`).
// SIMPLIFICATION: circular orbit, two-body gravity only (no J2, drag or Earth rotation).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CircularOrbit {
    radius_m: f64,
    inclination_rad: f64,
    raan_rad: f64,
    arg_lat_epoch_rad: f64,
    mean_motion_rad_s: f64,
}

impl CircularOrbit {
    /// Builds an orbit from altitude, inclination, right ascension of the ascending node and the
    /// argument of latitude at t = 0 (all angles in degrees).
    pub fn new(
        altitude_m: f64,
        inclination_deg: f64,
        raan_deg: f64,
        arg_lat_epoch_deg: f64,
    ) -> Result<Self, ConfigError> {
        // Written so that NaN and infinity are rejected as well as zero and negative values.
        if !(altitude_m.is_finite() && altitude_m > 0.0) {
            return Err(ConfigError::InvalidAltitude { altitude_m });
        }
        let radius_m = EARTH_RADIUS_M + altitude_m;
        Ok(Self {
            radius_m,
            inclination_rad: inclination_deg.to_radians(),
            raan_rad: raan_deg.to_radians(),
            arg_lat_epoch_rad: arg_lat_epoch_deg.to_radians(),
            // Kepler's third law for a circular orbit: n = sqrt(mu / r^3).
            mean_motion_rad_s: (MU_EARTH_M3_S2 / radius_m.powi(3)).sqrt(),
        })
    }

    /// Orbit whose ascending pass goes directly over `target` at `t_overhead_s`.
    ///
    /// Because the Earth does not rotate in this model, the ground track is fixed in space, so we
    /// can solve for the node (RAAN) and the starting phase in closed form.
    pub fn passing_over(
        altitude_m: f64,
        inclination_deg: f64,
        target: GeoPoint,
        t_overhead_s: f64,
    ) -> Result<Self, ConfigError> {
        let lat = target.lat_deg.to_radians();
        let incl = inclination_deg.to_radians();
        // sin(lat) = sin(i) sin(u); this has no solution above the inclination.
        let sin_u = lat.sin() / incl.sin();
        // `is_finite` also rejects NaN, which a zero inclination would produce (0 / 0).
        if !sin_u.is_finite() || sin_u.abs() > 1.0 {
            return Err(ConfigError::LatitudeNotReachable {
                lat_deg: target.lat_deg,
                inclination_deg,
            });
        }
        // Ascending pass: the satellite is moving north, so cos(u) >= 0.
        let u = sin_u.asin();
        let delta_lon = (incl.cos() * u.sin()).atan2(u.cos());
        let raan_deg = target.lon_deg - delta_lon.to_degrees();
        let mut orbit = Self::new(altitude_m, inclination_deg, raan_deg, 0.0)?;
        orbit.arg_lat_epoch_rad = u - orbit.mean_motion_rad_s * t_overhead_s;
        Ok(orbit)
    }

    /// Copy of this orbit with the satellite displaced along its track by `error_m` metres.
    /// Takes `self` by value: the type is `Copy`, so the caller keeps its original.
    pub fn with_along_track_error(mut self, error_m: f64) -> Self {
        // Arc length = radius * angle, so a distance maps to a phase shift of error / radius.
        self.arg_lat_epoch_rad += error_m / self.radius_m;
        self
    }

    /// Position and velocity at `t_s` seconds after the scenario epoch.
    pub fn state_at(&self, t_s: f64) -> StateVector {
        let u = self.arg_lat_epoch_rad + self.mean_motion_rad_s * t_s;
        // P points at the ascending node, Q is 90 degrees ahead of it within the orbit plane.
        let (sin_o, cos_o) = self.raan_rad.sin_cos();
        let (sin_i, cos_i) = self.inclination_rad.sin_cos();
        let p = Vec3::new(cos_o, sin_o, 0.0);
        let q = Vec3::new(-sin_o * cos_i, cos_o * cos_i, sin_i);
        let (sin_u, cos_u) = u.sin_cos();
        StateVector {
            position: (p * cos_u + q * sin_u) * self.radius_m,
            velocity: (p * -sin_u + q * cos_u) * (self.radius_m * self.mean_motion_rad_s),
        }
    }

    /// Height above the (spherical) Earth surface in metres.
    pub fn altitude_m(&self) -> f64 {
        self.radius_m - EARTH_RADIUS_M
    }

    /// Time for one revolution, in seconds.
    pub fn period_s(&self) -> f64 {
        std::f64::consts::TAU / self.mean_motion_rad_s
    }
}

/// Broadcast prediction of a satellite's orbit (the SIB19-like data phones and the NOC use).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ephemeris {
    /// Which satellite this prediction describes.
    pub sat: SatId,
    /// The predicted orbit (may differ slightly from the satellite's true orbit).
    pub orbit: CircularOrbit,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geo::elevation_deg;
    use crate::test_util::assert_close;

    const ALT_M: f64 = 550_000.0;

    fn sample() -> CircularOrbit {
        CircularOrbit::new(ALT_M, 53.0, 40.0, 10.0).unwrap()
    }

    #[test]
    fn position_radius_is_earth_radius_plus_altitude() {
        for t in [0.0, 123.0, 1_000.0, 5_000.0] {
            assert_close(
                sample().state_at(t).position.norm(),
                EARTH_RADIUS_M + ALT_M,
                1e-3,
            );
        }
    }

    #[test]
    fn speed_matches_circular_orbit_speed() {
        let r = EARTH_RADIUS_M + ALT_M;
        for t in [0.0, 777.0, 3_000.0] {
            assert_close(
                sample().state_at(t).velocity.norm(),
                (MU_EARTH_M3_S2 / r).sqrt(),
                1e-6,
            );
        }
    }

    #[test]
    fn velocity_is_perpendicular_to_position() {
        let s = sample().state_at(321.0);
        assert_close(s.position.dot(s.velocity), 0.0, 1e-3);
    }

    #[test]
    fn rejects_non_positive_altitude() {
        let err = CircularOrbit::new(0.0, 53.0, 0.0, 0.0).unwrap_err();
        assert!(matches!(err, ConfigError::InvalidAltitude { .. }));
    }

    #[test]
    fn rejects_non_finite_altitude() {
        for bad in [f64::NAN, f64::INFINITY] {
            let err = CircularOrbit::new(bad, 53.0, 0.0, 0.0).unwrap_err();
            assert!(matches!(err, ConfigError::InvalidAltitude { .. }));
        }
    }

    #[test]
    fn passing_over_puts_the_satellite_at_zenith() {
        let target = GeoPoint::new(38.9, -100.5);
        let orbit = CircularOrbit::passing_over(ALT_M, 53.0, target, 60.0).unwrap();
        let el = elevation_deg(target.to_ecef(), orbit.state_at(60.0).position);
        assert_close(el, 90.0, 1e-6);
    }

    #[test]
    fn passing_over_works_south_of_the_equator() {
        let target = GeoPoint::new(-20.0, 30.0);
        let orbit = CircularOrbit::passing_over(ALT_M, 53.0, target, 100.0).unwrap();
        let el = elevation_deg(target.to_ecef(), orbit.state_at(100.0).position);
        assert_close(el, 90.0, 1e-6);
    }

    #[test]
    fn unreachable_latitude_is_an_error() {
        let err =
            CircularOrbit::passing_over(ALT_M, 53.0, GeoPoint::new(60.0, 0.0), 0.0).unwrap_err();
        assert!(matches!(err, ConfigError::LatitudeNotReachable { .. }));
    }

    #[test]
    fn along_track_error_shifts_position_by_that_distance() {
        let orbit = sample();
        let shifted = orbit.with_along_track_error(150.0);
        let gap = (shifted.state_at(0.0).position - orbit.state_at(0.0).position).norm();
        assert_close(gap, 150.0, 1.0);
    }

    #[test]
    fn period_at_550_km_is_about_5730_s() {
        assert_close(sample().period_s(), 5_730.0, 5.0);
        assert_close(sample().altitude_m(), ALT_M, 1e-6);
    }
}
