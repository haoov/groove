//! The display list a view builds: quads, text runs, icons, clips, layers.

use crate::{CellGrid, Color, Icon, Rect, Size};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Font {
    Sans,
    /// The sans face, slanted.
    Italic,
    Mono,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Weight {
    Light,
    Regular,
    Medium,
    SemiBold,
    Bold,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct TextStyle {
    pub font: Font,
    pub weight: Weight,
    pub size: f32,
    pub color: Color,
}

mod segment;
mod shape;

pub use shape::Shape;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Quad {
    pub rect: Rect,
    pub color: Color,
    pub clip: Rect,
    pub shape: Shape,
}

/// One icon, drawn in its own box.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct IconDraw {
    pub rect: Rect,
    pub icon: Icon,
    /// Eighths of a turn, clockwise.
    pub turn: u8,
    pub color: Color,
    pub clip: Rect,
}

/// One line of chrome text, vertically centred in `height`.
#[derive(Clone, PartialEq, Debug)]
pub struct TextRun {
    pub x: f32,
    pub y: f32,
    pub height: f32,
    pub text: String,
    pub style: TextStyle,
    pub clip: Rect,
}

/// A pane that frosts the layers below it: their blur under its tint.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Glass {
    pub rect: Rect,
    pub radius: f32,
    pub tint: Color,
    pub clip: Rect,
}

/// Grounds under glass, veil, glass, quads, then text; a later layer draws over an earlier one.
#[derive(Default)]
pub struct Layer {
    pub under: Vec<(Rect, Color, Shape)>,
    pub veil: Option<Color>,
    pub glass: Vec<Glass>,
    pub quads: Vec<Quad>,
    pub texts: Vec<TextRun>,
    pub grids: Vec<CellGrid>,
    pub icons: Vec<IconDraw>,
    /// How far the whole layer has faded out, a later one taking it on; none draws it whole.
    pub fade: f32,
}

/// The display list for one frame.
pub struct Frame {
    pub size: Size,
    pub background: Color,
    pub(crate) layers: Vec<Layer>,
    clips: Vec<Rect>,
}

impl Frame {
    pub fn new(size: Size, background: Color) -> Self {
        Self {
            size,
            background,
            layers: vec![Layer::default()],
            clips: Vec::new(),
        }
    }

    /// Everything emitted after this draws over what came before.
    pub fn layer(&mut self) {
        let fade = self.top().fade;
        self.layers.push(Layer {
            fade,
            ..Layer::default()
        });
    }

    /// A new layer, and every one after it, drawn at `opacity`.
    pub fn fading(&mut self, opacity: f32) {
        self.layer();
        self.top().fade = 1.0 - opacity.clamp(0.0, 1.0);
    }

    pub fn layers(&self) -> &[Layer] {
        &self.layers
    }

    /// The first layer that holds glass.
    pub fn backdrop(&self) -> Option<usize> {
        self.glassed().next()
    }

