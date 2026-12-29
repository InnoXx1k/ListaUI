//! The fox that lives on the bar. It walks, sits, sleeps at night, nods to the
//! music and likes to be stroked.

mod drawing;

use crate::bar::Bar;
use crate::calendar::{self, Date};
use crate::graphics::{Area, Graphics, Surface};
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::Edge;
use crate::window;
use drawing::Look;
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, POINT, RECT, SIZE};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::Result;

/// Size of its window; the ground is at the bottom.
const WIDTH: f32 = 72.0;
const HEIGHT: f32 = 60.0;
/// It is redrawn with every so many frames, faster would not look better.
const FRAMES: u32 = 3;
/// How far it goes with one picture.
const STEP: f32 = 1.5;
/// Percent of the disk that worry the fox.
const FULL_DISK: u8 = 92;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Does {
    Sits,
    /// To this place on the screen.
    Walks(f32),
    Sleeps,
    /// Somebody strokes it, or the battery is charged.
    IsHappy,
    /// The disk is almost full.
    Worries,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Outfit {
    /// Red hat before Christmas.
    Santa,
    Party,
    Heart,
    Flower,
    Glasses,
    Witch,
    Scarf,
}

/// The fox in the guide and in other panels.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Pose {
    Sits,
    Walks,
    IsHappy,
    Nods,
    Worries,
}

/// Draws the fox as large as fits into the area.
pub fn picture(surface: &Surface, place: Area, pose: Pose) -> Result<()> {
    let look = Look {
        does: match pose {
            Pose::Sits | Pose::Nods => Does::Sits,
            Pose::Walks => Does::Walks(0.0),
            Pose::IsHappy => Does::IsHappy,
            Pose::Worries => Does::Worries,
        },
        looks_right: true,
        // Eyes open and one of the nicer moments.
        time: 0.6,
        nods: pose == Pose::Nods,
        outfit: Outfit::of(calendar::today()),
    };
    surface.inside(place, (WIDTH, HEIGHT), || drawing::paint(surface, &look))
}

impl Outfit {
    fn of(date: Date) -> Option<Self> {
        // Months are counted from zero.
        Some(match (date.month.index + 1, date.day) {
            (12, 31) | (1, 1) => Outfit::Party,
            (12, 6..=26) => Outfit::Santa,
            (2, 10..=15) => Outfit::Heart,
            (10, 24..=31) => Outfit::Witch,
            (4 | 5, _) => Outfit::Flower,
            (7 | 8, _) => Outfit::Glasses,
            (11 | 12 | 1 | 2, _) => Outfit::Scarf,
            _ => return None,
        })
    }
}

pub struct Fox {
    pub hwnd: HWND,
    pub screen: Screen,
    surface: Surface,
    does: Does,
    /// Pictures until it finds something else to do.
    left: u32,
    /// Middle of the fox and the ground under it, in pixels.
    x: f32,
    ground: f32,
    looks_right: bool,
    pictures: u32,
    random: u32,
    visible: bool,
    charged: bool,
    /// The day when it has already told about the full disk.
    worried: Option<Date>,
}

impl Fox {
    pub fn new(graphics: Rc<Graphics>, bar: &Bar) -> Result<Self> {
        let hwnd = window::create(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE)?;
        let screen = bar.screen;
        let mut surface = Surface::new(graphics, hwnd, screen.scale)?;
        surface.resize(SIZE {
            cx: screen.pixels(WIDTH),
            cy: screen.pixels(HEIGHT),
        })?;
        let rect = screen.rect;
        Ok(Self {
            hwnd,
            screen,
            surface,
            does: Does::Sits,
            left: 60,
            x: (rect.left * 3 + rect.right) as f32 / 4.0,
            ground: rect.bottom as f32,
            looks_right: true,
            pictures: 0,
            random: crate::clipboard::now() as u32 | 1,
            visible: false,
            charged: false,
            worried: None,
        })
    }

    fn random(&mut self, below: u32) -> u32 {
        // The numbers of Lehmer; nobody needs better ones here.
        self.random = (u64::from(self.random) * 48271 % 0x7FFF_FFFF) as u32;
        self.random % below
    }

