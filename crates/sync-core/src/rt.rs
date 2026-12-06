//! The back end's own tokio runtime. The folder runner's triggers, the bar's
//! poll and every run live here, whoever calls in: the Tauri app's commands
//! run on Tauri's runtime, the libewe app's tasks on iced's executor, and
//! neither has to be inside a runtime for `spawn` to work (a `Drop` on any
//! thread, a notification's answer on a plain thread).

use std::future::Future;
use std::sync::OnceLock;

use tokio::runtime::{Builder, Runtime};
use tokio::task::JoinHandle;

fn runtime() -> &'static Runtime {
    static RT: OnceLock<Runtime> = OnceLock::new();
    RT.get_or_init(|| {
        Builder::new_multi_thread()
            // a few processes, a watcher and some WebDAV at a time: two
            // workers are plenty for an app that idles all day
            .worker_threads(2)
            .thread_name("ewe-sync-rt")
            .enable_all()
            .build()
            .expect("ewe-sync: the back end's runtime")
    })
}

/// Run `f` on the back end's runtime.
pub fn spawn<F>(f: F) -> JoinHandle<F::Output>
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    runtime().spawn(f)
}

/// Run `f` on the back end's runtime and wait for it from any executor (a
/// libewe `Task`): tokio's reactor (reqwest, processes, timers) is always
/// there for `f`, whatever polls the answer.
pub async fn run<F>(f: F) -> F::Output
where
    F: Future + Send + 'static,
    F::Output: Send + 'static,
{
    match spawn(f).await {
        Ok(v) => v,
        Err(e) if e.is_panic() => std::panic::resume_unwind(e.into_panic()),
        Err(e) => panic!("ewe-sync: a back-end task was cancelled: {e}"),
    }
}

/// Run `f` to the end on the back end's runtime, from plain code (`--check`).
pub fn block_on<F: Future>(f: F) -> F::Output {
    runtime().block_on(f)
}
