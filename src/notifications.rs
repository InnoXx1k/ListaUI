//! Notifications of other programs, read from Windows on their own thread.
//!
//! Windows tells only packaged apps that a notification has come. The time of
//! the last one is in the registry though, so the list is read again only when
//! that time changes. Reading it all the time would keep the disk busy.

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::{KnownNotificationBindings, NotificationKinds, UserNotification};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_ANY, RegGetValueW};
use windows::core::{Result, w};

#[derive(Clone, PartialEq, Debug)]
pub struct Notification {
    pub id: u32,
    pub app: String,
    /// Opens the program that sent it.
    pub path: String,
    pub title: String,
    pub text: String,
    /// Seconds since 1970.
    pub time: u64,
}

#[derive(Clone, PartialEq, Debug, Default)]
pub struct Notifications {
    /// From the newest.
    pub list: Vec<Notification>,
    /// Windows lets us read them.
    pub allowed: bool,
    /// The user has not allowed reading notifications.
    pub denied: bool,
}

enum Request {
    Refresh,
    Remove(Vec<u32>),
}

pub struct Center {
    notifications: Arc<Mutex<Notifications>>,
    requests: Sender<Request>,
}

impl Center {
    pub fn start() -> Self {
        let notifications = Arc::new(Mutex::new(Notifications::default()));
        let (requests, received) = channel();
        let shared = notifications.clone();
        std::thread::spawn(move || {
            // Fails only on Windows editions without notifications.
            let _ = watch(&shared, &received);
        });
        Self {
            notifications,
            requests,
        }
    }

    pub fn get(&self) -> Notifications {
        self.notifications.lock().unwrap().clone()
    }

    pub fn refresh(&self) {
        let _ = self.requests.send(Request::Refresh);
    }

    pub fn remove(&self, ids: Vec<u32>) {
        // Shown as removed at once, Windows confirms it with the next reading.
        let mut notifications = self.notifications.lock().unwrap();
        notifications.list.retain(|one| !ids.contains(&one.id));
        let _ = self.requests.send(Request::Remove(ids));
    }
}

fn watch(shared: &Mutex<Notifications>, requests: &Receiver<Request>) -> Result<()> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let listener = UserNotificationListener::Current()?;
    listener.RequestAccessAsync()?.join()?;
    let mut last = None;
    loop {
        let newest = last_time();
        if last != Some(newest) {
            last = Some(newest);
            let notifications = read(&listener)?;
            *shared.lock().unwrap() = notifications;
        }
        match requests.recv_timeout(Duration::from_secs(1)) {
            Ok(Request::Refresh) => last = None,
            Ok(Request::Remove(ids)) => {
                for id in ids {
                    // It may be gone already.
                    let _ = listener.RemoveNotification(id);
                }
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// None before the first notification ever; then only `Refresh` helps.
fn last_time() -> Option<u64> {
    let mut time = 0u64;
    let mut size = size_of::<u64>() as u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Notifications\\Settings");
    let name = w!("LastNotificationAddedTime");
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_ANY,
            None,
            Some(&raw mut time as *mut _),
            Some(&mut size),
        )
    };
    result.is_ok().then_some(time)
}

fn read(listener: &UserNotificationListener) -> Result<Notifications> {
    if listener.GetAccessStatus()? != UserNotificationListenerAccessStatus::Allowed {
        return Ok(Notifications {
            list: Vec::new(),
            allowed: false,
            denied: true,
        });
    }
    let found = listener
        .GetNotificationsAsync(NotificationKinds::Toast)?
        .join()?;
    // One notification that cannot be read must not hide the others.
    let mut list: Vec<Notification> = found
        .into_iter()
        .filter_map(|notification| describe(&notification).ok())
        .collect();
    list.sort_by_key(|notification| std::cmp::Reverse(notification.time));
    Ok(Notifications {
        list,
        allowed: true,
        denied: false,
    })
}

fn describe(notification: &UserNotification) -> Result<Notification> {
    /// Windows counts from 1601 in units of 100 ns.
    const SECONDS_TO_1970: i64 = 11_644_473_600;
    let visual = notification.Notification()?.Visual()?;
    let binding = visual.GetBinding(&KnownNotificationBindings::ToastGeneric()?)?;
    let mut texts = Vec::new();
    for text in binding.GetTextElements()? {
        texts.push(text.Text()?.to_string_lossy());
    }
    let mut texts = texts.into_iter();
    let app = notification.AppInfo()?;
    let time = notification.CreationTime()?.universal_time / 10_000_000 - SECONDS_TO_1970;
    Ok(Notification {
        id: notification.Id()?,
        app: app.DisplayInfo()?.DisplayName()?.to_string_lossy(),
        path: format!(
            "shell:AppsFolder\\{}",
            app.AppUserModelId()?.to_string_lossy()
        ),
        title: texts.next().unwrap_or_default(),
        text: texts.collect::<Vec<_>>().join(" "),
        time: time as u64,
    })
}
