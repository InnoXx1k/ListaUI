//! The fox that lives on the bar and visits the widgets on the desktop. It walks,
//! sits, sleeps at night, nods to the beat of the music and likes to be stroked.

mod drawing;

use crate::bar::Bar;
use crate::calendar::{self, Date};
use crate::graphics::{Area, Graphics, Surface};
use crate::model::Model;
use crate::screens::Screen;
use crate::settings::{DesktopWidget, Edge};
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
    Jumps,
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
        beat: (pose == Pose::Nods).then_some(0.6),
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

/// Way through the air, places in pixels.
struct Jump {
    from: (f32, f32),
    to: (f32, f32),
    /// The widget where it ends, none for the bar.
    goal: Option<DesktopWidget>,
    /// From 0 to 1.
    done: f32,
}

/// A widget where the fox can be, in pixels.
#[derive(Clone, Copy)]
pub struct Perch {
    pub kind: DesktopWidget,
    pub left: i32,
    pub right: i32,
    pub ground: i32,
}

impl Perch {
    /// The top edge of the widget, or its bottom when there is no room above it.
    pub fn new(kind: DesktopWidget, place: RECT, screen: &Screen, height: i32) -> Self {
        let room = place.top - height >= screen.rect.top;
        Self {
            kind,
            left: place.left,
            right: place.right,
            ground: if room { place.top } else { place.bottom },
        }
    }

