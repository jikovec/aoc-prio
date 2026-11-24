//! Checked integer coordinates and dense row-major grids.
//!
//! Use `HashMap<Point<N>, T>` for sparse cells and `HashSet<Point<N>>` for
//! sparse occupancy. Both representations can use the same coordinate type.

use crate::search::breadth_first;
use std::error::Error;
use std::fmt;

/// An integer coordinate with a fixed number of axes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Point<const N: usize>(pub [i64; N]);

/// A coordinate containing `[x, y]`, with x increasing right and y down.
pub type Point2 = Point<2>;

impl<const N: usize> Point<N> {
    /// Adds a displacement, returning `None` when any axis overflows.
    pub fn checked_offset(self, delta: [i64; N]) -> Option<Self> {
        let mut values = self.0;
        for (value, amount) in values.iter_mut().zip(delta) {
            *value = value.checked_add(amount)?;
        }
        Some(Self(values))
    }

    /// Returns the sum of the absolute coordinate differences in O(N) time.
    ///
    /// Returns `None` when the sum exceeds `u64::MAX`. With zero axes the
    /// distance is zero.
    pub fn manhattan(self, other: Self) -> Option<u64> {
        self.0
            .into_iter()
            .zip(other.0)
            .try_fold(0_u64, |sum, (a, b)| sum.checked_add(a.abs_diff(b)))
    }
}

/// The four cardinal directions in screen coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Decreasing y.
    North,
    /// Increasing x.
    East,
    /// Increasing y.
    South,
    /// Decreasing x.
    West,
}

impl Direction {
    /// Cardinal directions in clockwise order, starting north.
    pub const ALL: [Self; 4] = [Self::North, Self::East, Self::South, Self::West];

    /// Returns the one-cell displacement in screen coordinates.
    pub fn delta(self) -> [i64; 2] {
        match self {
            Self::North => [0, -1],
            Self::East => [1, 0],
            Self::South => [0, 1],
            Self::West => [-1, 0],
        }
    }

    /// Moves one cell, returning `None` if a coordinate overflows.
    pub fn step(self, origin: Point2) -> Option<Point2> {
        origin.checked_offset(self.delta())
    }
}

/// A violation of a dense grid's shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridError {
    /// A dimension exceeds `i64::MAX` or the cell count exceeds `usize::MAX`.
    DimensionOverflow,
    /// The dimensions disagree with the number of cells in the flat source.
    Length {
        /// Width times height.
        expected: usize,
        /// Number of cells received.
        actual: usize,
    },
    /// A row has a width different from the first row's.
    RaggedRow {
        /// One-based row number.
        row: usize,
        /// Width of the first row.
        expected: usize,
        /// Width received for this row.
        actual: usize,
    },
}

impl fmt::Display for GridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DimensionOverflow => f.write_str("grid dimensions exceed representable bounds"),
            Self::Length { expected, actual } => {
                write!(f, "grid expects {expected} cells, received {actual}")
            }
            Self::RaggedRow {
                row,
                expected,
                actual,
            } => {
                write!(f, "row {row} expects {expected} cells, received {actual}")
            }
        }
    }
}

impl Error for GridError {}

/// A rectangular grid storing rows consecutively in one vector.
///
/// Rows run from left to right, starting at the top. Coordinates are zero-based.
/// A zero width or height represents an empty grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grid<T> {
    width: usize,
    height: usize,
    cells: Vec<T>,
}

impl<T> Grid<T> {
    /// Takes ownership of a flat row-major buffer after validating its shape.
    ///
    /// This performs O(1) work and allocates no additional buffer.
    pub fn from_vec(width: usize, height: usize, cells: Vec<T>) -> Result<Self, GridError> {
        if i64::try_from(width).is_err() || i64::try_from(height).is_err() {
            return Err(GridError::DimensionOverflow);
        }
        let expected = width
            .checked_mul(height)
            .ok_or(GridError::DimensionOverflow)?;
        if cells.len() != expected {
            return Err(GridError::Length {
                expected,
                actual: cells.len(),
            });
        }
        Ok(Self {
            width,
            height,
            cells,
        })
    }

