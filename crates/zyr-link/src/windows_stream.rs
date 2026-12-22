//! A link's named pipe on Windows, read and written in large pieces.
//!
//! The runtime's own pipes read four kilobytes at a time, whatever room
//! they are given, and ask the system for the next ones only once those
//! are taken: a picture of a hundred kilobytes took twenty-five turns of
//! the runtime to come off the pipe, on each of the two pipes it crosses
//! on its way to the screen. This one takes everything the pipe holds in
//! a single read, and a pipe made here holds a whole large picture, so
//! that writing one never waits for the other end to have read half of
//! it.
//!
//! Every read and every write is overlapped: the system either does it
//! on the spot, which is the ordinary case and costs no turn at all, or
//! says it will, and signals an event when it has. A thread of the
//! system's own pool waits on that event and wakes the task.
//!
//! Until an operation is over, the system writes into its structure and
//! its buffer whatever becomes of the task. Both live in [`Transfer`],
//! which gives them back only once the system has let go of them.

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
use std::pin::Pin;
use std::ptr::{self, NonNull};
use std::sync::{Arc, Mutex, PoisonError};
use std::task::{Context, Poll, Waker, ready};

use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use windows_sys::Win32::Foundation::{
    ERROR_BROKEN_PIPE, ERROR_IO_INCOMPLETE, ERROR_IO_PENDING, ERROR_NO_DATA, ERROR_PIPE_CONNECTED,
    ERROR_PIPE_NOT_CONNECTED, GENERIC_READ, GENERIC_WRITE, HANDLE, INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, OPEN_EXISTING,
    PIPE_ACCESS_DUPLEX, ReadFile, SECURITY_IDENTIFICATION, SECURITY_SQOS_PRESENT, WriteFile,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS,
    PIPE_TYPE_BYTE, PIPE_WAIT,
};
use windows_sys::Win32::System::Threading::{
    CreateEventW, INFINITE, RegisterWaitForSingleObject, UnregisterWaitEx, WT_EXECUTEINWAITTHREAD,
    WT_EXECUTEONLYONCE, WaitForSingleObject,
};

use crate::windows_pipe::with_access;

/// What the pipe holds each way before a write has to wait for the other
/// end: a picture of the fastest stream offered, its parity with it,
/// twice over. No more than that: what waits here is a picture getting
/// old, and only a pipe that is full tells whoever writes to drop some.
const HELD: u32 = 512 * 1024;

/// Most bytes one read or one write moves.
const PIECE: usize = 256 * 1024;

/// One end of a link's pipe, connected.
pub(crate) struct Stream {
    reading: Transfer,
    /// What the last read brought and nobody has taken yet.
    read: std::ops::Range<usize>,
    /// The other end has gone and everything it said was read.
    ended: bool,
    writing: Transfer,
    pipe: Arc<OwnedHandle>,
}

/// A pipe made and waiting for its one connection.
pub(crate) struct Waiting {
    pipe: Arc<OwnedHandle>,
}

impl Waiting {
    /// Makes the pipe `name`, which nobody holds, for one connection
    /// ever, by the accounts `access` names.
    pub(crate) fn claim(name: &str, access: &str) -> io::Result<Self> {
        let name = wide(name);
        let pipe = with_access(access, |attributes| {
            // SAFETY: a null-terminated name and attributes that outlive
            // the call, which only reads them.
            let raw = unsafe {
                CreateNamedPipeW(
                    name.as_ptr(),
                    // Only the first instance claims a name: whoever sat
                    // on it earlier makes this fail rather than answer in
                    // the link's place.
                    PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED | FILE_FLAG_FIRST_PIPE_INSTANCE,
                    PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                    // And no second instance may join it later.
                    1,
                    HELD,
                    HELD,
                    0,
                    attributes,
                )
            };
            owned(raw)
        })?;
        Ok(Self {
            pipe: Arc::new(pipe),
        })
    }

