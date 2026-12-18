use super::CompGrid;
use crate::error::Result;
use crate::scan::jpx::marker::Progression;
use crate::scan::jpx::marker::ceil_div;

fn precinct_at(
    grid: &CompGrid,
    tile: (u64, u64),
    resolution: usize,
    x: u64,
    y: u64,
) -> Option<usize> {
    let res = grid.res.get(resolution)?;
    if res.pw == 0 || res.ph == 0 {
        return None;
    }
    let shift = (grid.levels - resolution) as u32;
    let size_x = grid.dx << (res.ppx + shift);
    let size_y = grid.dy << (res.ppy + shift);
    let off_grid = |origin: u64, bits: u32| !(origin << shift).is_multiple_of(1u64 << bits);
    let aligned_y = y.is_multiple_of(size_y) || (y == tile.1 && off_grid(res.y0, res.ppy + shift));
    let aligned_x = x.is_multiple_of(size_x) || (x == tile.0 && off_grid(res.x0, res.ppx + shift));
    if !aligned_x || !aligned_y {
        return None;
    }
    let px = (ceil_div(x, grid.dx << shift) >> res.ppx).checked_sub(res.x0 >> res.ppx)? as usize;
    let py = (ceil_div(y, grid.dy << shift) >> res.ppy).checked_sub(res.y0 >> res.ppy)? as usize;
    (px < res.pw && py < res.ph).then_some(py * res.pw + px)
}

fn step_of(grid: &CompGrid, resolution: usize) -> (u64, u64) {
    let res = &grid.res[resolution];
    let shift = (grid.levels - resolution) as u32;
    (grid.dx << (res.ppx + shift), grid.dy << (res.ppy + shift))
}

pub(super) struct Walk<'g> {
    pub(super) grids: &'g [CompGrid],
    pub(super) tile: (u64, u64, u64, u64),
    pub(super) layers: u32,
    pub(super) positions_left: u64,
}

