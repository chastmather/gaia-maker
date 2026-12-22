//! This module provide functions for 2d tile map

mod shape;
pub use shape::*;

use serde::{Deserialize, Serialize};

use std::fmt;
use std::ops::{Add, Deref, DerefMut, Index, IndexMut, Mul, Range, Sub};

const OUT_OF_BOUNDS_ERR_MSG: &str = "Array2d: index out of bounds";

/// Represents coordinates on a 2D array
#[derive(
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Clone,
    Copy,
    Debug,
    Serialize,
    Deserialize,
    derive_more::Constructor,
    Default
)]
pub struct Coords(pub i32, pub i32);

impl Coords {
    /// Iterate from (0, 0) to (self.0 - 1, self.1 - 1)
    pub fn iter_from_zero(self) -> RectIter {
        assert!(self.0 > 1);
        assert!(self.1 > 1);
        RectIter::new((0, 0), (self.0 - 1, self.1 - 1))
    }

    /// Calculate Manhattan distance between two points
    pub fn mdistance(self, another: Coords) -> i32 {
        (self.0 - another.0).abs() + (self.1 - another.1).abs()
    }

    /// Calculate Chebyshev distance between two points
    pub fn cdistance(self, another: Coords) -> i32 {
        (self.0 - another.0).abs().max((self.1 - another.1).abs())
    }

    /// Calculate square of distance between two points
    pub fn distance2(self, another: Coords) -> f32 {
        let x = (self.0 - another.0) as f32;
        let y = (self.1 - another.1) as f32;
        x * x + y * y
    }

    /// Gien tile is adjacent or not
    pub fn is_adjacent(self, another: Coords) -> bool {
        if self == another {
            false
        } else {
            let diff_x = (self.0 - another.0).abs();
            let diff_y = (self.1 - another.1).abs();
            (diff_x == 0 || diff_x == 1) && (diff_y == 0 || diff_y == 1)
        }
    }

    /// Calculate from index and size (width, height)
    pub fn from_index_size(index: usize, size: (usize, usize)) -> Self {
        let x = index % size.0;
        let y = index / size.0;
        Self(x as i32, y as i32)
    }
}

impl From<(i32, i32)> for Coords {
    #[inline]
    fn from(p: (i32, i32)) -> Coords {
        Coords(p.0, p.1)
    }
}

impl Add for Coords {
    type Output = Coords;
    #[inline]
    fn add(self, other: Coords) -> Coords {
        Coords(self.0 + other.0, self.1 + other.1)
    }
}

impl Add<(i32, i32)> for Coords {
    type Output = Coords;
    #[inline]
    fn add(self, other: (i32, i32)) -> Coords {
        Coords(self.0 + other.0, self.1 + other.1)
    }
}

impl Sub for Coords {
    type Output = Coords;
    #[inline]
    fn sub(self, other: Coords) -> Coords {
        Coords(self.0 - other.0, self.1 - other.1)
    }
}

impl Sub<(i32, i32)> for Coords {
    type Output = Coords;
    #[inline]
    fn sub(self, other: (i32, i32)) -> Coords {
        Coords(self.0 - other.0, self.1 - other.1)
    }
}

impl Mul<i32> for Coords {
    type Output = Coords;
    #[inline]
    fn mul(self, other: i32) -> Coords {
        Coords(self.0 * other, self.1 * other)
    }
}

impl PartialEq<(i32, i32)> for Coords {
    fn eq(&self, other: &(i32, i32)) -> bool {
        self.0 == other.0 && self.1 == other.1
    }
}

impl fmt::Display for Coords {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({}, {})", self.0, self.1)
    }
}

/// Base type for 2D map
#[derive(Clone, Serialize, Deserialize, Default)]
pub struct Array2d<T> {
    w: usize,
    h: usize,
    v: Vec<T>,
}