    /// Every layer that holds glass, first to last.
    pub fn glassed(&self) -> impl Iterator<Item = usize> + '_ {
        let held = |(at, layer): (usize, &Layer)| (!layer.glass.is_empty()).then_some(at);
        self.layers.iter().enumerate().filter_map(held)
    }

    pub fn clip(&self) -> Rect {
        self.clips.last().copied().unwrap_or(self.size.rect())
    }

    /// Narrows the clip to `rect` until `pop_clip`.
    pub fn push_clip(&mut self, rect: Rect) {
        self.clips.push(self.clip().intersect(rect));
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    /// Runs `f` with drawing clipped to `rect`, inside the current clip.
    pub fn clipped(&mut self, rect: Rect, f: impl FnOnce(&mut Frame)) {
        self.push_clip(rect);
        f(self);
        self.pop_clip();
    }

    pub fn quad(&mut self, rect: Rect, color: Color) {
        self.shaped(rect, color, Shape::default());
    }

    /// A quad with its corners rounded by `radius`.
    pub fn rounded(&mut self, rect: Rect, color: Color, radius: f32) {
        self.shaped(
            rect,
            color,
            Shape {
                radius,
                ..Shape::default()
            },
        );
    }

    /// An edge `stroke` wide just inside `rect`, its corners rounded by `radius`.
    pub fn ring(&mut self, rect: Rect, color: Color, radius: f32, stroke: f32) {
        let shape = Shape {
            radius,
            stroke,
            ..Shape::default()
        };
        self.shaped(rect, color, shape);
    }

    /// Diagonal stripes across `rect`, `gap` pixels apart, lined up across quads.
    pub fn hatched(&mut self, rect: Rect, color: Color, gap: f32) {
        let shape = Shape {
            hatch: gap,
            ..Shape::default()
        };
        self.shaped(rect, color, shape);
    }

    /// A shade filling `rect` that fades out over its last `blur` pixels.
    pub fn shadow(&mut self, rect: Rect, color: Color, blur: f32) {
        let shape = Shape {
            blur,
            ..Shape::default()
        };
        self.shaped(rect, color, shape);
    }

    fn shaped(&mut self, rect: Rect, color: Color, shape: Shape) {
        if rect.is_empty() || color.is_transparent() {
            return;
        }
        let clip = self.clip();
        self.top().quads.push(Quad {
            rect,
            color,
            clip,
            shape,
        });
    }

    /// Dims every layer below the top one, under what the top one draws.
    /// A ground under the top layer's glass, which shows it blurred.
    pub fn under(&mut self, rect: Rect, color: Color) {
        self.under_shaped(rect, color, Shape::default());
    }

    /// A ground cut to `shape`, laid in turn with the others.
    pub fn under_shaped(&mut self, rect: Rect, color: Color, shape: Shape) {
        self.top().under.push((rect, color, shape));
    }

    pub fn veil(&mut self, color: Color) {
        self.top().veil = Some(color);
    }

    pub fn glass(&mut self, rect: Rect, radius: f32, tint: Color) {
        if rect.is_empty() {
            return;
        }
        let clip = self.clip();
        self.top().glass.push(Glass {
            rect,
            radius,
            tint,
            clip,
        });
    }

    /// A one-pixel frame just inside `rect`.
    pub fn border(&mut self, rect: Rect, color: Color) {
        self.quad(Rect::new(rect.x, rect.y, rect.w, 1.0), color);
        self.quad(Rect::new(rect.x, rect.bottom() - 1.0, rect.w, 1.0), color);
        self.quad(Rect::new(rect.x, rect.y, 1.0, rect.h), color);
        self.quad(Rect::new(rect.right() - 1.0, rect.y, 1.0, rect.h), color);
    }

    pub fn text(&mut self, text: impl Into<String>, x: f32, y: f32, height: f32, style: TextStyle) {
        let text = text.into();
        // A line with no room, as a panel folding leaves for a moment, has nothing to show.
        if text.is_empty() || height <= 0.0 || style.size <= 0.0 {
            return;
        }
        let clip = self.clip();
        self.top().texts.push(TextRun {
            x,
            y,
            height,
            text,
            style,
            clip,
        });
    }

    /// An icon in `rect`, upright.
    pub fn icon(&mut self, rect: Rect, icon: Icon, color: Color) {
        self.icon_turned(rect, icon, 0, color);
    }

    /// An icon in `rect`, turned by eighths of a turn.
    pub fn icon_turned(&mut self, rect: Rect, icon: Icon, turn: u8, color: Color) {
        if rect.is_empty() || color.is_transparent() {
            return;
        }
        let clip = self.clip();
        self.top().icons.push(IconDraw {
            rect,
            icon,
            turn,
            color,
            clip,
        });
    }

    pub fn grid(&mut self, mut grid: CellGrid) {
        grid.clip = self.clip();
        self.top().grids.push(grid);
    }

    fn top(&mut self) -> &mut Layer {
        self.layers
            .last_mut()
            .unwrap_or_else(|| unreachable!("a frame always has a layer"))
    }
}
