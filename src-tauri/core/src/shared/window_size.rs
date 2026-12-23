pub(crate) const ASPECT_RATIO: f64 = 16.0 / 9.0;
const PREFERRED_WIDTH: f64 = 1366.0;
const MIN_WIDTH: f64 = 1024.0;
const SCREEN_SHARE: f64 = 0.9;
const REFERENCE_SCREEN: Size = Size {
    width: 1920.0,
    height: 1080.0,
};
const SCALE_STEP: f64 = 0.25;
const MAX_SCALE: f64 = 2.0;

/// A size on the screen, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    /// The width.
    pub width: f64,
    /// The height.
    pub height: f64,
}

impl Size {
    fn scaled(self, factor: f64) -> Self {
        Self {
            width: (self.width * factor).round(),
            height: (self.height * factor).round(),
        }
    }
}

/// How much the interface grows on a large screen, from one upwards.
pub fn interface_scale(work_area: Size) -> f64 {
    let room =
        (work_area.width / REFERENCE_SCREEN.width).min(work_area.height / REFERENCE_SCREEN.height);
    ((room / SCALE_STEP).floor() * SCALE_STEP).clamp(1.0, MAX_SCALE)
}

fn largest_window_in(work_area: Size) -> Size {
    let width = PREFERRED_WIDTH.min((work_area.width * SCREEN_SHARE).floor());
    let height = (width / ASPECT_RATIO).round();
    let max_height = (work_area.height * SCREEN_SHARE).floor();
    if height > max_height {
        return Size {
            width: (max_height * ASPECT_RATIO).round(),
            height: max_height,
        };
    }
    Size { width, height }
}

/// The size of a new window on a screen with this much room.
pub fn initial_window_size(work_area: Size) -> Size {
    let scale = interface_scale(work_area);
    largest_window_in(work_area.scaled(1.0 / scale)).scaled(scale)
}

/// The smallest size the player can give the window on this screen.
pub fn minimum_window_size(work_area: Size) -> Size {
    let scale = interface_scale(work_area);
    let width = MIN_WIDTH.min(largest_window_in(work_area.scaled(1.0 / scale)).width);
    Size {
        width,
        height: (width / ASPECT_RATIO).round(),
    }
    .scaled(scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn area(width: f64, height: f64) -> Size {
        Size { width, height }
    }

    #[test]
    fn the_window_follows_the_screen() {
        assert_eq!(
            initial_window_size(area(1920.0, 1040.0)),
            area(1366.0, 768.0)
        );
        assert_eq!(
            minimum_window_size(area(1920.0, 1040.0)),
            area(1024.0, 576.0)
        );
        assert_eq!(interface_scale(area(3840.0, 2160.0)), 2.0);
        assert_eq!(
            initial_window_size(area(3840.0, 2160.0)),
            area(2732.0, 1536.0)
        );
        let small = initial_window_size(area(1280.0, 680.0));
        assert_eq!(small, area(1088.0, 612.0));
    }
}
