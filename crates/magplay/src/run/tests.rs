use super::*;
use magplay_core::command::Id;
use std::io::Write;
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Shared(Arc<Mutex<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.lock().expect("lock").extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Runs the loop on `lines` (then `end`) and gives what it wrote, an event a line.
fn run_lines(lines: &[&str], end: Input) -> (Ended, Vec<Event>) {
    let (sender, receiver): (Sender<Input>, _) = mpsc::channel();
    for line in lines {
        sender.send(Input::Line(line.as_bytes().to_vec())).expect("send");
    }
    sender.send(end).expect("send");
    // Dropped, so the loop ends after the last input even when that is not `Closed`.
    drop(sender);
    let shared = Shared::default();
    let ended = run(&receiver, &mut Writer::to(Box::new(shared.clone())), hello(Backend::Vulkan, Drawing::Gpu));
    let text = String::from_utf8(shared.0.lock().expect("lock").clone()).expect("utf-8");
    (ended, text.lines().map(|l| serde_json::from_str(l).expect("an event")).collect())
}

#[test]
fn hello_comes_first_with_how_the_window_draws() {
    let (_, events) = run_lines(&[], Input::Closed);
    assert_eq!(events, [Event::Hello(hello(Backend::Vulkan, Drawing::Gpu))]);
}

#[test]
fn a_commands_events_come_before_its_ok() {
    let (_, events) = run_lines(&[r#"{"cmd":"close","id":1}"#], Input::Closed);
    assert_eq!(events[1..], [Event::Closed, Event::Ok { id: Id::Number(1) }]);
}

#[test]
fn a_failed_command_gives_its_error_alone() {
    let (_, events) = run_lines(&[r#"{"cmd":"play","id":2}"#], Input::Closed);
    assert!(matches!(&events[1..], [Event::Error { id: Some(Id::Number(2)), .. }]));
}

#[test]
fn quit_is_answered_and_ends_the_loop_before_later_lines() {
    let (ended, events) = run_lines(&[r#"{"cmd":"quit","id":3}"#, r#"{"cmd":"close","id":4}"#], Input::Closed);
    assert_eq!(ended, Ended::Quit);
    assert_eq!(events[1..], [Event::Ok { id: Id::Number(3) }]);
}

#[test]
fn the_host_closing_its_side_ends_the_loop() {
    let (ended, _) = run_lines(&[], Input::Closed);
    assert_eq!(ended, Ended::HostGone);
}

#[test]
fn a_line_too_long_is_bad_command_without_an_id() {
    let (_, events) = run_lines(&[], Input::TooLong);
    assert!(matches!(&events[1..], [Event::Error { id: None, .. }]));
}
