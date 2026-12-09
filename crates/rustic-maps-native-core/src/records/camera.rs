//! Camera pose values: the plain-data shape the camera interaction answers.

use super::geometry::GeographicCoordinate;
use crate::error::SdkError;

/// A map camera pose as plain data: center, zoom level, bearing and pitch.
///
/// The pose is the contract's value shape for camera reads and interaction
/// answers. A pose handed back to the SDK is validated and clamped exactly like
/// the anchored camera constructor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CameraPose {
    /// Center latitude in decimal degrees.
    pub latitude_degrees: f64,
    /// Center longitude in decimal degrees.
    pub longitude_degrees: f64,
    /// Zoom level, clamped to the valid range by the interaction.
    pub zoom_level: f64,
    /// Bearing in degrees clockwise from true north, wrapped into `[0, 360)`.
    pub bearing_degrees: f64,
    /// Pitch in degrees; zero is top-down, clamped to the valid range.
    pub pitch_degrees: f64,
}

impl CameraPose {
    /// Builds the pose from one anchored camera's readback.
    pub(crate) fn from_map_camera(map_camera: &crate::camera::MapCamera) -> Self {
        let center = map_camera.center();
        Self {
            latitude_degrees: center.latitude,
            longitude_degrees: center.longitude,
            zoom_level: map_camera.zoom_level(),
            bearing_degrees: map_camera.bearing_degrees(),
            pitch_degrees: map_camera.pitch_degrees(),
        }
    }

    /// Builds the anchored camera at this pose, rejecting an invalid center
    /// and clamping zoom and pitch like the camera constructor.
    pub(crate) fn into_map_camera(self) -> Result<crate::camera::MapCamera, SdkError> {
        crate::camera::MapCamera::new(
            GeographicCoordinate {
                latitude: self.latitude_degrees,
                longitude: self.longitude_degrees,
            },
            self.zoom_level,
            self.bearing_degrees,
            self.pitch_degrees,
        )
    }
}
