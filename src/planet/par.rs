//! Row-chunked grid iteration on Bevy's task pool.
//!
//! The simulation still stores tiles in `Array2d` rather than ECS entities, so
//! Bevy's query `par_iter` does not apply. These helpers split an `Array2d` into
//! rows and run one task per row on `ComputeTaskPool`, which keeps the
//! simulation on Bevy's configured thread budget (and degrades to sequential
//! execution on wasm).

use bevy::tasks::{ComputeTaskPool, ParallelSlice, ParallelSliceMut, TaskPool};
use geom::Array2d;

fn pool() -> &'static TaskPool {
    // The schedule executor normally initializes this already; `get_or_init`
    // keeps headless callers from panicking.
    ComputeTaskPool::get_or_init(TaskPool::default)
}

/// Applies `f` to every row of `data` in parallel.
///
/// The first argument to `f` is the row index, and each chunk is one row of
/// `data.size().0` elements. Results are returned in row order.
pub fn map_rows_mut<T, R>(
    data: &mut Array2d<T>,
    f: impl Fn(usize, &mut [T]) -> R + Send + Sync,
) -> Vec<R>
where
    T: Send,
    R: Send + 'static,
{
    let width = data.size().0 as usize;
    if width == 0 {
        return Vec::new();
    }
    data.par_chunk_map_mut(pool(), width, f)
}

/// Read-only counterpart of [`map_rows_mut`].
pub fn map_rows<T, R>(data: &Array2d<T>, f: impl Fn(usize, &[T]) -> R + Send + Sync) -> Vec<R>
where
    T: Sync,
    R: Send + 'static,
{
    let width = data.size().0 as usize;
    if width == 0 {
        return Vec::new();
    }
    data.par_chunk_map(pool(), width, f)
}

/// Applies `f` to corresponding rows of two grids in parallel.
///
/// Both grids must have the same size. Results are returned in row order.
pub fn map_rows_mut2<A, B, R>(
    a: &mut Array2d<A>,
    b: &mut Array2d<B>,
    f: impl Fn(usize, &mut [A], &mut [B]) -> R + Send + Sync,
) -> Vec<R>
where
    A: Send,
    B: Send,
    R: Send + 'static,
{
    let size = a.size();
    assert_eq!(b.size(), size, "map_rows_mut2: size mismatch");
    let width = size.0 as usize;
    if width == 0 || size.1 == 0 {
        return Vec::new();
    }

    let a = a.as_mut_slice();
    let b = b.as_mut_slice();
    let f = &f;
    pool().scope(|scope| {
        for (y, (a_row, b_row)) in a.chunks_mut(width).zip(b.chunks_mut(width)).enumerate() {
            scope.spawn(async move { f(y, a_row, b_row) });
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use geom::Coords;

    #[test]
    fn map_rows_covers_every_tile_once() {
        let mut grid = Array2d::new(4, 3, 0usize);
        let results = map_rows_mut(&mut grid, |y, row| {
            for (x, value) in row.iter_mut().enumerate() {
                *value = y * 4 + x;
            }
            row.len()
        });

        assert_eq!(results, vec![4, 4, 4]);
        assert_eq!(grid.as_slice(), &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
        assert_eq!(grid[Coords(2, 1)], 6);
    }

    #[test]
    fn map_rows_mut2_pairs_rows() {
        let mut a = Array2d::new(3, 2, 1i32);
        let mut b = Array2d::new(3, 2, 10i32);
        let results = map_rows_mut2(&mut a, &mut b, |y, a_row, b_row| {
            for (a, b) in a_row.iter_mut().zip(b_row) {
                *a += *b + y as i32;
            }
            a_row.len()
        });

        assert_eq!(results, vec![3, 3]);
        assert_eq!(a.as_slice(), &[11, 11, 11, 12, 12, 12]);
        assert_eq!(b.as_slice(), &[10, 10, 10, 10, 10, 10]);
    }
}