    /// Waits for the other end.
    pub(crate) async fn accept(self) -> io::Result<Stream> {
        let mut connecting = Transfer::new(self.pipe.clone(), 0)?;
        // SAFETY: the pipe is open for overlapped calls, and `Transfer`
        // keeps the structure until the system is done with it.
        let started =
            connecting.start(|pipe, _, overlapped| unsafe { ConnectNamedPipe(pipe, overlapped) });
        match started {
            // Whoever came between the pipe being made and this call is
            // connected already.
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_CONNECTED as i32) => {}
            Err(e) => return Err(e),
            Ok(()) => {
                std::future::poll_fn(|cx| connecting.poll_done(cx)).await?;
            }
        }
        Stream::over(self.pipe)
    }
}

/// Opens the pipe `name` another process made.
pub(crate) fn open(name: &str) -> io::Result<Stream> {
    let name = wide(name);
    // SAFETY: a null-terminated name that outlives the call.
    let raw = unsafe {
        CreateFileW(
            name.as_ptr(),
            GENERIC_READ | GENERIC_WRITE,
            0,
            ptr::null(),
            OPEN_EXISTING,
            // The other end may learn who this is, and never act as it.
            FILE_FLAG_OVERLAPPED | SECURITY_SQOS_PRESENT | SECURITY_IDENTIFICATION,
            ptr::null_mut(),
        )
    };
    Stream::over(Arc::new(owned(raw)?))
}

impl Stream {
    fn over(pipe: Arc<OwnedHandle>) -> io::Result<Self> {
        Ok(Self {
            reading: Transfer::new(pipe.clone(), PIECE)?,
            read: 0..0,
            ended: false,
            writing: Transfer::new(pipe.clone(), PIECE)?,
            pipe,
        })
    }

    pub(crate) fn raw(&self) -> RawHandle {
        self.pipe.as_raw_handle()
    }
}

impl AsyncRead for Stream {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if buf.remaining() == 0 {
            return Poll::Ready(Ok(()));
        }
        while this.read.is_empty() {
            if this.ended {
                return Poll::Ready(Ok(()));
            }
            if !this.reading.under_way {
                // SAFETY: the pipe is open for overlapped calls, and
                // `Transfer` keeps the structure and the buffer until the
                // system is done with them.
                let started = this.reading.start(|pipe, buffer, overlapped| unsafe {
                    ReadFile(
                        pipe,
                        buffer.as_mut_ptr(),
                        buffer.len() as u32,
                        ptr::null_mut(),
                        overlapped,
                    )
                });
                if let Err(e) = started {
                    if !is_the_end(&e) {
                        return Poll::Ready(Err(e));
                    }
                    this.ended = true;
                    continue;
                }
            }
            match ready!(this.reading.poll_done(cx)) {
                Ok(count) => this.read = 0..count,
                Err(e) if is_the_end(&e) => this.ended = true,
                Err(e) => return Poll::Ready(Err(e)),
            }
        }
        let count = this.read.len().min(buf.remaining());
        let from = this.read.start;
        buf.put_slice(&this.reading.buffer[from..from + count]);
        this.read.start += count;
        Poll::Ready(Ok(()))
    }
}

impl AsyncWrite for Stream {
    /// Hands the system a copy of `data`, once it has taken what it was
    /// handed before. [`poll_flush`](Self::poll_flush) says when this one
    /// is taken in turn.
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        ready!(this.poll_written(cx))?;
        if data.is_empty() {
            return Poll::Ready(Ok(0));
        }
        let count = data.len().min(PIECE);
        this.writing.buffer[..count].copy_from_slice(&data[..count]);
        // SAFETY: as for the read; the system only reads the buffer.
        this.writing.start(|pipe, buffer, overlapped| unsafe {
            WriteFile(
                pipe,
                buffer.as_ptr(),
                count as u32,
                ptr::null_mut(),
                overlapped,
            )
        })?;
        Poll::Ready(Ok(count))
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.get_mut().poll_written(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        self.poll_flush(cx)
    }
}

