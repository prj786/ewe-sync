//! The back end speaks (`sync_core::Emit`): the folder runner's snapshot, a
//! sign-in's browser step, the conflict notification's "Choose which to keep".
//! Every event goes into one channel, and one subscription hands them to the
//! app as messages, in order.

use std::sync::{Mutex, OnceLock};

use ewe::iced::futures::SinkExt;
use ewe::iced::{Subscription, stream};
use sync_core::{Emit, Event};
use tokio::sync::mpsc;

struct Bus {
    tx: mpsc::UnboundedSender<Event>,
    rx: Mutex<Option<mpsc::UnboundedReceiver<Event>>>,
}

fn bus() -> &'static Bus {
    static BUS: OnceLock<Bus> = OnceLock::new();
    BUS.get_or_init(|| {
        let (tx, rx) = mpsc::unbounded_channel();
        Bus {
            tx,
            rx: Mutex::new(Some(rx)),
        }
    })
}

/// The `Emit` to hand the back end.
pub fn emitter() -> Emit {
    std::sync::Arc::new(|ev| {
        let _ = bus().tx.send(ev);
    })
}

/// The events, as they come (one subscription for the life of the app).
pub fn subscription() -> Subscription<Event> {
    Subscription::run(events)
}

fn events() -> impl ewe::iced::futures::Stream<Item = Event> {
    stream::channel(
        16,
        async |mut out: ewe::iced::futures::channel::mpsc::Sender<Event>| {
            let rx = bus().rx.lock().ok().and_then(|mut g| g.take());
            let Some(mut rx) = rx else {
                return std::future::pending().await;
            };
            while let Some(ev) = rx.recv().await {
                if out.send(ev).await.is_err() {
                    break;
                }
            }
        },
    )
}
