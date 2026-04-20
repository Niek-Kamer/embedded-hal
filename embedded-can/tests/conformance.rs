//! Conformance for `embedded-can` `Frame` defaults and bus traits.
//!
//! The existing `src/id.rs` unit tests cover `StandardId` / `ExtendedId`
//! validation. These tests cover:
//! - `Frame` default methods (`is_standard`, `is_data_frame`) routed
//!   through the required impls.
//! - `blocking::Can::{transmit, receive}` — drives the round-trip via `MockCan`.
//! - `nb::Can::{transmit, receive}` — same, returning `nb::Result<Option<Frame>>`.

use embedded_can::{ErrorKind, ExtendedId, Frame, Id, StandardId};
use test_support::can::{CanOp, MockCan, MockFrame};

// ---- Frame default methods ----

#[test]
fn is_standard_default_routes_through_is_extended() {
    // Default impl: `fn is_standard(&self) -> bool { !self.is_extended() }`
    let id_std = StandardId::new(0x123).unwrap();
    let std_frame = MockFrame::new(id_std, &[1, 2, 3]).unwrap();
    assert!(std_frame.is_standard());
    assert!(!std_frame.is_extended());

    let id_ext = ExtendedId::new(0x1ABCD).unwrap();
    let ext_frame = MockFrame::new(id_ext, &[]).unwrap();
    assert!(!ext_frame.is_standard());
    assert!(ext_frame.is_extended());
}

#[test]
fn is_data_frame_default_routes_through_is_remote_frame() {
    // Default impl: `fn is_data_frame(&self) -> bool { !self.is_remote_frame() }`
    let id = StandardId::new(0x100).unwrap();
    let data = MockFrame::new(id, &[0xAB]).unwrap();
    assert!(data.is_data_frame());
    assert!(!data.is_remote_frame());

    let remote = MockFrame::new_remote(id, 4).unwrap();
    assert!(!remote.is_data_frame());
    assert!(remote.is_remote_frame());
}

#[test]
fn frame_id_returns_constructed_id() {
    let id = ExtendedId::new(0xDEAD).unwrap();
    let f = MockFrame::new(id, &[]).unwrap();
    assert_eq!(f.id(), Id::Extended(id));
}

#[test]
fn frame_dlc_matches_data_length_for_data_frame() {
    let id = StandardId::new(0x1).unwrap();
    let f = MockFrame::new(id, &[1, 2, 3, 4, 5]).unwrap();
    assert_eq!(f.dlc(), 5);
    assert_eq!(f.data(), &[1, 2, 3, 4, 5]);
}

#[test]
fn frame_dlc_matches_requested_for_remote_frame() {
    let id = StandardId::new(0x1).unwrap();
    let f = MockFrame::new_remote(id, 7).unwrap();
    assert_eq!(f.dlc(), 7);
    assert_eq!(f.data(), &[]);
}

#[test]
fn frame_constructors_reject_oversized_payload() {
    let id = StandardId::new(0x1).unwrap();
    assert!(MockFrame::new(id, &[0; 9]).is_none());
    assert!(MockFrame::new_remote(id, 9).is_none());
}

// ---- blocking::Can ----

#[test]
fn blocking_transmit_then_receive() {
    use embedded_can::blocking::Can;
    let id = StandardId::new(0x1).unwrap();
    let outgoing = MockFrame::new(id, &[0xAA]).unwrap();
    let incoming = MockFrame::new(id, &[0xBB, 0xCC]).unwrap();
    let mut bus = MockCan::new([
        CanOp::Transmit(outgoing.clone()),
        CanOp::Receive(incoming.clone()),
    ]);
    bus.transmit(&outgoing).unwrap();
    assert_eq!(bus.receive().unwrap(), incoming);
    bus.done();
}

#[test]
fn blocking_transmit_propagates_error() {
    use embedded_can::blocking::Can;
    let id = StandardId::new(0x1).unwrap();
    let f = MockFrame::new(id, &[0]).unwrap();
    let mut bus = MockCan::new([CanOp::Err(ErrorKind::Overrun)]);
    let err = bus.transmit(&f).unwrap_err();
    assert_eq!(err, ErrorKind::Overrun);
    bus.done();
}

// ---- nb::Can ----

#[test]
fn nb_transmit_returns_ok_none_for_clean_send() {
    // The mock implementation returns `Ok(None)` to model "frame queued, no
    // older frame displaced". Real hardware can return `Ok(Some(displaced))`
    // to model a higher-priority overwrite.
    use embedded_can::nb::Can;
    let id = StandardId::new(0x1).unwrap();
    let f = MockFrame::new(id, &[0]).unwrap();
    let mut bus = MockCan::new([CanOp::Transmit(f.clone())]);
    let displaced = bus.transmit(&f).unwrap();
    assert!(displaced.is_none());
    bus.done();
}

#[test]
fn nb_receive_returns_frame() {
    use embedded_can::nb::Can;
    let id = StandardId::new(0x42).unwrap();
    let frame = MockFrame::new(id, &[0xDE, 0xAD]).unwrap();
    let mut bus = MockCan::new([CanOp::Receive(frame.clone())]);
    assert_eq!(bus.receive().unwrap(), frame);
    bus.done();
}

#[test]
fn nb_error_propagates_as_nb_other() {
    use embedded_can::nb::Can;
    let mut bus = MockCan::new([CanOp::Err(ErrorKind::Overrun)]);
    let err = bus.receive().unwrap_err();
    assert!(matches!(err, nb::Error::Other(ErrorKind::Overrun)));
    bus.done();
}
