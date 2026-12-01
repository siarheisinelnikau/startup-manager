//! Windows instance ownership and relaunch delivery for one data directory.
use anyhow::{Context, Result};
use std::{
    io,
    marker::PhantomData,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    path::Path,
    ptr,
    rc::Rc,
    sync::Arc,
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{
        ERROR_ALREADY_EXISTS, GetLastError, HANDLE, SetLastError, WAIT_ABANDONED, WAIT_FAILED,
        WAIT_OBJECT_0, WAIT_TIMEOUT,
    },
    System::Threading::{
        CreateEventW, CreateMutexW, INFINITE, ReleaseMutex, ResetEvent, SetEvent,
        WaitForMultipleObjects, WaitForSingleObject,
    },
};

// Let a relaunch survive cold initialization, while bounding its wait if the UI is stuck.
const ACK_TIMEOUT_MS: u32 = 5_000;

pub(crate) struct Instance {
    // Drop order matters. Remove the older-version guard before making ownership available.
    _legacy: OwnedHandle,
    _owner: Owner,
    activate: Arc<OwnedHandle>,
    activated: OwnedHandle,
}

impl Instance {
    pub(crate) fn acquire(directory: &Path) -> Result<Option<Self>> {
        let identity = crate::windows_sources::hash(directory.to_string_lossy().as_bytes());
        let prefix = format!("Local\\StartupManager-{identity}");
        let (mutex, _) = create_mutex(&format!("{prefix}-Owner"))?;
        let activate = Arc::new(create_event(Some(&format!("{prefix}-Activate")), false)?);
        let activated = create_event(Some(&format!("{prefix}-Activated")), true)?;

        // SAFETY: The handle is a live mutex. This thread does not own it yet.
        let mut status = unsafe { WaitForSingleObject(mutex.as_raw_handle(), 0) };
        if status == WAIT_TIMEOUT {
            // SAFETY: `activated` is live and manual-reset. Concurrent launches can share an
            // acknowledgement because they all ask to show the same window.
            if unsafe { ResetEvent(activated.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error())
                    .context("Cannot reset relaunch acknowledgement");
            }
            signal(&activate)?;
            // Check ownership first. If the primary exits without servicing the request, this
            // invocation can become the primary. An abandoned mutex covers abrupt termination.
            status = wait(
                &[mutex.as_raw_handle(), activated.as_raw_handle()],
                ACK_TIMEOUT_MS,
            );
        }

        match status {
            WAIT_OBJECT_0 | WAIT_ABANDONED => {
                let owner = Owner {
                    handle: mutex,
                    _thread: PhantomData,
                };
                // v0.2.0 holds this object's handle without owning the mutex. Keeping it for
                // the duration of a new instance prevents both binaries from using shared data.
                let Some(legacy) = claim_legacy_guard(&prefix, status == WAIT_ABANDONED)? else {
                    return Ok(None);
                };
                Ok(Some(Self {
                    _legacy: legacy,
                    _owner: owner,
                    activate,
                    activated,
                }))
            }
            value if value == WAIT_OBJECT_0 + 1 || value == WAIT_TIMEOUT => Ok(None),
            WAIT_FAILED => {
                Err(io::Error::last_os_error()).context("Cannot wait for the application instance")
            }
            value => anyhow::bail!("Unexpected application instance wait result: {value}"),
        }
    }

    pub(crate) fn listen(
        &self,
        mut notify: impl FnMut() -> bool + Send + 'static,
    ) -> Result<Listener> {
        let activate = self.activate.clone();
        let stop = Arc::new(create_event(None, false)?);
        let stopping = stop.clone();
        let thread = thread::Builder::new()
            .name("instance-activation".into())
            .spawn(move || {
                let handles = [stopping.as_raw_handle(), activate.as_raw_handle()];
                while wait(&handles, INFINITE) == WAIT_OBJECT_0 + 1 && notify() {}
            })?;
        Ok(Listener {
            stop,
            thread: Some(thread),
        })
    }

    pub(crate) fn acknowledge(&self) -> Result<()> {
        signal(&self.activated)
    }
}

fn claim_legacy_guard(name: &str, recovering: bool) -> Result<Option<OwnedHandle>> {
    // On abrupt exit Windows can abandon the owner thread's mutex before closing the dead
    // process's legacy handle. Wait only on that recovery path, while holding the new mutex.
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let (handle, existed) = create_mutex(name)?;
        if !existed {
            return Ok(Some(handle));
        }
        drop(handle);
        if !recovering || Instant::now() >= deadline {
            return Ok(None);
        }
        thread::sleep(Duration::from_millis(10));
    }
}

struct Owner {
    handle: OwnedHandle,
    // Win32 ownership must be released by the thread that acquired it.
    _thread: PhantomData<Rc<()>>,
}

impl Drop for Owner {
    fn drop(&mut self) {
        // SAFETY: Owner is created only after acquiring this mutex and cannot be sent to another thread.
        unsafe { ReleaseMutex(self.handle.as_raw_handle()) };
    }
}

pub(crate) struct Listener {
    stop: Arc<OwnedHandle>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Listener {
    fn drop(&mut self) {
        if signal(&self.stop).is_ok()
            && let Some(thread) = self.thread.take()
        {
            let _ = thread.join();
        }
    }
}

fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain([0]).collect()
}

fn create_mutex(name: &str) -> Result<(OwnedHandle, bool)> {
    let name = wide(name);
    // SAFETY: The name is NUL-terminated and lives through the call. Default security
    // attributes create a non-inheritable handle.
    let handle = unsafe {
        SetLastError(0);
        CreateMutexW(ptr::null(), 0, name.as_ptr())
    };
    let error = unsafe { GetLastError() };
    if handle.is_null() {
        return Err(io::Error::from_raw_os_error(error as i32))
            .context("Cannot open the application instance mutex");
    }
    // SAFETY: The successful API call transferred ownership of a new handle.
    Ok((
        unsafe { OwnedHandle::from_raw_handle(handle) },
        error == ERROR_ALREADY_EXISTS,
    ))
}

fn create_event(name: Option<&str>, manual_reset: bool) -> Result<OwnedHandle> {
    let name = name.map(wide);
    // SAFETY: The optional name is NUL-terminated and lives through the call.
    let handle = unsafe {
        CreateEventW(
            ptr::null(),
            manual_reset.into(),
            0,
            name.as_ref().map_or(ptr::null(), |name| name.as_ptr()),
        )
    };
    if handle.is_null() {
        return Err(io::Error::last_os_error())
            .context("Cannot open the application instance event");
    }
    // SAFETY: The successful API call transferred ownership of a new handle.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

fn wait(handles: &[HANDLE; 2], milliseconds: u32) -> u32 {
    // SAFETY: Both callers keep these handles alive throughout the wait. The array length
    // matches the handle count passed to Win32.
    unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, milliseconds) }
}

fn signal(event: &OwnedHandle) -> Result<()> {
    // SAFETY: The owned handle is a live event created by `create_event`.
    if unsafe { SetEvent(event.as_raw_handle()) } == 0 {
        return Err(io::Error::last_os_error())
            .context("Cannot signal the application instance event");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
