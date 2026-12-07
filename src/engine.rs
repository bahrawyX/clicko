use crate::model::{Action, Mode, Plan};
use crate::platform::{HeldKeys, HeldMouse, double_click_gap_ms};
use eframe::egui;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Countdown {
    pub end: Instant,
    pub duration: Duration,
}

impl Countdown {
    pub fn new(duration: Duration) -> Self {
        Self {
            end: Instant::now() + duration,
            duration,
        }
    }

    pub fn remaining(self) -> Duration {
        self.end.saturating_duration_since(Instant::now())
    }

    pub fn progress(self) -> f32 {
        if self.duration.is_zero() {
            return 1.0;
        }
        (1.0 - self.remaining().as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Debug)]
pub enum Phase {
    Countdown(Countdown),
    Running,
    Complete,
    Stopped,
    Failed(String),
}

#[derive(Clone, Debug)]
pub struct Status {
    pub phase: Phase,
    pub mode: Mode,
    pub label: String,
    pub step: usize,
    pub steps: usize,
    pub cycle: u64,
    pub total: Option<u32>,
    pub hold: Option<Countdown>,
    pub completed: u64,
    pub gap: Duration,
    started: Option<Instant>,
    ended: Option<Instant>,
}

impl Status {
    pub fn elapsed(&self) -> Duration {
        self.started.map_or(Duration::ZERO, |start| {
            self.ended
                .unwrap_or_else(Instant::now)
                .saturating_duration_since(start)
        })
    }
}

pub struct Engine {
    ctx: egui::Context,
    active: Option<Job>,
    pub last: Option<Status>,
}

struct Job {
    cancel: Sender<()>,
    thread: JoinHandle<()>,
    status: Arc<Mutex<Status>>,
    stopping: bool,
}

impl Engine {
    pub fn new(ctx: egui::Context) -> Self {
        Self {
            ctx,
            active: None,
            last: None,
        }
    }

    pub fn active(&self) -> bool {
        self.active.is_some()
    }

    pub fn stopping(&self) -> bool {
        self.active.as_ref().is_some_and(|job| job.stopping)
    }

    pub fn status(&self) -> Option<Status> {
        self.active.as_ref().map(|job| lock(&job.status).clone())
    }

    pub fn start(&mut self, plan: Plan) -> io::Result<()> {
        if self.active() {
            return Ok(());
        }
        let (cancel, receiver) = mpsc::channel();
        let countdown = (!plan.delay.is_zero()).then(|| Countdown::new(plan.delay));
        let status = Arc::new(Mutex::new(Status {
            phase: countdown.map_or(Phase::Running, Phase::Countdown),
            mode: plan.mode,
            label: plan.label.clone(),
            step: 1,
            steps: plan.actions.len(),
            cycle: 1,
            total: plan.timing.repetitions(),
            hold: None,
            completed: 0,
            gap: plan.timing.interval(),
            started: None,
            ended: None,
        }));
        let worker_status = Arc::clone(&status);
        let ctx = self.ctx.clone();
        let thread = thread::Builder::new()
            .name("clicko-runner".into())
            .spawn(move || {
                // Held inputs are released by their guards while a panic unwinds.
                // Catching it here still ends the run, so the UI does not show
                // a run that can never finish or be stopped.
                let result = panic::catch_unwind(AssertUnwindSafe(|| {
                    run(plan, countdown, &receiver, &worker_status, &ctx)
                }));
                {
                    let mut status = lock(&worker_status);
                    status.hold = None;
                    status.ended = Some(Instant::now());
                    status.phase = match result {
                        Ok(Ok(true)) => Phase::Complete,
                        Ok(Ok(false)) => Phase::Stopped,
                        Ok(Err(error)) => Phase::Failed(error.to_string()),
                        Err(_) => Phase::Failed("The run stopped after an internal error.".into()),
                    };
                }
                ctx.request_repaint();
            })?;
        self.active = Some(Job {
            cancel,
            thread,
            status,
            stopping: false,
        });
        self.last = None;
        self.ctx.request_repaint();
        Ok(())
    }

    pub fn stop(&mut self) {
        if let Some(job) = &mut self.active
            && !job.stopping
        {
            job.stopping = true;
            let _ = job.cancel.send(());
        }
    }