impl Stream {
    /// Whether the system has taken the last write.
    fn poll_written(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        if self.writing.under_way {
            ready!(self.writing.poll_done(cx))?;
        }
        Poll::Ready(Ok(()))
    }
}

/// Whether that is how the system says the other end has gone.
fn is_the_end(e: &io::Error) -> bool {
    [ERROR_BROKEN_PIPE, ERROR_PIPE_NOT_CONNECTED, ERROR_NO_DATA]
        .iter()
        .any(|code| e.raw_os_error() == Some(*code as i32))
}

/// One overlapped operation at a time on a pipe, and all the system
/// touches while it lasts.
struct Transfer {
    pipe: Arc<OwnedHandle>,
    /// Signalled by the system when the operation is over.
    event: OwnedHandle,
    /// Written by the system for as long as an operation is under way:
    /// allocated apart, and only ever reached by its address.
    overlapped: NonNull<OVERLAPPED>,
    buffer: Box<[u8]>,
    under_way: bool,
    /// The wait on the event, while the operation has not ended on the
    /// spot.
    wait: Option<Wait>,
}

// SAFETY: the structure and the buffer belong to this value alone, the
// system reaching them only between a start and the end `poll_done` or
// `drop` waits for, from no particular thread; handles may be used from
// any.
unsafe impl Send for Transfer {}

impl Transfer {
    fn new(pipe: Arc<OwnedHandle>, room: usize) -> io::Result<Self> {
        // SAFETY: an unnamed manual-reset event, not signalled.
        let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            pipe,
            // SAFETY: the handle just made, owned by nobody else.
            event: unsafe { OwnedHandle::from_raw_handle(event) },
            overlapped: NonNull::from(Box::leak(Box::<OVERLAPPED>::default())),
            buffer: vec![0; room].into_boxed_slice(),
            under_way: false,
            wait: None,
        })
    }

    /// Starts the operation `call` makes. Never while one is under way.
    fn start(
        &mut self,
        call: impl FnOnce(HANDLE, &mut [u8], *mut OVERLAPPED) -> i32,
    ) -> io::Result<()> {
        debug_assert!(!self.under_way);
        // SAFETY: allocated in `new`, and the system has let go of it: no
        // operation is under way.
        unsafe {
            self.overlapped.as_ptr().write(OVERLAPPED {
                hEvent: self.event.as_raw_handle(),
                ..Default::default()
            });
        }
        let done = call(
            self.pipe.as_raw_handle(),
            &mut self.buffer,
            self.overlapped.as_ptr(),
        );
        if done == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return Err(e);
            }
        }
        self.under_way = true;
        Ok(())
    }

    /// How many bytes the operation under way moved, once it is over.
    fn poll_done(&mut self, cx: &mut Context<'_>) -> Poll<io::Result<usize>> {
        // The first look costs nothing but a glance at the structure, and
        // finds most operations over.
        if self.wait.is_none() {
            if let Some(result) = self.result(false) {
                return Poll::Ready(result);
            }
            self.wait = Some(Wait::on(&self.event)?);
        }
        if let Some(wait) = &self.wait {
            wait.wakes(cx.waker());
        }
        // After the waker is in place: an operation ending in between is
        // seen here, one ending later wakes the task.
        match self.result(false) {
            Some(result) => {
                self.wait = None;
                Poll::Ready(result)
            }
            None => Poll::Pending,
        }
    }

    /// What became of the operation under way: nothing while it is not
    /// over, unless told to wait for it.
    fn result(&mut self, wait: bool) -> Option<io::Result<usize>> {
        let mut moved = 0;
        // SAFETY: the structure of an operation started on this pipe, and
        // a count of ours. Its event is reset by hand, by the next
        // operation alone, so waiting on it ends whoever else waits.
        let over = unsafe {
            GetOverlappedResult(
                self.pipe.as_raw_handle(),
                self.overlapped.as_ptr(),
                &mut moved,
                i32::from(wait),
            )
        };
        if over == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() == Some(ERROR_IO_INCOMPLETE as i32) {
                return None;
            }
            self.ended();
            return Some(Err(e));
        }
        self.ended();
        Some(Ok(moved as usize))
    }

    /// The operation is over, down to the signal of its event.
    ///
    /// The system writes what became of an operation an instant before it
    /// signals the event. Taken for over in between, the signal would come
    /// to the next operation, or to a buffer given back.
    fn ended(&mut self) {
        // SAFETY: an event of ours, signalled or about to be.
        unsafe { WaitForSingleObject(self.event.as_raw_handle(), INFINITE) };
        self.under_way = false;
    }
}

