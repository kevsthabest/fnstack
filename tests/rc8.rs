// Only the disk and DIAG counters are simulated. No network listener.
use std::io::{self, Read, Write};
const MAX: usize = 1514;
struct Bench;
impl agent::Disk for Bench {
    fn job_command(&mut self, cmd: &[u8], out: &mut [u8]) -> usize {
        if cmd != b"HEALTH" {
            return 0;
        }
        let mut line = String::from("200 H1");
        for n in [123, 123, 81, 1, 0, 0, 6, 0, 0, 2, 1, 8976, 360000] {
            line.push_str(&format!(" {n:08X}"));
        }
        line.push_str("\r\n");
        out[..line.len()].copy_from_slice(line.as_bytes());
        line.len()
    }
    fn create(&mut self) -> bool {
        false
    }
    fn write(&mut self, _: &[u8]) -> bool {
        false
    }
    fn commit(&mut self, _: &[u8]) -> bool {
        false
    }
    fn abort(&mut self) {}
    fn open(&mut self, _: &[u8]) -> Option<usize> {
        None
    }
    fn read(&mut self, _: &mut [u8]) -> bool {
        false
    }
    fn close(&mut self) {}
    fn delete(&mut self, _: &[u8]) -> bool {
        false
    }
}
fn main() {
    let route = wire::Route {
        local: wire::SERVER,
        peer: wire::LOCAL,
        dest: [2, 0, 0, 0, 0, 2],
    };
    let mut tcp = tcp::Tcp::new();
    assert!(tcp.bind(route));
    let mut a = agent::Agent::new(Bench, *b"0123456789abcdef0123456789abcdef");
    a.wifi();
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    let mut frame = [0; MAX];
    let mut buf = [0; MAX];
    for tick in 0..1000 {
        let mut len = [0; 2];
        if input.read_exact(&mut len).is_err() {
            break;
        }
        let n = u16::from_le_bytes(len) as usize;
        input.read_exact(&mut frame[..n]).unwrap();
        let segment = if n == 0 {
            None
        } else {
            let (proto, s) = wire::receive(&frame[..n], &wire::PEER, false, route).unwrap();
            assert_eq!(proto, 6);
            Some(s)
        };
        let size = tcp.service(tick, segment, &mut a, &wire::PEER, &mut buf);
        output.write_all(&(size as u16).to_le_bytes()).unwrap();
        output.write_all(&buf[..size]).unwrap();
        output.flush().unwrap();
    }
}
