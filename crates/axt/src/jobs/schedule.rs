//! 定时作业清单：哪个作业、间隔多少、调哪个服务。

use crate::{
    app::AppContext,
    config::ConfigData,
    infra::scheduler::{self, Task, TaskFuture},
};

pub async fn run(ctx: AppContext) {
    scheduler::run(ctx.clone(), tasks(ctx.cfg()), ctx.shutdown()).await;
}

fn tasks(cfg: &ConfigData) -> Vec<Task<AppContext>> {
    vec![Task::new("files.gc", cfg.storage.gc_interval(), files_gc)]
}

fn files_gc(ctx: AppContext) -> TaskFuture {
    Box::pin(async move {
        let storage = ctx.cfg().storage.clone();

        let swept = ctx
            .srv()
            .file
            .sweep_unattached(storage.unattached_ttl())
            .await?;
        let report = ctx.srv().file.reconcile(storage.orphan_grace()).await?;

        tracing::info!(
            swept,
            orphans_deleted = report.orphans_deleted,
            missing_blobs = report.missing_blobs,
            size_mismatches = report.size_mismatches,
            "file gc finished"
        );
        Ok(())
    })
}
