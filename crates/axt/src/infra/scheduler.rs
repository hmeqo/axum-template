//! 通用定时器：按间隔在 drain 信号内调用作业；不认识应用状态。

use std::{
    future::Future,
    pin::Pin,
    time::{Duration, Instant},
};

use tokio::{sync::watch, time::MissedTickBehavior};

use crate::{error::Result, infra::signal::draining};

pub type TaskFuture = Pin<Box<dyn Future<Output = Result<()>> + Send + 'static>>;

pub struct Task<S> {
    name: &'static str,
    interval: Duration,
    run: fn(S) -> TaskFuture,
}

impl<S> Task<S> {
    pub fn new(name: &'static str, interval: Duration, run: fn(S) -> TaskFuture) -> Self {
        Self {
            name,
            interval,
            run,
        }
    }
}

/// 每个作业一条 tokio 任务；调用方负责 abort。
pub async fn run<S: Clone + Send + 'static>(
    state: S,
    tasks: Vec<Task<S>>,
    stopping: watch::Receiver<bool>,
) {
    let running: Vec<_> = tasks
        .into_iter()
        .map(|task| tokio::spawn(run_task(state.clone(), task, stopping.clone())))
        .collect();

    for task in running {
        let _ = task.await;
    }
}

async fn run_task<S: Clone + Send + 'static>(
    state: S,
    task: Task<S>,
    mut stopping: watch::Receiver<bool>,
) {
    let mut ticker = tokio::time::interval(task.interval);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
    // 吃掉 tokio 立即触发的首 tick：首轮执行落在一个完整周期之后。
    ticker.tick().await;

    loop {
        tokio::select! {
            _ = draining(&mut stopping) => break,
            _ = ticker.tick() => {
                let started = Instant::now();
                match (task.run)(state.clone()).await {
                    Ok(()) => tracing::info!(
                        task = task.name,
                        elapsed_ms = started.elapsed().as_millis() as u64,
                        "scheduled task finished"
                    ),
                    Err(e) => tracing::warn!(task = task.name, error = %e, "scheduled task failed"),
                }
            }
        }
    }
}