    /// The window would be behind the fox.
    pub fn is_under(&self, window: &RECT, height: i32) -> bool {
        self.left < window.right
            && window.left < self.right
            && self.ground - height < window.bottom
            && window.top < self.ground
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
    perches: Vec<Perch>,
    /// The widget where it is, none on the bar.
    on: Option<DesktopWidget>,
    jump: Option<Jump>,
    /// Beats of the music so far and how much of the last one remains.
    beats: u32,
    beat: f32,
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
            perches: Vec::new(),
            on: None,
            jump: None,
            beats: 0,
            beat: 0.0,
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

    /// Height that the fox needs above the ground.
    pub fn height(&self) -> i32 {
        const WITHOUT_HAT: f32 = 40.0;
        self.screen.pixels(WITHOUT_HAT)
    }

    /// Every poll, the widgets that nothing covers now.
    pub fn use_perches(&mut self, perches: Vec<Perch>) {
        self.perches = perches;
    }

    fn perch(&self, kind: Option<DesktopWidget>) -> Option<Perch> {
        let kind = kind?;
        self.perches
            .iter()
            .copied()
            .find(|perch| perch.kind == kind)
    }

    /// It listens to the music.
    pub fn listens(&self, model: &Model) -> bool {
        self.visible && model.status.track().is_some_and(|track| track.playing)
    }

    /// Reacts to the hand of the user.
    pub fn rejoice(&mut self) {
        if self.jump.is_some() {
            return;
        }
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

    /// One frame. `beats` is the number of beats in the music so far.
    pub fn animate(&mut self, bar: &Bar, model: &Model, frame: u32, beats: u32) -> Result<()> {
        // It flies fast, that needs every frame.
        let wait = if self.jump.is_some() { 1 } else { FRAMES };
        if !self.visible || !frame.is_multiple_of(wait) {
            return Ok(());
        }
        let music = self.listens(model);
        self.pictures = self.pictures.wrapping_add(1);
        self.beat *= 0.68;
        if std::mem::replace(&mut self.beats, beats) != beats {
            self.beat = 1.0;
        }
        if self.jump.is_some() {
            self.fly();
        } else {
            self.left = self.left.saturating_sub(1);
            if self.on.is_some() && self.perch(self.on).is_none() {
                // A window has opened over the widget, or it is gone.
                self.jump_to(bar, model.settings.edge, None);
            } else if self.left == 0 || (music && self.does == Does::Sleeps) {
                self.decide(bar, model);
            }
            self.walk();
            self.climb(bar, model.settings.edge);
        }
        // Breathing in the sleep is slow.
        let calm = matches!(self.does, Does::Sleeps) && !self.pictures.is_multiple_of(4);
        if calm {
            return Ok(());
        }
        let look = Look {
            does: self.does,
            looks_right: self.looks_right,
            time: self.pictures as f32 * FRAMES as f32 / 60.0,
            beat: music.then_some(self.beat),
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

    /// From where to where it can walk now.
    fn reach(&self, perch: Option<Perch>) -> (i32, i32) {
        let rect = self.screen.rect;
        let (left, right) =
            perch.map_or((rect.left, rect.right), |perch| (perch.left, perch.right));
        // On a small widget only the paws fit.
        let side = self.screen.pixels(WIDTH / 2.0).min((right - left) / 3);
        (left + side, right - side)
    }

    fn some_place(&mut self, perch: Option<Perch>) -> f32 {
        let (left, right) = self.reach(perch);
        (left + self.random((right - left).max(1) as u32) as i32) as f32
    }

    fn decide(&mut self, bar: &Bar, model: &Model) {
        const EVENING: u16 = 22 * 60;
        const MORNING: u16 = 6 * 60;
        let now = calendar::minute_of_day();
        let night = !(MORNING..EVENING).contains(&now);
        // The music wakes it up.
        let music = self.listens(model);
        if night && !music {
            (self.does, self.left) = (Does::Sleeps, 600);
            return;
        }
        (self.does, self.left) = match self.random(12) {
            0..4 => {
                let to = self.some_place(self.perch(self.on));
                (Does::Walks(to), 2000)
            }
            4..7 if !self.perches.is_empty() => {
                // Another widget, or down when there is no other.
                let others = self.perches.iter().map(|perch| perch.kind);
                let others: Vec<_> = others.filter(|kind| Some(*kind) != self.on).collect();
                let index = self.random(others.len().max(1) as u32) as usize;
                return self.jump_to(bar, model.settings.edge, others.get(index).copied());
            }
            7 if self.on.is_some() => return self.jump_to(bar, model.settings.edge, None),
            8 if !music => (Does::Sleeps, 400),
            _ => (Does::Sits, 100 + self.random(300)),
        };
    }

    /// Jumps to a widget or down to the bar.
    fn jump_to(&mut self, bar: &Bar, edge: Edge, goal: Option<DesktopWidget>) {
        let perch = self.perch(goal);
        let x = if perch.is_some() {
            self.some_place(perch)
        } else {
            self.x
        };
        self.jump = Some(Jump {
            from: (self.x, self.ground),
            to: (x, self.floor(perch, x, bar, edge)),
            goal,
            done: 0.0,
        });
        self.on = None;
        self.does = Does::Jumps;
        self.looks_right = x > self.x || (x == self.x && self.looks_right);
    }

    fn fly(&mut self) {
        /// Frames in the air.
        const LENGTH: f32 = 45.0;
        /// How high above the straight way it gets.
        const ARC: f32 = 70.0;
        let Some(jump) = &mut self.jump else {
            return;
        };
        jump.done = (jump.done + 1.0 / LENGTH).min(1.0);
        let part = jump.done;
        let mix = |from: f32, to: f32| from + (to - from) * part;
        self.x = mix(jump.from.0, jump.to.0);
        let arc = 4.0 * part * (1.0 - part) * ARC * self.screen.scale;
        self.ground = mix(jump.from.1, jump.to.1) - arc;
        if part == 1.0 {
            self.on = jump.goal;
            self.jump = None;
            (self.does, self.left) = (Does::Sits, 60);
        }
    }

    fn walk(&mut self) {
        // The widget may have moved.
        if let Some(perch) = self.perch(self.on) {
            let (left, right) = self.reach(Some(perch));
            self.x = self.x.clamp(left as f32, right.max(left) as f32);
        }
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

    /// What is under the fox: the widget, the bar, or the bottom of the screen.
    fn floor(&self, perch: Option<Perch>, x: f32, bar: &Bar, edge: Edge) -> f32 {
        if let Some(perch) = perch {
            return perch.ground as f32;
        }
        let bottom = self.screen.rect.bottom as f32;
        let (left, right) = bar.reach();
        if edge != Edge::Bottom || !(left as f32..right as f32).contains(&x) {
            return bottom;
        }
        let height = (bar.rect().bottom - bar.top()) as f32;
        bottom - height * (1.0 - bar.hidden())
    }

    fn climb(&mut self, bar: &Bar, edge: Edge) {
        let ground = self.floor(self.perch(self.on), self.x, bar, edge);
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