    pub fn poll(&mut self) {
        if let Some(job) = self.active.as_ref()
            && matches!(
                lock(&job.status).phase,
                Phase::Complete | Phase::Stopped | Phase::Failed(_)
            )
            && let Some(job) = self.active.take()
        {
            let _ = job.thread.join();
            self.last = Some(lock(&job.status).clone());
        }
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.stop();
        if let Some(job) = self.active.take() {
            let _ = job.thread.join();
        }
    }
}

fn lock(status: &Mutex<Status>) -> MutexGuard<'_, Status> {
    status.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `recv_timeout` rounds every wait up to the next system timer tick, about
/// 15.6 ms on Windows, so a 1 ms interval took 15.6 ms and an 18 ms click took
/// 31 ms. Waits use it only while more than a tick remains and finish with
/// `thread::sleep`, which uses a high-resolution timer.
const COARSE_MARGIN: Duration = Duration::from_millis(20);
/// The longest fine-grained sleep, which bounds how late a stop is noticed.
const FINE_STEP: Duration = Duration::from_millis(5);

/// Waits for `duration` unless the run is cancelled first. Returns `true` when
/// the whole duration passed.
fn wait(cancel: &Receiver<()>, duration: Duration) -> bool {
    let deadline = Instant::now() + duration;
    loop {
        if !matches!(cancel.try_recv(), Err(TryRecvError::Empty)) {
            return false;
        }
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return true;
        }
        if remaining > COARSE_MARGIN {
            if !matches!(
                cancel.recv_timeout(remaining - COARSE_MARGIN),
                Err(RecvTimeoutError::Timeout)
            ) {
                return false;
            }
        } else {
            thread::sleep(remaining.min(FINE_STEP));
        }
    }
}

fn run(
    plan: Plan,
    countdown: Option<Countdown>,
    cancel: &Receiver<()>,
    status: &Mutex<Status>,
    ctx: &egui::Context,
) -> io::Result<bool> {
    if let Some(countdown) = countdown
        && !wait(cancel, countdown.remaining())
    {
        return Ok(false);
    }
    {
        let mut live = lock(status);
        live.phase = Phase::Running;
        live.started = Some(Instant::now());
    }
    ctx.request_repaint();
    let total = plan.timing.repetitions().map(u64::from);
    let gap = plan.timing.interval();
    for cycle in 1.. {
        for (index, action) in plan.actions.iter().enumerate() {
            if !matches!(cancel.try_recv(), Err(TryRecvError::Empty)) {
                return Ok(false);
            }
            {
                let mut live = lock(status);
                live.step = index + 1;
                live.cycle = cycle;
            }
            let finished = match action {
                Action::Key(action) => {
                    let mut held = HeldKeys::press(action.chord)?;
                    let countdown = Countdown::new(action.duration());
                    if action.duration() >= Duration::from_millis(250) {
                        lock(status).hold = Some(countdown);
                        ctx.request_repaint();
                    }
                    let finished = wait(cancel, countdown.remaining());
                    held.release()?;
                    lock(status).hold = None;
                    finished
                }
                Action::Mouse(action) => {
                    for click in 0..if action.double { 2 } else { 1 } {
                        if click > 0 && !wait(cancel, Duration::from_millis(double_click_gap_ms()))
                        {
                            return Ok(false);
                        }
                        let mut held = HeldMouse::press(action.button, action.fixed)?;
                        let finished = wait(cancel, Duration::from_millis(18));
                        held.release()?;
                        if plan.mode == Mode::Mouse {
                            lock(status).completed += 1;
                        }
                        if !finished {
                            return Ok(false);
                        }
                    }
                    true
                }
            };
            if !finished {
                return Ok(false);
            }
            if plan.mode != Mode::Mouse {
                lock(status).completed += 1;
            }
            if total == Some(cycle) && index + 1 == plan.actions.len() {
                return Ok(true);
            }
            if !wait(cancel, gap) {
                return Ok(false);
            }
        }
    }
    unreachable!();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_waits_are_not_rounded_up_to_a_timer_tick() {
        let (_cancel, receiver) = mpsc::channel();
        let start = Instant::now();
        for _ in 0..10 {
            assert!(wait(&receiver, Duration::from_millis(2)));
        }
        let average = start.elapsed() / 10;
        assert!(average >= Duration::from_millis(2));
        assert!(average < Duration::from_millis(9), "waited {average:?}");
    }

    #[test]
    fn long_waits_end_on_time() {
        let (_cancel, receiver) = mpsc::channel();
        let start = Instant::now();
        assert!(wait(&receiver, Duration::from_millis(60)));
        let elapsed = start.elapsed();
        assert!(elapsed >= Duration::from_millis(60));
        assert!(elapsed < Duration::from_millis(70), "waited {elapsed:?}");
    }

    #[test]
    fn a_stop_ends_the_wait_early() {
        let (cancel, receiver) = mpsc::channel();
        let stopper = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            cancel.send(()).unwrap();
        });
        let start = Instant::now();
        assert!(!wait(&receiver, Duration::from_secs(10)));
        assert!(start.elapsed() < Duration::from_secs(1));
        stopper.join().unwrap();
    }

    #[test]
    fn a_closed_channel_ends_the_wait() {
        let (cancel, receiver) = mpsc::channel::<()>();
        drop(cancel);
        assert!(!wait(&receiver, Duration::from_secs(10)));
    }

    #[test]
    fn progress_handles_a_zero_duration() {
        assert_eq!(Countdown::new(Duration::ZERO).progress(), 1.0);
        let progress = Countdown::new(Duration::from_secs(60)).progress();
        assert!((0.0..0.01).contains(&progress));
    }
}