impl<T> Array2d<T> {
    pub fn from_fn<F>(w: usize, h: usize, f: F) -> Array2d<T>
    where
        F: FnMut((usize, usize)) -> T,
    {
        let len = (w * h) as usize;
        let mut v = Vec::with_capacity(len);
        let mut f = f;

        for y in 0..h {
            for x in 0..w {
                v.push(f((x, y)));
            }
        }

        assert!(v.len() == len);

        Array2d { w, h, v }
    }

    pub fn sides(&self) -> (usize, usize) {
        (self.w, self.h)
    }

    /// If pos is out of range, returns None.
    pub fn get<P: Into<Coords>>(&self, p: P) -> Option<&T> {
        let p = p.into();
        if self.in_range(p) {
            Some(&self[p])
        } else {
            None
        }
    }

    pub fn iter_with_idx(&self) -> Array2dIterWithIdx<'_, T> {
        Array2dIterWithIdx {
            array: self,
            index: 0,
        }
    }

    pub fn iter_idx(&self) -> RectIter {
        let w = i32::try_from(self.w).expect("Array2d width exceeds i32");
        let h = i32::try_from(self.h).expect("Array2d height exceeds i32");
        RectIter::new(Coords(0, 0), Coords(w - 1, h - 1))
    }

    pub fn in_range<P: Into<Coords>>(&self, p: P) -> bool {
        let p = p.into();
        (0..self.w).contains(&(p.0 as usize)) && (0..self.h).contains(&(p.1 as usize))
    }
}

impl<T> IntoIterator for Array2d<T> {
    type Item = T;
    type IntoIter = std::vec::IntoIter<T>;

    fn into_iter(self) -> Self::IntoIter {
        self.v.into_iter()
    }
}

impl<'a, T> IntoIterator for &'a Array2d<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.v.iter()
    }
}

impl<'a, T> IntoIterator for &'a mut Array2d<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.v.iter_mut()
    }
}

impl<T> Deref for Array2d<T> {
    type Target = [T];

    #[inline]
    fn deref(&self) -> &[T] {
        &self.v
    }
}

impl<T> DerefMut for Array2d<T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.v
    }
}

impl<T> AsRef<[T]> for Array2d<T> {
    fn as_ref(&self) -> &[T] {
        &self.v
    }
}

impl<T> AsMut<[T]> for Array2d<T> {
    fn as_mut(&mut self) -> &mut [T] {
        &mut self.v
    }
}

impl<T> Array2d<T>
where
    T: Clone,
{
    pub fn new(w: usize, h: usize, v: T) -> Array2d<T> {
        let len = (w * h) as usize;
        let v = vec![v; len];

        Array2d { w, h, v }
    }

    pub fn swap<P: Into<Coords>>(&mut self, a: P, b: P) {
        let a = a.into();
        let b = b.into();
        debug_assert!(
            0 <= a.0 && (a.0 as usize) < self.w,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );
        debug_assert!(
            0 <= a.1 && (a.1 as usize) < self.h,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );
        debug_assert!(
            0 <= b.0 && (b.0 as usize) < self.w,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );
        debug_assert!(
            0 <= b.1 && (b.1 as usize) < self.h,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );

        self.v.swap(
            a.1 as usize * self.w + a.0 as usize,
            b.1 as usize * self.w + b.0 as usize,
        );
    }

    /// Clip and create new Array2d
    /// Outside of original array is filled by given default value
    pub fn clip_with_default<P: Into<Coords>>(
        &self,
        topleft: P,
        bottomright: P,
        default: T,
    ) -> Array2d<T> {
        let topleft = topleft.into();
        let bottomright = bottomright.into();

        let w = bottomright.0 - topleft.0;
        let h = bottomright.1 - topleft.1;
        assert!(w >= 0 && h >= 0);
        let mut a = Array2d::new(w as usize, h as usize, default);

        for j in 0..h {
            for i in 0..w {
                let orig = (i + topleft.0, j + topleft.1);
                if self.in_range(orig) {
                    a[(i, j)] = self[orig].clone();
                }
            }
        }
        a
    }

    pub fn fill(&mut self, value: T) {
        self.v.fill(value)
    }
}

