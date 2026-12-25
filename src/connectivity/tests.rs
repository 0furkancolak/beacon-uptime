use std::net::TcpListener;

use super::*;

fn address(listener: &TcpListener) -> (String, u16) {
    ("127.0.0.1".into(), listener.local_addr().unwrap().port())
}

#[test]
fn one_reachable_host_is_enough() {
    let open = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed = address(&TcpListener::bind("127.0.0.1:0").unwrap());
    assert_eq!(Connectivity::new(vec![closed.clone(), address(&open)]).network(), Network::Available);
    assert_eq!(Connectivity::new(vec![closed]).network(), Network::Unavailable);
    assert_eq!(Connectivity::new(vec![]).network(), Network::Available);
}
