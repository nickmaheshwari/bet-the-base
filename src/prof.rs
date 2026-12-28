//! Frame profiler. F3 toggles an overlay with the frame rate, what each part of the frame costs (CPU time,
//! averaged over a second) and the number of GPU draw calls. `BTB_BENCH=<map>` (desktop) plays a busy game
//! by itself and prints the same numbers.
use crate::gfx::*;
use macroquad::prelude::*;
use std::cell::RefCell;

#[derive(Default)]
struct Prof {
    on: bool,
    sums: Vec<(&'static str, f64)>,
    frames: u32,
    frame_sum: f64,
    cpu_sum: f64,
    frame_start: f64,
    report: Vec<(&'static str, f64)>, // last second's averages, in ms
    fps: f64,
    frame_ms: f64,
    cpu_ms: f64,
    worst: f64,      // the slowest frame this second, in ms (stutters hide in the averages)
    worst_ms: f64,
    drawcalls: usize,
    capture: u8, // frames until the draw call count is read back
}

thread_local! {
    static P: RefCell<Prof> = RefCell::new(Prof::default());
}

pub fn on() -> bool {
    P.with(|p| p.borrow().on)
}

pub fn enable() {
    P.with(|p| p.borrow_mut().on = true);
    count_drawcalls();
}

/// Runs `f`, charging its time to `name` while profiling.
pub fn zone<R>(name: &'static str, f: impl FnOnce() -> R) -> R {
    if !on() {
        return f();
    }
    let t = get_time();
    let r = f();
    let dt = get_time() - t;
    P.with(|p| {
        let mut p = p.borrow_mut();
        match p.sums.iter_mut().find(|(n, _)| *n == name) {
            Some(s) => s.1 += dt,
            None => p.sums.push((name, dt)),
        }
    });
    r
}

/// Counts the draw calls of the next frame (macroquad's telemetry renders each one again, so only now and then).
fn count_drawcalls() {
    macroquad::telemetry::capture_frame();
    P.with(|p| p.borrow_mut().capture = 2);
}

pub fn begin_frame() {
    if is_key_pressed(KeyCode::F3) {
        let on = !on();
        P.with(|p| p.borrow_mut().on = on);
        if on {
            count_drawcalls();
        }
    }
    P.with(|p| p.borrow_mut().frame_start = get_time());
}

/// Call after drawing, before `next_frame`. Returns a finished one-second report when there is one.
pub fn end_frame() -> Option<String> {
    let mut p = P.with(|p| std::mem::take(&mut *p.borrow_mut()));
    let mut out = None;
    if p.on {
        if p.capture > 0 {
            p.capture -= 1;
            if p.capture == 0 {
                p.drawcalls = macroquad::telemetry::drawcalls().len();
            }
        }
        p.frames += 1;
        p.frame_sum += get_frame_time() as f64;
        p.worst = p.worst.max(get_frame_time() as f64 * 1000.);
        p.cpu_sum += get_time() - p.frame_start;
        if p.frame_sum >= 1. {
            let n = p.frames as f64;
            p.fps = n / p.frame_sum;
            p.frame_ms = p.frame_sum / n * 1000.;
            p.cpu_ms = p.cpu_sum / n * 1000.;
            (p.worst_ms, p.worst) = (p.worst, 0.);
            p.report = p.sums.iter().map(|&(name, s)| (name, s / n * 1000.)).collect();
            p.report.sort_by(|a, b| b.1.total_cmp(&a.1));
            let zones: Vec<String> = p.report.iter().map(|(n, ms)| format!("{n} {ms:.2}")).collect();
            let (n, mb) = crate::sprites::loaded();
            out = Some(format!("fps {:.0}  frame {:.2}ms  worst {:.1}ms  cpu {:.2}ms  draw calls {}  art {n} strips {mb:.0}MB  | {}", p.fps, p.frame_ms, p.worst_ms, p.cpu_ms, p.drawcalls, zones.join(", ")));
            p.sums.iter_mut().for_each(|s| s.1 = 0.);
            (p.frames, p.frame_sum, p.cpu_sum) = (0, 0., 0.);
        }
        draw(&p);
    }
    P.with(|slot| *slot.borrow_mut() = p);
    out
}

fn draw(p: &Prof) {
    let lines = 4 + p.report.len();
    rrect(6., 6., 250., 10. + lines as f32 * 17., 6., Color::new(0., 0., 0., 0.75));
    let mut y = 22.;
    let mut line = |s: String, c: Color| {
        draw_text(&s, 14., y, 16., c);
        y += 17.;
    };
    line(format!("{:.0} fps   frame {:.1} ms   worst {:.0} ms", p.fps, p.frame_ms, p.worst_ms), if p.worst_ms > 34. { ORANGE } else { WHITE });
    line(format!("cpu {:.1} ms   draw calls {}", p.cpu_ms, p.drawcalls), WHITE);
    let (n, mb) = crate::sprites::loaded();
    line(format!("art loaded: {n} strips, {mb:.0} MB"), WHITE);
    line("cpu ms per part:".into(), GRAY);
    for (name, ms) in &p.report {
        line(format!("  {name}: {ms:.2}"), if *ms > 2. { ORANGE } else { WHITE });
    }
}