    /// Constructs a grid from equal-length rows in O(cells + rows) time.
    ///
    /// An empty row sequence creates a zero-by-zero grid. Rows of length zero
    /// are allowed when every row is empty.
    pub fn from_rows(rows: impl IntoIterator<Item = Vec<T>>) -> Result<Self, GridError> {
        let mut rows = rows.into_iter();
        let Some(mut cells) = rows.next() else {
            return Self::from_vec(0, 0, Vec::new());
        };
        let width = cells.len();
        let mut height = 1_usize;
        for row in rows {
            height = height.checked_add(1).ok_or(GridError::DimensionOverflow)?;
            if row.len() != width {
                return Err(GridError::RaggedRow {
                    row: height,
                    expected: width,
                    actual: row.len(),
                });
            }
            width
                .checked_mul(height)
                .ok_or(GridError::DimensionOverflow)?;
            cells.extend(row);
        }
        Self::from_vec(width, height, cells)
    }

    /// Returns the number of columns.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Returns the number of rows.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Returns an in-bounds cell in O(1) time.
    pub fn get(&self, point: Point2) -> Option<&T> {
        self.index(point).map(|index| &self.cells[index])
    }

    /// Returns a mutable in-bounds cell in O(1) time.
    pub fn get_mut(&mut self, point: Point2) -> Option<&mut T> {
        self.index(point).map(|index| &mut self.cells[index])
    }

    /// Iterates over valid coordinates in row-major order.
    pub fn positions(&self) -> impl ExactSizeIterator<Item = Point2> + '_ {
        (0..self.cells.len())
            .map(|index| Point([(index % self.width) as i64, (index / self.width) as i64]))
    }

    /// Yields valid cardinal neighbors in north, east, south, west order.
    ///
    /// An out-of-bounds origin yields no neighbors.
    pub fn neighbors4(&self, origin: Point2) -> impl Iterator<Item = Point2> + '_ {
        self.neighbors(origin, Direction::ALL.map(Direction::delta))
    }

    /// Yields valid cardinal and diagonal neighbors in row-major order.
    ///
    /// An out-of-bounds origin yields no neighbors. The origin is excluded.
    pub fn neighbors8(&self, origin: Point2) -> impl Iterator<Item = Point2> + '_ {
        self.neighbors(
            origin,
            [
                [-1, -1],
                [0, -1],
                [1, -1],
                [-1, 0],
                [1, 0],
                [-1, 1],
                [0, 1],
                [1, 1],
            ],
        )
    }

    /// Returns passable cells reachable through cardinal steps, in breadth-first order.
    ///
    /// An invalid or impassable start yields an empty vector. The passability
    /// function must be stable during a traversal, and may be called more than
    /// once for a cell. Uses expected O(v) time and O(v) space for v reachable
    /// cells, assuming constant-time passability tests.
    pub fn flood_fill(&self, start: Point2, passable: impl Fn(Point2, &T) -> bool) -> Vec<Point2> {
        if !self.get(start).is_some_and(|value| passable(start, value)) {
            return Vec::new();
        }
        breadth_first(start, |point| {
            self.neighbors4(*point)
                .filter(|&next| self.get(next).is_some_and(|value| passable(next, value)))
        })
        .map(|(point, _)| point)
        .collect()
    }

    fn index(&self, Point([x, y]): Point2) -> Option<usize> {
        let x = usize::try_from(x).ok()?;
        let y = usize::try_from(y).ok()?;
        if x < self.width && y < self.height {
            Some(y * self.width + x)
        } else {
            None
        }
    }

    fn neighbors<const N: usize>(
        &self,
        origin: Point2,
        offsets: [[i64; 2]; N],
    ) -> impl Iterator<Item = Point2> + '_ {
        self.index(origin)
            .map(|_| offsets)
            .into_iter()
            .flatten()
            .filter_map(move |offset| origin.checked_offset(offset))
            .filter(|&point| self.index(point).is_some())
    }
}
