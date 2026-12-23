use super::*;
use magplay_core::command::Command;
use std::io::Cursor;
use std::sync::{Arc, Mutex};

fn inputs(text: &[u8]) -> Vec<Input> {
    let mut reader = Cursor::new(text.to_vec());
    let mut all = Vec::new();
    loop {
        let input = read_line(&mut reader).expect("a read from memory");
        let closed = matches!(input, Input::Closed);
        all.push(input);
        if closed {
            return all;
        }
    }
}

fn code_and_id(line: &[u8]) -> (ErrorCode, Option<Id>) {
    let (id, error) = parse(line).expect_err("the line should be refused");
    (error.code(), id)
}

#[test]
fn lines_come_one_by_one_and_then_closed() {
    let all = inputs(b"{\"cmd\":\"play\"}\n{\"cmd\":\"pause\"}");
    assert!(matches!(&all[0], Input::Line(l) if l == b"{\"cmd\":\"play\"}"));
    // The last line may lack its newline: the host may close without one.
    assert!(matches!(&all[1], Input::Line(l) if l == b"{\"cmd\":\"pause\"}"));
    assert!(matches!(all[2], Input::Closed));
}

#[test]
fn a_line_over_the_limit_is_dropped_whole_and_reading_goes_on() {
    let mut text = vec![b'x'; MAX_LINE + 10];
    text.extend_from_slice(b"\n{\"cmd\":\"play\"}\n");
    let all = inputs(&text);
    assert!(matches!(all[0], Input::TooLong));
    assert!(matches!(&all[1], Input::Line(l) if l == b"{\"cmd\":\"play\"}"));
    assert!(matches!(all[2], Input::Closed));
}

#[test]
fn a_line_at_the_limit_is_read() {
    let mut text = vec![b' '; MAX_LINE];
    text.push(b'\n');
    assert!(matches!(&inputs(&text)[0], Input::Line(l) if l.len() == MAX_LINE));
}

#[test]
fn a_command_is_parsed_with_its_id() {
    let request = parse(br#"{"cmd":"play","id":3,"later_field":true}"#).expect("play");
    assert_eq!(request.command, Command::Play);
    assert_eq!(request.id, Some(Id::Number(3)));
}

#[test]
fn lines_that_are_not_commands_are_bad_command() {
    assert_eq!(code_and_id(b"\xff\xfe"), (ErrorCode::BadCommand, None));
    assert_eq!(code_and_id(b"not json"), (ErrorCode::BadCommand, None));
    assert_eq!(code_and_id(b"[1,2]"), (ErrorCode::BadCommand, None));
}

#[test]
fn an_unknown_command_is_bad_command_with_its_id() {
    let (code, id) = code_and_id(br#"{"cmd":"dance","id":"a"}"#);
    assert_eq!(code, ErrorCode::BadCommand);
    assert_eq!(id, Some(Id::Text("a".into())));
}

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

#[test]
fn each_event_is_one_line() {
    let shared = Shared::default();
    let mut writer = Writer::to(Box::new(shared.clone()));
    writer.send(&Event::Ok { id: Id::Number(1) }).expect("send");
    writer.send(&Event::Ok { id: Id::Number(2) }).expect("send");
    let text = String::from_utf8(shared.0.lock().expect("lock").clone()).expect("utf-8");
    assert_eq!(text, "{\"event\":\"ok\",\"id\":1}\n{\"event\":\"ok\",\"id\":2}\n");
}

/// A test double: standard input that fails after its first line.
struct FailsAfter(Cursor<Vec<u8>>);

impl std::io::Read for FailsAfter {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        match self.0.read(buf)? {
            0 => Err(std::io::Error::other("a test double: the read fails")),
            n => Ok(n),
        }
    }
}

#[test]
fn a_read_that_fails_is_an_error_not_the_host_closing() {
    let mut reader = std::io::BufReader::new(FailsAfter(Cursor::new(b"{\"cmd\":\"play\"}\n".to_vec())));
    assert!(matches!(read_line(&mut reader), Ok(Input::Line(_))));
    assert!(read_line(&mut reader).is_err());
}

#[test]
fn a_known_command_with_a_bad_field_is_bad_value() {
    let (code, id) = code_and_id(br#"{"cmd":"rate","value":3,"id":7}"#);
    assert_eq!(code, ErrorCode::BadValue);
    assert_eq!(id, Some(Id::Number(7)));
    assert_eq!(code_and_id(br#"{"cmd":"step","frames":"two"}"#).0, ErrorCode::BadValue);
    assert_eq!(code_and_id(br#"{"cmd":"open"}"#).0, ErrorCode::BadValue, "a field missing");
}

#[test]
fn every_command_name_is_known() {
    // The list and the enum must agree: each name deserializes, at least to a field error.
    for name in COMMAND_NAMES {
        let line = format!(r#"{{"cmd":"{name}"}}"#);
        if let Err((_, e)) = parse(line.as_bytes()) {
            assert_eq!(e.code(), ErrorCode::BadValue, "{name}: known, so only its fields can be wrong");
        }
    }
}
