use iced::mouse;
use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use super::theme;

#[derive(Clone, Copy, Debug)]
pub enum IconKind {
    Terminal,
    Plus,
    Key,
    Folder,
    FolderOpen,
    File,
    Symlink,
    Sun,
    Moon,
    Sidebar,
    Search,
    Close,
    ChevronDown,
    ChevronRight,
    ChevronLeft,
    Edit,
    StarFilled,
    Refresh,
    Home,
    ArrowUp,
    Upload,
    Download,
    FolderPlus,
    Trash,
    Plug,
    Minus,
    Check,
    Warning,
    Info,
    Import,
    Export,
    Eye,
    EyeOff,
    Server,
    Copy,
    Paste,
}

#[derive(Clone, Copy)]
pub enum IconColor {
    Fixed(Color),
    Soft,
    Dim,
    Accent,
    Warning,
    Danger,
    White,
}

impl IconColor {
    fn resolve(self, theme: &Theme) -> Color {
        let c = theme::tokens(theme);
        match self {
            Self::Fixed(color) => color,
            Self::Soft => c.text_soft,
            Self::Dim => c.text_dim,
            Self::Accent => c.accent,
            Self::Warning => c.warning,
            Self::Danger => c.danger,
            Self::White => Color::WHITE,
        }
    }
}

struct VectorIcon {
    kind: IconKind,
    color: IconColor,
}

pub fn icon<'a, M: 'a>(kind: IconKind, size: f32, color: IconColor) -> Element<'a, M> {
    Canvas::new(VectorIcon { kind, color })
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .into()
}

impl<M> canvas::Program<M> for VectorIcon {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let s = bounds.width.min(bounds.height) / 24.0;
        let color = self.color.resolve(theme);
        let stroke = Stroke {
            style: canvas::Style::Solid(color),
            width: (1.85 * s).max(1.25),
            line_cap: LineCap::Round,
            line_join: LineJoin::Round,
            ..Default::default()
        };
        let p = |x: f32, y: f32| Point::new(x * s, y * s);

        let line = |frame: &mut Frame, x1: f32, y1: f32, x2: f32, y2: f32| {
            frame.stroke(&Path::line(p(x1, y1), p(x2, y2)), stroke);
        };
        let polyline = |frame: &mut Frame, pts: &[(f32, f32)]| {
            let path = Path::new(|b| {
                if let Some(&(x, y)) = pts.first() {
                    b.move_to(p(x, y));
                    for &(nx, ny) in &pts[1..] {
                        b.line_to(p(nx, ny));
                    }
                }
            });
            frame.stroke(&path, stroke);
        };
        let polygon = |frame: &mut Frame, pts: &[(f32, f32)], fill: bool| {
            let path = Path::new(|b| {
                if let Some(&(x, y)) = pts.first() {
                    b.move_to(p(x, y));
                    for &(nx, ny) in &pts[1..] {
                        b.line_to(p(nx, ny));
                    }
                    b.close();
                }
            });
            if fill {
                frame.fill(&path, color);
            }
            frame.stroke(&path, stroke);
        };

