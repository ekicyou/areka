use super::*;

#[test]
fn waiting_returns_at_once_without_tickets_and_reports_what_is_left_at_the_limit() {
    let writes = OutsideWrites::default();
    assert_eq!(writes.wait(Duration::ZERO), 0);
    let (first, second) = (writes.ticket(), writes.ticket());
    assert_eq!(writes.wait(Duration::from_millis(1)), 2);
    drop(first);
    assert_eq!(writes.wait(Duration::ZERO), 1);
    drop(second);
    assert_eq!(writes.wait(Duration::ZERO), 0);
}

#[test]
fn a_ticket_dropped_on_another_thread_ends_the_wait() {
    let writes = OutsideWrites::default();
    let ticket = writes.ticket();
    let worker = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        drop(ticket);
    });
    assert_eq!(writes.wait(Duration::from_secs(60)), 0);
    worker.join().expect("札を落とせる");
}