    /// Every poll. Returns what the fox wants to say.
    pub fn follow(&mut self, model: &Model, covered: bool) -> Option<&'static str> {
        if covered == self.visible {
            let how = if covered { SW_HIDE } else { SW_SHOWNA };
            let _ = unsafe { ShowWindow(self.hwnd, how) };
            self.visible = !covered;
        }
        if covered {
            return None;
        }
        let battery = model.status.battery;
        let charged = battery.is_some_and(|battery| battery.plugged_in && battery.percent == 100);
        if charged && !std::mem::replace(&mut self.charged, charged) {
            self.rejoice();
            return Some(crate::lang::t("Baterie je nabitá!"));
        }
        self.charged = charged;
        let today = calendar::today();
        if model.status.load.disk >= FULL_DISK && self.worried != Some(today) {
            self.worried = Some(today);
            self.does = Does::Worries;
            self.left = 200;
            return Some(crate::lang::t("Disk je skoro plný, ukliď koš a Stažené."));
        }
        None
    }

    /// Reacts to the hand of the user.
    pub fn rejoice(&mut self) {
        self.does = Does::IsHappy;
        self.left = 45;
        self.pictures = 0;
    }

    pub fn rect(&self) -> RECT {
        let half = self.screen.pixels(WIDTH / 2.0);
        let (x, bottom) = (self.x as i32, self.ground as i32);
        RECT {
            left: x - half,
            top: bottom - self.screen.pixels(HEIGHT),
            right: x + half,
            bottom,
        }
    }

    /// One frame.
    pub fn animate(&mut self, bar: &Bar, model: &Model, frame: u32) -> Result<()> {
        if !self.visible || !frame.is_multiple_of(FRAMES) {
            return Ok(());
        }
        self.pictures = self.pictures.wrapping_add(1);
        self.left = self.left.saturating_sub(1);
        if self.left == 0 {
            self.decide(model);
        }
        self.walk();
        self.climb(bar, model.settings.edge);
        // Breathing in the sleep is slow.
        let calm = matches!(self.does, Does::Sleeps) && !self.pictures.is_multiple_of(4);
        if calm {
            return Ok(());
        }
        let track = model.status.track.as_ref();
        let look = Look {
            does: self.does,
            looks_right: self.looks_right,
            time: self.pictures as f32 * FRAMES as f32 / 60.0,
            nods: track.is_some_and(|track| track.playing),
            outfit: Outfit::of(calendar::today()).filter(|_| model.settings.fox_outfits),
        };
        drawing::draw(&self.surface, &look)?;
        let rect = self.rect();
        let corner = POINT {
            x: rect.left,
            y: rect.top,
        };
        self.surface.show_at(corner, 1.0)
    }

    fn decide(&mut self, model: &Model) {
        const EVENING: u16 = 22 * 60;
        const MORNING: u16 = 6 * 60;
        let now = calendar::minute_of_day();
        let track = model.status.track.as_ref();
        let night = !(MORNING..EVENING).contains(&now);
        // The music wakes it up.
        let music = track.is_some_and(|track| track.playing);
        (self.does, self.left) = if night && !music {
            (Does::Sleeps, 600)
        } else {
            match self.random(10) {
                0..5 => {
                    let rect = self.screen.rect;
                    let side = self.screen.pixels(WIDTH / 2.0);
                    let width = (rect.right - rect.left - 2 * side).max(1) as u32;
                    let to = rect.left + side + self.random(width) as i32;
                    (Does::Walks(to as f32), 2000)
                }
                5 => (Does::Sleeps, 400),
                _ => (Does::Sits, 100 + self.random(300)),
            }
        };
    }

    fn walk(&mut self) {
        let Does::Walks(to) = self.does else {
            return;
        };
        let step = STEP * self.screen.scale;
        self.looks_right = to > self.x;
        if (to - self.x).abs() <= step {
            self.x = to;
            self.left = 1;
        } else {
            self.x += step.copysign(to - self.x);
        }
    }

    /// Stands on the bar, or at the bottom of the screen where it is not.
    fn climb(&mut self, bar: &Bar, edge: Edge) {
        let bottom = self.screen.rect.bottom as f32;
        let mut ground = bottom;
        if edge == Edge::Bottom {
            let (left, right) = bar.reach();
            let on_it = (left as f32..right as f32).contains(&self.x);
            let height = (bar.rect().bottom - bar.top()) as f32;
            if on_it {
                ground = bottom - height * (1.0 - bar.hidden());
            }
        }
        let way = ground - self.ground;
        self.ground = if way.abs() < 1.0 {
            ground
        } else {
            self.ground + way * 0.45
        };
    }
}

impl Drop for Fox {
    fn drop(&mut self) {
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}