impl Drop for Transfer {
    fn drop(&mut self) {
        self.wait = None;
        if self.under_way {
            // SAFETY: the operation under way on this pipe. One already
            // over says so, which changes nothing: its result is waited
            // for either way.
            unsafe { CancelIoEx(self.pipe.as_raw_handle(), self.overlapped.as_ptr()) };
            // The system lets go of the structure and of the buffer only
            // then; a cancelled operation ends at once.
            let _ = self.result(true);
        }
        // SAFETY: leaked in `new`, given back once here, nobody holding it
        // any more.
        drop(unsafe { Box::from_raw(self.overlapped.as_ptr()) });
    }
}

/// A thread of the system's pool waiting on an event, to wake a task once
/// it is signalled.
struct Wait {
    registered: HANDLE,
    /// Kept where the pool's thread reaches it, by its address.
    waker: Arc<Mutex<Option<Waker>>>,
}

// SAFETY: the registration may be undone from any thread, and the waker
// is behind its lock.
unsafe impl Send for Wait {}

impl Wait {
    fn on(event: &OwnedHandle) -> io::Result<Self> {
        let waker = Arc::new(Mutex::new(None));
        let mut registered = ptr::null_mut();
        // SAFETY: an event of ours, that outlives the registration as its
        // `Transfer` drops the wait first; the context is the waker's
        // place, which this value holds until the registration is undone.
        let made = unsafe {
            RegisterWaitForSingleObject(
                &mut registered,
                event.as_raw_handle(),
                Some(signalled),
                Arc::as_ptr(&waker).cast::<c_void>(),
                INFINITE,
                WT_EXECUTEINWAITTHREAD | WT_EXECUTEONLYONCE,
            )
        };
        if made == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(Self { registered, waker })
    }

    /// The task to wake.
    fn wakes(&self, waker: &Waker) {
        let mut kept = self.waker.lock().unwrap_or_else(PoisonError::into_inner);
        if !kept.as_ref().is_some_and(|kept| kept.will_wake(waker)) {
            *kept = Some(waker.clone());
        }
    }
}

impl Drop for Wait {
    fn drop(&mut self) {
        // SAFETY: registered in `on` and undone once here. This waits for
        // the call it may be making to return, after which nothing
        // reaches the waker's place any more.
        unsafe { UnregisterWaitEx(self.registered, INVALID_HANDLE_VALUE) };
    }
}

/// Called by a thread of the system's pool once the event is signalled.
unsafe extern "system" fn signalled(context: *mut c_void, _timed_out: bool) {
    // SAFETY: the address `Wait::on` gave, whose value lives until the
    // registration is undone, which waits for this call.
    let waker = unsafe { &*context.cast::<Mutex<Option<Waker>>>() };
    let waker = waker.lock().unwrap_or_else(PoisonError::into_inner).take();
    if let Some(waker) = waker {
        waker.wake();
    }
}

/// A handle the system just made, or why it made none.
fn owned(raw: HANDLE) -> io::Result<OwnedHandle> {
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a handle just made, owned by nobody else.
    Ok(unsafe { OwnedHandle::from_raw_handle(raw) })
}

/// Text as Windows takes it.
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
