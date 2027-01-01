//! moodex-winproc - Windows process tracking: job objects, WMI events, launching.
// The only crate allowed `unsafe`; every block carries a SAFETY comment.
#![allow(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))] // tests may unwrap

mod canon;
mod cmdline;
mod desktop;
mod handle;
mod icon;
mod job;
mod launch;
mod scan;
mod screens;
mod watch;

pub use canon::{canonicalize, is_process_alive, process_image_path};
pub use cmdline::build_command_line;
pub use desktop::{claim_single_copy, open_program, set_app_id, Claim, WindowRef};
pub use handle::OwnedHandle;
pub use icon::exe_icon_rgba;
pub use job::JobObject;
pub use launch::{launch_tracked, ExitReason, LaunchError, LaunchMethod, TrackedLaunch};
pub use scan::scan_running;
pub use watch::{match_process, watch_processes, ProcEvent, ProcEventKind, SharedRegistry, WatchError};
