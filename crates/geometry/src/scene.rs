use serde::{Deserialize, Serialize};

use crate::primitives::{GeometryError, Point, Vector};
use crate::transform::Transform;

/// Identifier for a point node in a dynamic geometry scene.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct PointId(pub usize);

/// Definition of a scene point.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PointDefinition {
    /// Free point directly controlled by the user.
    Free(Point),
    /// Midpoint of two existing points.
    Midpoint(PointId, PointId),
    /// Translation of an existing point by a vector.
    Translated(PointId, Vector),
    /// Transform of an existing point.
    Transformed(PointId, TransformDefinition),
}

/// Serializable transform definitions used by the scene.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TransformDefinition {
    /// Translation by `(dx, dy)`.
    Translation { dx: f64, dy: f64 },
    /// Rotation around origin by radians.
    Rotation { radians: f64 },
    /// Scaling around origin.
    Scaling { sx: f64, sy: f64 },
}

impl TransformDefinition {
    fn to_transform(&self) -> Transform {
        match *self {
            Self::Translation { dx, dy } => Transform::translation(dx, dy),
            Self::Rotation { radians } => Transform::rotation(radians),
            Self::Scaling { sx, sy } => Transform::scaling(sx, sy),
        }
    }
}

/// A minimal dynamic geometry scene.
///
/// Point definitions reference earlier point ids. Updating a free point causes
/// all dependent points to recompute on demand.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct GeometryScene {
    points: Vec<PointDefinition>,
}

impl GeometryScene {
    /// Creates an empty scene.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::GeometryScene;
    ///
    /// assert!(GeometryScene::new().is_empty());
    /// ```
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns true when the scene contains no points.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::GeometryScene;
    ///
    /// assert!(GeometryScene::new().is_empty());
    /// ```
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// Adds a free point.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{GeometryScene, Point};
    ///
    /// let mut scene = GeometryScene::new();
    /// let id = scene.add_free_point(Point::new(1.0, 2.0));
    /// assert_eq!(scene.point(id).unwrap(), Point::new(1.0, 2.0));
    /// ```
    pub fn add_free_point(&mut self, point: Point) -> PointId {
        self.push(PointDefinition::Free(point))
    }

    /// Adds a dependent midpoint.
    ///
    /// # Errors
    ///
    /// Returns an error when either referenced point id is unknown.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{GeometryScene, Point};
    ///
    /// let mut scene = GeometryScene::new();
    /// let a = scene.add_free_point(Point::new(0.0, 0.0));
    /// let b = scene.add_free_point(Point::new(2.0, 0.0));
    /// let mid = scene.add_midpoint(a, b).unwrap();
    /// assert_eq!(scene.point(mid).unwrap(), Point::new(1.0, 0.0));
    /// ```
    pub fn add_midpoint(&mut self, a: PointId, b: PointId) -> Result<PointId, GeometryError> {
        self.ensure_point(a)?;
        self.ensure_point(b)?;
        Ok(self.push(PointDefinition::Midpoint(a, b)))
    }

    /// Adds a point translated from another point.
    ///
    /// # Errors
    ///
    /// Returns an error when the referenced point id is unknown.
    pub fn add_translated_point(
        &mut self,
        source: PointId,
        vector: Vector,
    ) -> Result<PointId, GeometryError> {
        self.ensure_point(source)?;
        Ok(self.push(PointDefinition::Translated(source, vector)))
    }

    /// Adds a transformed point.
    ///
    /// # Errors
    ///
    /// Returns an error when the referenced point id is unknown.
    pub fn add_transformed_point(
        &mut self,
        source: PointId,
        transform: TransformDefinition,
    ) -> Result<PointId, GeometryError> {
        self.ensure_point(source)?;
        Ok(self.push(PointDefinition::Transformed(source, transform)))
    }

    /// Updates a free point.
    ///
    /// # Errors
    ///
    /// Returns an error if the id is unknown or does not refer to a free point.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::{GeometryScene, Point};
    ///
    /// let mut scene = GeometryScene::new();
    /// let id = scene.add_free_point(Point::new(0.0, 0.0));
    /// scene.set_free_point(id, Point::new(1.0, 0.0)).unwrap();
    /// assert_eq!(scene.point(id).unwrap(), Point::new(1.0, 0.0));
    /// ```
    pub fn set_free_point(&mut self, id: PointId, point: Point) -> Result<(), GeometryError> {
        match self.points.get_mut(id.0) {
            Some(PointDefinition::Free(value)) => {
                *value = point;
                Ok(())
            }
            Some(_) => Err(GeometryError::InvalidObjectKind),
            None => Err(GeometryError::UnknownObject(id.0)),
        }
    }

    /// Resolves a point position by recursively evaluating its dependencies.
    ///
    /// # Errors
    ///
    /// Returns an error when the id is unknown.
    pub fn point(&self, id: PointId) -> Result<Point, GeometryError> {
        self.ensure_point(id)?;
        self.resolve_point(id)
    }

    /// Returns the stored point definitions.
    ///
    /// # Examples
    ///
    /// ```
    /// use graphcalc_geometry::GeometryScene;
    ///
    /// assert_eq!(GeometryScene::new().point_definitions().len(), 0);
    /// ```
    #[must_use]
    pub fn point_definitions(&self) -> &[PointDefinition] {
        &self.points
    }

    fn push(&mut self, definition: PointDefinition) -> PointId {
        let id = PointId(self.points.len());
        self.points.push(definition);
        id
    }

    fn ensure_point(&self, id: PointId) -> Result<(), GeometryError> {
        if id.0 < self.points.len() {
            Ok(())
        } else {
            Err(GeometryError::UnknownObject(id.0))
        }
    }

    fn resolve_point(&self, id: PointId) -> Result<Point, GeometryError> {
        match self
            .points
            .get(id.0)
            .ok_or(GeometryError::UnknownObject(id.0))?
        {
            PointDefinition::Free(point) => Ok(*point),
            PointDefinition::Midpoint(a, b) => {
                Ok(self.resolve_point(*a)?.midpoint(self.resolve_point(*b)?))
            }
            PointDefinition::Translated(source, vector) => {
                Ok(self.resolve_point(*source)? + *vector)
            }
            PointDefinition::Transformed(source, transform) => Ok(transform
                .to_transform()
                .apply_point(self.resolve_point(*source)?)),
        }
    }
}