impl Walk<'_> {
    fn each_position(
        &mut self,
        step: (u64, u64),
        mut visit: impl FnMut(&mut Self, u64, u64) -> Result<bool>,
    ) -> Result<bool> {
        let (x0, y0, x1, y1) = self.tile;
        let mut y = y0;
        while y < y1 {
            let mut x = x0;
            while x < x1 {
                if self.positions_left == 0 {
                    return Ok(false);
                }
                self.positions_left -= 1;
                if !visit(self, x, y)? {
                    return Ok(false);
                }
                x = (x / step.0 + 1) * step.0;
            }
            y = (y / step.1 + 1) * step.1;
        }
        Ok(true)
    }

    fn precinct_layers(
        &self,
        end: u32,
        component: usize,
        resolution: usize,
        precinct: usize,
        visit: &mut impl FnMut(usize, usize, usize, u32) -> Result<bool>,
    ) -> Result<bool> {
        for layer in 0..end.min(self.layers) {
            if !visit(component, resolution, precinct, layer)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub(super) fn run(
        &mut self,
        progression: &Progression,
        visit: &mut impl FnMut(usize, usize, usize, u32) -> Result<bool>,
    ) -> Result<bool> {
        let comps = self.grids.len();
        let components = progression.component_start..progression.component_end.min(comps);
        let max_levels = self.grids.iter().map(|grid| grid.levels).max().unwrap_or(0);
        let resolutions = progression.resolution_start as usize
            ..(progression.resolution_end as usize).min(max_levels + 1);
        let layers = progression.layer_end;
        let step_over = |walk: &Walk<'_>, picks: &[(usize, usize)]| -> (u64, u64) {
            let mut step = (u64::MAX, u64::MAX);
            for (component, resolution) in picks {
                let (sx, sy) = step_of(&walk.grids[*component], *resolution);
                step = (step.0.min(sx), step.1.min(sy));
            }
            step
        };
        let has = |walk: &Walk<'_>, component: usize, resolution: usize| {
            resolution <= walk.grids[component].levels
        };
        match progression.order {
            0 => {
                for layer in 0..layers.min(self.layers) {
                    for resolution in resolutions.clone() {
                        for component in components.clone() {
                            if !has(self, component, resolution) {
                                continue;
                            }
                            let count = {
                                let res = &self.grids[component].res[resolution];
                                res.pw * res.ph
                            };
                            for precinct in 0..count {
                                if !visit(component, resolution, precinct, layer)? {
                                    return Ok(false);
                                }
                            }
                        }
                    }
                }
            }
            1 => {
                for resolution in resolutions.clone() {
                    for layer in 0..layers.min(self.layers) {
                        for component in components.clone() {
                            if !has(self, component, resolution) {
                                continue;
                            }
                            let count = {
                                let res = &self.grids[component].res[resolution];
                                res.pw * res.ph
                            };
                            for precinct in 0..count {
                                if !visit(component, resolution, precinct, layer)? {
                                    return Ok(false);
                                }
                            }
                        }
                    }
                }
            }
            2 => {
                for resolution in resolutions.clone() {
                    let picks: Vec<(usize, usize)> = components
                        .clone()
                        .filter(|component| has(self, *component, resolution))
                        .map(|component| (component, resolution))
                        .collect();
                    if picks.is_empty() {
                        continue;
                    }
                    let step = step_over(self, &picks);
                    let tile = (self.tile.0, self.tile.1);
                    let proceed = self.each_position(step, |walk, x, y| {
                        for (component, resolution) in &picks {
                            let grid = &walk.grids[*component];
                            if let Some(precinct) = precinct_at(grid, tile, *resolution, x, y)
                                && !walk.precinct_layers(
                                    layers,
                                    *component,
                                    *resolution,
                                    precinct,
                                    visit,
                                )?
                            {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    })?;
                    if !proceed {
                        return Ok(false);
                    }
                }
            }
            3 => {
                let picks: Vec<(usize, usize)> = components
                    .clone()
                    .flat_map(|component| {
                        resolutions
                            .clone()
                            .filter(move |resolution| *resolution <= max_levels)
                            .map(move |resolution| (component, resolution))
                    })
                    .filter(|(component, resolution)| has(self, *component, *resolution))
                    .collect();
                if picks.is_empty() {
                    return Ok(true);
                }
                let step = step_over(self, &picks);
                let tile = (self.tile.0, self.tile.1);
                let proceed = self.each_position(step, |walk, x, y| {
                    for component in components.clone() {
                        for resolution in resolutions.clone() {
                            if !has(walk, component, resolution) {
                                continue;
                            }
                            let grid = &walk.grids[component];
                            if let Some(precinct) = precinct_at(grid, tile, resolution, x, y)
                                && !walk.precinct_layers(
                                    layers, component, resolution, precinct, visit,
                                )?
                            {
                                return Ok(false);
                            }
                        }
                    }
                    Ok(true)
                })?;
                if !proceed {
                    return Ok(false);
                }
            }
            _ => {
                for component in components.clone() {
                    let picks: Vec<(usize, usize)> = resolutions
                        .clone()
                        .filter(|resolution| has(self, component, *resolution))
                        .map(|resolution| (component, resolution))
                        .collect();
                    if picks.is_empty() {
                        continue;
                    }
                    let step = step_over(self, &picks);
                    let tile = (self.tile.0, self.tile.1);
                    let proceed = self.each_position(step, |walk, x, y| {
                        for resolution in resolutions.clone() {
                            if !has(walk, component, resolution) {
                                continue;
                            }
                            let grid = &walk.grids[component];
                            if let Some(precinct) = precinct_at(grid, tile, resolution, x, y)
                                && !walk.precinct_layers(
                                    layers, component, resolution, precinct, visit,
                                )?
                            {
                                return Ok(false);
                            }
                        }
                        Ok(true)
                    })?;
                    if !proceed {
                        return Ok(false);
                    }
                }
            }
        }
        Ok(true)
    }
}
