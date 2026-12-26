use anyhow::{Context, Result};
use std::sync::mpsc::Sender;
use wayland_client::{
    Connection, Dispatch, QueueHandle, delegate_noop,
    globals::{GlobalListContents, registry_queue_init},
    protocol::{wl_registry, wl_seat::WlSeat},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{Event, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};

pub enum Activity {
    Idle(u8),
    Resumed,
    Shutdown(Result<()>),
}
struct Watch(Sender<Activity>);
impl Dispatch<wl_registry::WlRegistry, GlobalListContents> for Watch {
    fn event(
        _: &mut Self,
        _: &wl_registry::WlRegistry,
        _: wl_registry::Event,
        _: &GlobalListContents,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}
delegate_noop!(Watch: ignore WlSeat);
delegate_noop!(Watch: ignore ExtIdleNotifierV1);

impl Dispatch<ExtIdleNotificationV1, u8> for Watch {
    fn event(
        state: &mut Self,
        _: &ExtIdleNotificationV1,
        event: Event,
        percent: &u8,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let activity = match event {
            Event::Idled => Activity::Idle(*percent),
            Event::Resumed => Activity::Resumed,
            _ => return,
        };
        let _ = state.0.send(activity);
    }
}

pub fn watch(steps: Vec<(u32, u8)>, tx: Sender<Activity>) -> Result<()> {
    let conn = Connection::connect_to_env().context("connect to Wayland")?;
    let (globals, mut queue) = registry_queue_init::<Watch>(&conn)?;
    let handle = queue.handle();
    let seat: WlSeat = globals
        .bind(&handle, 1..=1, ())
        .context("no Wayland seat")?;
    let notifier: ExtIdleNotifierV1 = globals
        .bind(&handle, 2..=2, ())
        .context("compositor must support ext-idle-notify v2")?;
    for (ms, percent) in steps {
        notifier.get_input_idle_notification(ms, &seat, &handle, percent);
    }
    let mut state = Watch(tx);
    queue.roundtrip(&mut state)?;
    println!("Watching Wayland input idle time (ignoring idle inhibitors)");
    loop {
        queue
            .blocking_dispatch(&mut state)
            .context("Wayland disconnected")?;
    }
}