        match self.kind {
            IconKind::Terminal => {
                polyline(&mut frame, &[(4.0, 17.0), (10.0, 11.0), (4.0, 5.0)]);
                line(&mut frame, 12.0, 19.0, 20.0, 19.0);
            }
            IconKind::Plus => {
                line(&mut frame, 12.0, 5.0, 12.0, 19.0);
                line(&mut frame, 5.0, 12.0, 19.0, 12.0);
            }
            IconKind::Minus => {
                line(&mut frame, 5.0, 12.0, 19.0, 12.0);
            }
            IconKind::Close => {
                line(&mut frame, 6.0, 6.0, 18.0, 18.0);
                line(&mut frame, 18.0, 6.0, 6.0, 18.0);
            }
            IconKind::ChevronDown => {
                polyline(&mut frame, &[(6.0, 9.0), (12.0, 15.0), (18.0, 9.0)]);
            }
            IconKind::ChevronRight => {
                polyline(&mut frame, &[(9.0, 6.0), (15.0, 12.0), (9.0, 18.0)]);
            }
            IconKind::ChevronLeft => {
                polyline(&mut frame, &[(15.0, 6.0), (9.0, 12.0), (15.0, 18.0)]);
            }
            IconKind::Search => {
                frame.stroke(&Path::circle(p(10.5, 10.5), 6.5 * s), stroke);
                line(&mut frame, 15.5, 15.5, 20.5, 20.5);
            }
            IconKind::Key => {
                frame.stroke(&Path::circle(p(8.0, 14.5), 4.5 * s), stroke);
                line(&mut frame, 11.2, 11.3, 20.0, 4.0);
                line(&mut frame, 17.0, 6.5, 19.5, 9.0);
                line(&mut frame, 14.5, 8.6, 17.0, 11.1);
            }
            IconKind::Folder => {
                polygon(
                    &mut frame,
                    &[
                        (3.0, 6.5),
                        (9.2, 6.5),
                        (11.0, 8.8),
                        (21.0, 8.8),
                        (21.0, 19.0),
                        (3.0, 19.0),
                    ],
                    false,
                );
            }
            IconKind::FolderOpen => {
                polyline(
                    &mut frame,
                    &[
                        (3.0, 18.5),
                        (3.0, 6.5),
                        (9.0, 6.5),
                        (11.0, 9.0),
                        (19.5, 9.0),
                        (19.5, 11.5),
                    ],
                );
                polygon(
                    &mut frame,
                    &[(3.0, 18.5), (5.5, 12.0), (21.5, 12.0), (19.0, 18.5)],
                    false,
                );
            }
            IconKind::FolderPlus => {
                polygon(
                    &mut frame,
                    &[
                        (3.0, 6.5),
                        (9.2, 6.5),
                        (11.0, 8.8),
                        (21.0, 8.8),
                        (21.0, 19.0),
                        (3.0, 19.0),
                    ],
                    false,
                );
                line(&mut frame, 12.0, 11.8, 12.0, 16.4);
                line(&mut frame, 9.7, 14.1, 14.3, 14.1);
            }
            IconKind::File => {
                polygon(
                    &mut frame,
                    &[
                        (6.0, 3.5),
                        (14.0, 3.5),
                        (18.5, 8.0),
                        (18.5, 20.5),
                        (6.0, 20.5),
                    ],
                    false,
                );
                polyline(&mut frame, &[(14.0, 3.5), (14.0, 8.0), (18.5, 8.0)]);
            }
            IconKind::Symlink => {
                polyline(
                    &mut frame,
                    &[
                        (15.0, 5.0),
                        (19.0, 5.0),
                        (19.0, 9.0),
                    ],
                );
                line(&mut frame, 10.5, 13.5, 19.0, 5.0);
                polyline(
                    &mut frame,
                    &[
                        (18.0, 13.5),
                        (18.0, 19.0),
                        (5.0, 19.0),
                        (5.0, 6.0),
                        (10.5, 6.0),
                    ],
                );
            }
            IconKind::Sun => {
                frame.stroke(&Path::circle(p(12.0, 12.0), 4.0 * s), stroke);
                line(&mut frame, 12.0, 2.5, 12.0, 5.0);
                line(&mut frame, 12.0, 19.0, 12.0, 21.5);
                line(&mut frame, 2.5, 12.0, 5.0, 12.0);
                line(&mut frame, 19.0, 12.0, 21.5, 12.0);
                line(&mut frame, 5.2, 5.2, 7.0, 7.0);
                line(&mut frame, 17.0, 17.0, 18.8, 18.8);
                line(&mut frame, 18.8, 5.2, 17.0, 7.0);
                line(&mut frame, 7.0, 17.0, 5.2, 18.8);
            }
            IconKind::Moon => {
                let path = Path::new(|b| {
                    b.move_to(p(19.5, 14.5));
                    b.quadratic_curve_to(p(15.0, 21.5), p(8.2, 18.0));
                    b.quadratic_curve_to(p(3.2, 14.5), p(6.0, 7.5));
                    b.quadratic_curve_to(p(8.2, 3.6), p(12.2, 4.2));
                    b.quadratic_curve_to(p(9.8, 9.8), p(13.2, 13.0));
                    b.quadratic_curve_to(p(15.8, 15.2), p(19.5, 14.5));
                    b.close();
                });
                frame.stroke(&path, stroke);
            }
            IconKind::Sidebar => {
                frame.stroke(
                    &Path::rounded_rectangle(p(3.5, 4.5), Size::new(17.0 * s, 15.0 * s), (2.5 * s).into()),
                    stroke,
                );
                line(&mut frame, 9.2, 4.5, 9.2, 19.5);
            }
            IconKind::Edit => {
                polygon(
                    &mut frame,
                    &[
                        (4.5, 19.5),
                        (5.8, 15.2),
                        (16.2, 4.8),
                        (19.2, 7.8),
                        (8.8, 18.2),
                    ],
                    false,
                );
                line(&mut frame, 14.2, 6.8, 17.2, 9.8);
            }
            IconKind::StarFilled => {
                let pts = [
                    (12.0, 3.5),
                    (14.6, 8.8),
                    (20.4, 9.6),
                    (16.2, 13.7),
                    (17.2, 19.5),
                    (12.0, 16.7),
                    (6.8, 19.5),
                    (7.8, 13.7),
                    (3.6, 9.6),
                    (9.4, 8.8),
                ];
                polygon(&mut frame, &pts, true);
            }
            IconKind::Refresh => {
                let path = Path::new(|b| {
                    b.move_to(p(19.5, 12.0));
                    b.quadratic_curve_to(p(19.5, 19.5), p(12.0, 19.5));
                    b.quadratic_curve_to(p(4.5, 19.5), p(4.5, 12.0));
                    b.quadratic_curve_to(p(4.5, 5.2), p(12.0, 5.2));
                    b.quadratic_curve_to(p(16.5, 5.2), p(18.6, 8.2));
                });
                frame.stroke(&path, stroke);
                polyline(&mut frame, &[(19.0, 4.2), (18.8, 8.6), (14.6, 8.2)]);
            }
            IconKind::Home => {
                polyline(&mut frame, &[(3.5, 11.0), (12.0, 4.0), (20.5, 11.0)]);
                polyline(
                    &mut frame,
                    &[(6.0, 9.2), (6.0, 19.5), (18.0, 19.5), (18.0, 9.2)],
                );
                polyline(
                    &mut frame,
                    &[(10.0, 19.5), (10.0, 14.0), (14.0, 14.0), (14.0, 19.5)],
                );
            }
            IconKind::ArrowUp => {
                line(&mut frame, 12.0, 19.0, 12.0, 5.5);
                polyline(&mut frame, &[(6.5, 11.0), (12.0, 5.5), (17.5, 11.0)]);
            }
            IconKind::Upload => {
                line(&mut frame, 12.0, 15.5, 12.0, 4.5);
                polyline(&mut frame, &[(7.5, 9.0), (12.0, 4.5), (16.5, 9.0)]);
                polyline(
                    &mut frame,
                    &[(4.5, 15.5), (4.5, 19.5), (19.5, 19.5), (19.5, 15.5)],
                );
            }
            IconKind::Download => {
                line(&mut frame, 12.0, 4.5, 12.0, 15.0);
                polyline(&mut frame, &[(7.5, 10.5), (12.0, 15.0), (16.5, 10.5)]);
                polyline(
                    &mut frame,
                    &[(4.5, 15.5), (4.5, 19.5), (19.5, 19.5), (19.5, 15.5)],
                );
            }
            IconKind::Trash => {
                line(&mut frame, 4.5, 6.5, 19.5, 6.5);
                polyline(
                    &mut frame,
                    &[(9.0, 6.5), (9.0, 4.2), (15.0, 4.2), (15.0, 6.5)],
                );
                polyline(
                    &mut frame,
                    &[(6.5, 6.5), (7.5, 19.5), (16.5, 19.5), (17.5, 6.5)],
                );
                line(&mut frame, 10.5, 10.5, 10.5, 16.0);
                line(&mut frame, 13.5, 10.5, 13.5, 16.0);
            }
            IconKind::Plug => {
                line(&mut frame, 9.0, 4.5, 9.0, 9.0);
                line(&mut frame, 15.0, 4.5, 15.0, 9.0);
                polygon(
                    &mut frame,
                    &[(6.5, 9.0), (17.5, 9.0), (16.0, 15.0), (8.0, 15.0)],
                    false,
                );
                line(&mut frame, 12.0, 15.0, 12.0, 20.0);
            }
            IconKind::Check => {
                polyline(&mut frame, &[(5.0, 12.5), (10.0, 17.5), (19.0, 7.0)]);
            }
            IconKind::Warning => {
                polygon(&mut frame, &[(12.0, 4.0), (21.0, 19.5), (3.0, 19.5)], false);
                line(&mut frame, 12.0, 10.0, 12.0, 14.2);
                frame.fill(&Path::circle(p(12.0, 17.0), 1.05 * s), color);
            }
            IconKind::Info => {
                frame.stroke(&Path::circle(p(12.0, 12.0), 8.5 * s), stroke);
                line(&mut frame, 12.0, 11.2, 12.0, 16.5);
                frame.fill(&Path::circle(p(12.0, 8.0), 1.05 * s), color);
            }
            IconKind::Import => {
                line(&mut frame, 12.0, 4.0, 12.0, 14.5);
                polyline(&mut frame, &[(8.0, 10.5), (12.0, 14.5), (16.0, 10.5)]);
                polyline(
                    &mut frame,
                    &[(4.5, 14.5), (4.5, 19.5), (19.5, 19.5), (19.5, 14.5)],
                );
            }
            IconKind::Export => {
                line(&mut frame, 12.0, 14.5, 12.0, 4.0);
                polyline(&mut frame, &[(8.0, 8.0), (12.0, 4.0), (16.0, 8.0)]);
                polyline(
                    &mut frame,
                    &[(4.5, 14.5), (4.5, 19.5), (19.5, 19.5), (19.5, 14.5)],
                );
            }
            IconKind::Eye => {
                let path = Path::new(|b| {
                    b.move_to(p(3.0, 12.0));
                    b.quadratic_curve_to(p(12.0, 4.5), p(21.0, 12.0));
                    b.quadratic_curve_to(p(12.0, 19.5), p(3.0, 12.0));
                    b.close();
                });
                frame.stroke(&path, stroke);
                frame.stroke(&Path::circle(p(12.0, 12.0), 2.8 * s), stroke);
            }
            IconKind::EyeOff => {
                let path = Path::new(|b| {
                    b.move_to(p(3.0, 12.0));
                    b.quadratic_curve_to(p(12.0, 4.5), p(21.0, 12.0));
                    b.quadratic_curve_to(p(12.0, 19.5), p(3.0, 12.0));
                });
                frame.stroke(&path, stroke);
                line(&mut frame, 4.5, 4.5, 19.5, 19.5);
            }
            IconKind::Server => {
                frame.stroke(
                    &Path::rounded_rectangle(p(4.0, 4.5), Size::new(16.0 * s, 6.2 * s), (2.0 * s).into()),
                    stroke,
                );
                frame.stroke(
                    &Path::rounded_rectangle(p(4.0, 13.3), Size::new(16.0 * s, 6.2 * s), (2.0 * s).into()),
                    stroke,
                );
                frame.fill(&Path::circle(p(7.5, 7.6), 1.0 * s), color);
                frame.fill(&Path::circle(p(7.5, 16.4), 1.0 * s), color);
            }
            IconKind::Copy => {
                frame.stroke(
                    &Path::rounded_rectangle(p(9.0, 9.0), Size::new(11.0 * s, 11.0 * s), (2.0 * s).into()),
                    stroke,
                );
                polyline(
                    &mut frame,
                    &[(6.5, 15.0), (5.0, 15.0), (5.0, 5.0), (15.0, 5.0), (15.0, 6.5)],
                );
            }
            IconKind::Paste => {
                frame.stroke(
                    &Path::rounded_rectangle(p(5.5, 6.0), Size::new(13.0 * s, 14.5 * s), (2.0 * s).into()),
                    stroke,
                );
                frame.stroke(
                    &Path::rounded_rectangle(p(9.0, 3.5), Size::new(6.0 * s, 4.0 * s), (1.2 * s).into()),
                    stroke,
                );
            }
        }

        vec![frame.into_geometry()]
    }
}