impl<T> Index<usize> for Array2d<T> {
    type Output = T;
    #[inline]
    fn index(&self, index: usize) -> &T {
        &self.v[index]
    }
}

impl<T> IndexMut<usize> for Array2d<T> {
    #[inline]
    fn index_mut(&mut self, index: usize) -> &mut T {
        &mut self.v[index]
    }
}

impl<T> Index<(usize, usize)> for Array2d<T> {
    type Output = T;
    #[inline]
    fn index(&self, index: (usize, usize)) -> &T {
        assert!(index.0 < self.w, "{}", OUT_OF_BOUNDS_ERR_MSG);
        assert!(index.1 < self.h, "{}", OUT_OF_BOUNDS_ERR_MSG);

        &self.v[(index.1 * self.w + index.0) as usize]
    }
}

impl<T> IndexMut<(usize, usize)> for Array2d<T> {
    #[inline]
    fn index_mut(&mut self, index: (usize, usize)) -> &mut T {
        assert!(index.0 < self.w, "{}", OUT_OF_BOUNDS_ERR_MSG);
        assert!(index.1 < self.h, "{}", OUT_OF_BOUNDS_ERR_MSG);

        &mut self.v[(index.1 * self.w + index.0) as usize]
    }
}

impl<T> Index<(i32, i32)> for Array2d<T> {
    type Output = T;
    #[inline]
    fn index(&self, index: (i32, i32)) -> &T {
        assert!(
            0 <= index.0 && index.0 < self.w as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );
        assert!(
            0 <= index.1 && index.1 < self.h as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );

        &self.v[(index.1 as usize * self.w + index.0 as usize) as usize]
    }
}

impl<T> IndexMut<(i32, i32)> for Array2d<T> {
    #[inline]
    fn index_mut(&mut self, index: (i32, i32)) -> &mut T {
        assert!(
            0 <= index.0 && index.0 < self.w as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );
        assert!(
            0 <= index.1 && index.1 < self.h as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );

        &mut self.v[(index.1 as usize * self.w + index.0 as usize) as usize]
    }
}

impl<T> Index<Coords> for Array2d<T> {
    type Output = T;
    #[inline]
    fn index(&self, index: Coords) -> &T {
        assert!(
            0 <= index.0 && index.0 < self.w as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );
        assert!(
            0 <= index.1 && index.1 < self.h as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );

        &self.v[(index.1 as usize) * self.w as usize + index.0 as usize]
    }
}

impl<T> IndexMut<Coords> for Array2d<T> {
    #[inline]
    fn index_mut(&mut self, index: Coords) -> &mut T {
        assert!(
            0 <= index.0 && index.0 < self.w as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );
        assert!(
            0 <= index.1 && index.1 < self.h as i32,
            "{}",
            OUT_OF_BOUNDS_ERR_MSG
        );

        &mut self.v[(index.1 as usize) * self.w as usize + index.0 as usize]
    }
}

impl<T> fmt::Debug for Array2d<T>
where
    T: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[")?;
        for y in 0..self.h {
            write!(f, "[")?;
            for x in 0..self.w {
                if x == self.w - 1 {
                    write!(f, "{:?}", self[(x, y)])?;
                } else {
                    write!(f, "{:?}, ", self[(x, y)])?;
                }
            }
            if y == self.h - 1 {
                write!(f, "]")?;
            } else {
                write!(f, "], ")?;
            }
        }
        write!(f, "]")?;
        Ok(())
    }
}

#[derive(Clone)]
pub struct Array2dIterWithIdx<'a, T> {
    array: &'a Array2d<T>,
    index: usize,
}

