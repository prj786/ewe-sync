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

/// The bus's one receiver, held by the stream that reads it. When that stream
/// goes (iced drops a subscription it no longer lists) the receiver goes back
/// to the bus, so a stream made again later reads on: nothing sent meanwhile
/// is lost (the channel keeps it), nothing is read twice.
struct Lease(Option<mpsc::UnboundedReceiver<Event>>);

impl Drop for Lease {
    fn drop(&mut self) {
        if let (Some(rx), Ok(mut slot)) = (self.0.take(), bus().rx.lock()) {
            *slot = Some(rx);
        }
    }
}

fn lease() -> Option<Lease> {
    bus().rx.lock().ok()?.take().map(|rx| Lease(Some(rx)))
}

fn events() -> impl ewe::iced::futures::Stream<Item = Event> {
    stream::channel(
        16,
        async |mut out: ewe::iced::futures::channel::mpsc::Sender<Event>| {
            // a stream made while the last one is still going waits for it
            // to hand the receiver back
            let mut held = loop {
                if let Some(l) = lease() {
                    break l;
                }
                sync_core::rt::run(async {
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                })
                .await;
            };
            let Some(rx) = held.0.as_mut() else {
                return;
            };
            while let Some(ev) = rx.recv().await {
                if out.send(ev).await.is_err() {
                    break;
                }
            }
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The review's case: a subscription made again after its stream went
    /// must still hear the back end, events sent in between included.
    #[test]
    fn a_stream_made_again_reads_on() {
        let first = lease().expect("the receiver is on the bus");
        assert!(lease().is_none(), "one reader at a time");
        drop(first);
        (emitter())(Event::new("folders-status", serde_json::json!(1)));
        let mut again = lease().expect("back on the bus");
        let ev = again.0.as_mut().unwrap().try_recv().expect("kept");
        assert_eq!(ev.name, "folders-status");
    }
}