impl<'a, T> Iterator for Array2dIterWithIdx<'a, T> {
    type Item = (Coords, &'a T);
    fn next(&mut self) -> Option<(Coords, &'a T)> {
        let index = self.index;
        if index >= self.array.v.len() {
            return None;
        }
        self.index += 1;
        let x = index % self.array.w;
        let y = index / self.array.w;
        Some((Coords(x as i32, y as i32), &self.array.v[index]))
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct RectIter {
    top_left: Coords,
    right_bottom: Coords,
    value: Coords,
}

impl RectIter {
    /// Create rectangle iterator. It includes right_bottom
    pub fn new<T: Into<Coords>>(top_left: T, right_bottom: T) -> RectIter {
        let top_left = top_left.into();
        let right_bottom = right_bottom.into();

        RectIter {
            top_left,
            right_bottom,
            value: Coords(top_left.0 - 1, top_left.1),
        }
    }

    /// Iterator for one tile
    pub fn one<T: Into<Coords>>(t: T) -> RectIter {
        let t = t.into();
        RectIter {
            top_left: t,
            right_bottom: t,
            value: Coords(t.0 - 1, t.1),
        }
    }

    #[inline]
    fn iter0(&self) -> Range<i32> {
        self.top_left.0..(self.right_bottom.0 + 1)
    }

    #[inline]
    fn iter1(&self) -> Range<i32> {
        self.top_left.1..(self.right_bottom.1 + 1)
    }
}

impl Iterator for RectIter {
    type Item = Coords;
    fn next(&mut self) -> Option<Coords> {
        if self.value.0 == self.right_bottom.0 {
            if self.value.1 == self.right_bottom.1 {
                return None;
            }
            self.value.0 = self.top_left.0;
            self.value.1 += 1;
        } else {
            self.value.0 += 1;
        }
        Some(self.value)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct LineIter {
    start: Coords,
    end: Coords,
    p: Coords,
    dx: i32,
    dy: i32,
    dir_x: i32,
    dir_y: i32,
    err: i32,
    finished: bool,
}

impl LineIter {
    pub fn new<V: Into<Coords>>(start: V, end: V) -> LineIter {
        let start = start.into();
        let end = end.into();

        let dx = (end.0 - start.0).abs();
        let dy = (end.1 - start.1).abs();
        let dir_x = if start.0 < end.0 { 1 } else { -1 };
        let dir_y = if start.1 < end.1 { 1 } else { -1 };
        let err = if dx > dy { dx } else { -dy } / 2;
        let p = start;

        LineIter {
            start,
            end,
            p,
            dx,
            dy,
            dir_x,
            dir_y,
            err,
            finished: false,
        }
    }
}

impl Iterator for LineIter {
    type Item = Coords;
    fn next(&mut self) -> Option<Coords> {
        if self.finished {
            return None;
        }

        let returnval = self.p;

        if self.p == self.end {
            self.finished = true;
            return Some(self.p);
        }

        let e = self.err;
        if e > -self.dx {
            self.err -= self.dy;
            self.p.0 += self.dir_x;
        }
        if e < self.dy {
            self.err += self.dx;
            self.p.1 += self.dir_y;
        }
        Some(returnval)
    }
}

/// Iterate around center, and the range is manhattan distance
#[derive(Clone, Copy, PartialEq)]
pub struct MDistRangeIter {
    center: Coords,
    r: i32,
    rectiter: RectIter,
}

impl MDistRangeIter {
    pub fn new<V: Into<Coords>>(center: V, r: i32) -> MDistRangeIter {
        assert!(r >= 0);
        let center = center.into();

        let top_left = Coords(center.0 - r, center.1 - r);
        let right_bottom = Coords(center.0 + r, center.1 + r);

        MDistRangeIter {
            center,
            r,
            rectiter: RectIter::new(top_left, right_bottom),
        }
    }
}

impl Iterator for MDistRangeIter {
    type Item = (i32, Coords);
    fn next(&mut self) -> Option<(i32, Coords)> {
        for p in &mut self.rectiter {
            let mdistance = self.center.mdistance(p);
            if self.r >= mdistance {
                return Some((mdistance, p));
            }
        }
        None
    }
}

/// Iterate around center, and the range is chebyshev distance
#[derive(Clone, Copy, PartialEq)]
pub struct ChebyshevDisc {
    rectiter: RectIter,
}

impl ChebyshevDisc {
    pub fn new<V: Into<Coords>>(center: V, radius: &u32) -> ChebyshevDisc {
        let radius = *radius as i32;
        let center = center.into();

        let top_left = Coords(center.0 - radius, center.1 - radius);
        let right_bottom = Coords(center.0 + radius, center.1 + radius);

        ChebyshevDisc {
            rectiter: RectIter::new(top_left, right_bottom),
        }
    }
}

impl Iterator for ChebyshevDisc {
    type Item = Coords;
    fn next(&mut self) -> Option<Coords> {
        self.rectiter.next()
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SpiralIter {
    len_twice: i32,
    i: i32,
    dir: i32,
    value: Coords,
}

impl SpiralIter {
    pub fn new<V: Into<Coords>>(center: V) -> Self {
        Self {
            len_twice: 0,
            i: 0,
            dir: 0,
            value: center.into(),
        }
    }
}

impl Iterator for SpiralIter {
    type Item = Coords;
    fn next(&mut self) -> Option<Coords> {
        const DIRS: &[Coords] = &[Coords(0, 1), Coords(1, 0), Coords(0, -1), Coords(-1, 0)];
        let value = self.value;
        let len = self.len_twice / 2 + 1;

        self.i += 1;
        self.value = self.value + DIRS[self.dir as usize];

        if self.i >= len {
            if self.dir == DIRS.len() as i32 - 1 {
                self.dir = 0;
            } else {
                self.dir += 1;
            }
            self.len_twice += 1;
            self.i = 0;
        }

        Some(value)
    }
}

/// Cyclic modes
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
pub enum CyclicMode {
    None,
    X,
    Y,
    XY,
}

impl CyclicMode {
    pub fn convert_coords<T: Into<Coords>>(
        &self,
        size: (usize, usize),
        coords: T,
    ) -> Option<Coords> {
        let Coords(x, y) = coords.into();
        let (nx, ny) = (i32::try_from(size.0).ok()?, i32::try_from(size.1).ok()?);
        let normalize = |value: i32, limit: i32, cyclic: bool| {
            if limit == 0 {
                None
            } else if cyclic {
                Some(value.rem_euclid(limit))
            } else {
                (0..limit).contains(&value).then_some(value)
            }
        };
        Some(Coords(
            normalize(x, nx, matches!(self, CyclicMode::X | CyclicMode::XY))?,
            normalize(y, ny, matches!(self, CyclicMode::Y | CyclicMode::XY))?,
        ))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum HDirection {
    #[default]
    None,
    Left,
    Right,
}

impl HDirection {
    #[inline]
    pub fn as_int(&self) -> i32 {
        match *self {
            HDirection::None => 0,
            HDirection::Left => -1,
            HDirection::Right => 1,
        }
    }

    #[inline]
    pub fn as_coords(&self) -> Coords {
        Coords(self.as_int(), 0)
    }

    #[inline]
    pub fn is_none(&self) -> bool {
        *self == HDirection::None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default, Debug, Serialize, Deserialize)]
pub enum VDirection {
    #[default]
    None,
    Up,
    Down,
}

impl VDirection {
    #[inline]
    pub fn as_int(&self) -> i32 {
        match *self {
            VDirection::None => 0,
            VDirection::Up => -1,
            VDirection::Down => 1,
        }
    }

    #[inline]
    pub fn as_coords(&self) -> Coords {
        Coords(0, self.as_int())
    }

    #[inline]
    pub fn is_none(&self) -> bool {
        *self == VDirection::None
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Serialize, Deserialize)]
pub struct Direction {
    pub hdir: HDirection,
    pub vdir: VDirection,
}

impl Direction {
    pub fn new(hdir: HDirection, vdir: VDirection) -> Direction {
        Direction { hdir, vdir }
    }

    pub fn none() -> Direction {
        Direction {
            hdir: HDirection::None,
            vdir: VDirection::None,
        }
    }
    #[inline]
    pub fn as_coords(&self) -> Coords {
        self.hdir.as_coords() + self.vdir.as_coords()
    }
    #[inline]
    pub fn is_none(&self) -> bool {
        self.hdir.is_none() && self.vdir.is_none()
    }

    pub const N: Direction = Direction {
        hdir: HDirection::None,
        vdir: VDirection::Up,
    };
    pub const S: Direction = Direction {
        hdir: HDirection::None,
        vdir: VDirection::Down,
    };
    pub const E: Direction = Direction {
        hdir: HDirection::Right,
        vdir: VDirection::None,
    };
    pub const W: Direction = Direction {
        hdir: HDirection::Left,
        vdir: VDirection::None,
    };
    pub const NE: Direction = Direction {
        hdir: HDirection::Right,
        vdir: VDirection::Up,
    };
    pub const NW: Direction = Direction {
        hdir: HDirection::Left,
        vdir: VDirection::Up,
    };
    pub const SE: Direction = Direction {
        hdir: HDirection::Right,
        vdir: VDirection::Down,
    };
    pub const SW: Direction = Direction {
        hdir: HDirection::Left,
        vdir: VDirection::Down,
    };
    pub const NONE: Direction = Direction {
        hdir: HDirection::None,
        vdir: VDirection::None,
    };

    pub const FOUR_DIRS: [Direction; 4] = [Self::E, Self::S, Self::W, Self::N];

    pub const EIGHT_DIRS: [Direction; 8] = [
        Self::E,
        Self::SE,
        Self::S,
        Self::SW,
        Self::W,
        Self::NW,
        Self::N,
        Self::NE,
    ];
}

/// Direction from p1 to p2
pub fn dir_by_2pos(p1: Coords, p2: Coords) -> Direction {
    use std::cmp::Ordering;

    let dx = p2.0 - p1.0;
    let dy = p2.1 - p1.1;

    Direction::new(
        match dx.cmp(&0) {
            Ordering::Less => HDirection::Left,
            Ordering::Greater => HDirection::Right,
            Ordering::Equal => HDirection::None,
        },
        match dy.cmp(&0) {
            Ordering::Less => VDirection::Up,
            Ordering::Greater => VDirection::Down,
            Ordering::Equal => VDirection::None,
        },
    )
}

#[rustfmt::skip]
pub const CHEBYSHEV_DISTANCE_1_COORDS: &[Coords] = &[
    Coords(-1, -1), Coords(0, -1), Coords(1, -1),
    Coords(-1,  0),                Coords(1,  0),
    Coords(-1,  1), Coords(0,  1), Coords(1,  1),
];

#[rustfmt::skip]
pub const CHEBYSHEV_DISTANCE_2_COORDS: &[Coords] = &[
    Coords(-2, -2), Coords(-1, -2), Coords(0, -2), Coords(1, -2), Coords(2, -2),
    Coords(-2, -1),                                               Coords(2, -1),
    Coords(-2,  0),                                               Coords(2,  0),
    Coords(-2,  1),                                               Coords(2,  1),
    Coords(-2,  2), Coords(-1,  2), Coords(0,  2), Coords(1,  2), Coords(2,  2),
];

#[cfg(test)]
mod test {
    use super::*;
    #[test]
    fn test() {
        let v: Vec<_> = SpiralIter::new((0, 0)).take(9).collect();
        assert_eq!(
            v,
            &[
                Coords(0, 0),
                Coords(0, 1),
                Coords(1, 1),
                Coords(1, 0),
                Coords(1, -1),
                Coords(0, -1),
                Coords(-1, -1),
                Coords(-1, 0),
                Coords(-1, 1),
            ],
        );
    }

    #[test]
    fn convert_cyclic_test() {
        let size = (3, 4);

        assert_eq!(
            CyclicMode::None.convert_coords(size, (1, 1)),
            Some(Coords(1, 1)),
        );
        assert_eq!(CyclicMode::None.convert_coords(size, (5, 1)), None,);
        assert_eq!(
            CyclicMode::X.convert_coords(size, (5, 1)),
            Some(Coords(2, 1)),
        );
        assert_eq!(CyclicMode::X.convert_coords(size, (5, 5)), None,);
        assert_eq!(
            CyclicMode::XY.convert_coords(size, (5, 5)),
            Some(Coords(2, 1)),
        );
        assert_eq!(
            CyclicMode::XY.convert_coords(size, (-1, -1)),
            Some(Coords(2, 3)),
        );
    }

    #[test]
    fn dir_2pos_test() {
        assert_eq!(dir_by_2pos(Coords(1, 1), Coords(2, 2)), Direction::SE);
    }

    #[test]
    fn array2d_slice_access() {
        let mut array = Array2d::from_fn(3, 2, |(x, y)| (x + y * 3) as i32);
        assert_eq!(array.as_ref(), &[0, 1, 2, 3, 4, 5]);
        assert_eq!(
            (&array).into_iter().copied().collect::<Vec<_>>(),
            vec![0, 1, 2, 3, 4, 5]
        );

        for value in &mut array {
            *value += 10;
        }
        assert_eq!(array[Coords(1, 1)], 14);

        array.as_mut()[4] = 42;
        assert_eq!(array[Coords(1, 1)], 42);

        let slice: &[i32] = array.as_ref();
        assert_eq!(slice.len(), 6);

        let slice: &mut [i32] = array.as_mut();
        slice[0] = 7;
        assert_eq!(array[Coords(0, 0)], 7);
    }
}

#[cfg(test)]
mod bounds_tests {
    use super::*;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    #[test]
    fn indexing_rejects_invalid_axes_including_row_aliases() {
        fn rejects<I: Copy + std::panic::UnwindSafe + std::panic::RefUnwindSafe>(index: I)
        where
            Array2d<i32>: IndexMut<I, Output = i32>,
        {
            let mut map = Array2d::new(4, 2, 7);
            assert!(catch_unwind(|| map[index]).is_err());
            assert!(catch_unwind(AssertUnwindSafe(|| map[index] = 99)).is_err());
            assert!(map.iter().all(|&value| value == 7));
        }
        for Coords(x, y) in [Coords(4, 0), Coords(-1, 1), Coords(0, -1), Coords(0, 2)] {
            rejects(Coords(x, y));
            rejects((x, y));
            rejects((x as usize, y as usize));
        }
        rejects((usize::MAX, 0usize));
    }

    #[test]
    fn longitude_wraps_at_negative_multiples_and_poles_remain_open() {
        for x in [-12, -8, -4, 0, 4, 8, 12, i32::MIN] {
            assert_eq!(
                CyclicMode::X.convert_coords((4, 2), (x, 0)),
                Some(Coords(0, 0))
            );
        }
        assert_eq!(
            CyclicMode::X.convert_coords((4, 2), (-1, 1)),
            Some(Coords(3, 1))
        );
        for y in [-1, 2] {
            assert_eq!(CyclicMode::X.convert_coords((4, 2), (0, y)), None);
        }
        for size in [(0, 2), (4, 0), (0, 0), (usize::MAX, 2)] {
            assert_eq!(CyclicMode::X.convert_coords(size, (0, 0)), None);
        }
    }
}
