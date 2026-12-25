use super::*;
use std::io::{BufRead, BufReader};
use std::net::TcpListener;

const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

#[test]
fn pinned_ranges_cover_only_the_installer_files() {
    let manifest: Manifest = serde_json::from_str(include_str!("../../../subtitles.json")).unwrap();
    let targets = manifest.targets(true).collect::<Vec<_>>();
    let mut names = targets.iter().map(Target::destination).collect::<Vec<_>>();
    let mut expected = include_str!("../../../../leonida-setup/library.txt")
        .lines()
        .collect::<Vec<_>>();
    names.sort();
    expected.sort();
    assert_eq!(names, expected);
    assert_eq!(manifest.targets(false).count(), 9);
    for target in targets {
        let entry = target.entry;
        assert!(entry.offset + entry.compressed as u64 <= target.archive.size);
        assert_eq!(
            entry.sha256.len(),
            entry.compressed.div_ceil(manifest.chunk)
        );
        assert!(entry
            .sha256
            .iter()
            .all(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())));
    }
}

fn archive() -> Archive {
    Archive {
        asset: "test.zip".into(),
        id: 1,
        size: 5,
        entries: BTreeMap::new(),
        redirect: Mutex::new(None),
    }
}

fn client() -> Client {
    Client {
        agent: ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(2))
            .build(),
        cache: None,
        cache_warning: std::sync::Once::new(),
        archives: None,
        progress: Mutex::new(Progress {
            total: 3,
            local: 0,
            received: 0,
            retries: 0,
            start: Instant::now(),
            last: Instant::now(),
            to_stderr: false,
        }),
    }
}

#[test]
fn cache_and_archive_require_the_pinned_hash_and_length() {
    let mut part = Part {
        archive: &archive(),
        offset: 2,
        sha: ABC,
        output: &mut [0; 3],
    };
    let (temp, file) = TempFileGuard::create(&env::temp_dir().join("leonida-sample")).unwrap();
    drop(file);
    save(&temp.0, b"abc").unwrap();
    part.read_file(&temp.0, 0, 3).unwrap();
    save(&temp.0, b"abd").unwrap();
    assert!(part.read_file(&temp.0, 0, 3).is_err());
    save(&temp.0, b"12abc").unwrap();
    assert!(part.read_file(&temp.0, 0, 3).is_err());
    part.read_file(&temp.0, 2, 5).unwrap();
    assert_eq!(part.output, b"abc");
}

#[test]
fn rejects_ranges_from_a_different_archive() {
    for (code, span) in [(200, "2-4/5"), (206, "2-4/6"), (206, "1-3/5")] {
        let response = format!("HTTP/1.1 {code} OK\r\nContent-Range: bytes {span}\r\n\r\nabc")
            .parse::<ureq::Response>()
            .unwrap();
        assert!(validate_range(&response, 2, 4, 5).is_err());
    }
}

#[test]
fn retry_resumes_truncation_and_discards_corrupt_data() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let server = thread::spawn(move || {
        for (start, body) in [(2, "a"), (3, "bx"), (2, "abc")] {
            let mut stream = listener.accept().unwrap().0;
            let headers = BufReader::new(&stream)
                .lines()
                .map(Result::unwrap)
                .take_while(|line| !line.is_empty())
                .collect::<Vec<_>>();
            assert!(headers
                .iter()
                .any(|line| line.eq_ignore_ascii_case(&format!("range: bytes={start}-4"))));
            write!(stream, "HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {start}-4/5\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",5-start).unwrap();
        }
    });
    let client = client();
    let mut part = Part {
        archive: &archive(),
        offset: 2,
        sha: ABC,
        output: &mut [0; 3],
    };
    part.transfer(&client, &[&url, &url, &url]).unwrap();
    server.join().unwrap();
    assert_eq!(part.output, b"abc");
    let stats = client.progress.lock().unwrap();
    assert_eq!((stats.received, stats.retries), (3, 2));
}

#[test]
#[ignore = "local transfer benchmark with a per-connection bandwidth limit"]
fn compare_limited_connections() {
    const BLOCK: usize = 256 * 1024;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let mut source = archive();
    source.size = (BLOCK * WORKERS) as u64;
    let digest = crate::update::sha256_hex(&vec![7; BLOCK]);
    thread::scope(|scope| {
        scope.spawn(|| {
            for _ in 0..WORKERS*2 {
                let mut stream = listener.accept().unwrap().0;
                let size = source.size;
                scope.spawn(move || {
                    let span = BufReader::new(&stream).lines().map(Result::unwrap)
                        .take_while(|line| !line.is_empty())
                        .find_map(|line| line.split_once("bytes=").map(|(_,s)|s.to_owned())).unwrap();
                    write!(stream,"HTTP/1.1 206 Partial Content\r\nContent-Range: bytes {span}/{size}\r\nContent-Length: {BLOCK}\r\nConnection: close\r\n\r\n").unwrap();
                    for _ in 0..16 {
                        thread::sleep(Duration::from_millis(62));
                        stream.write_all(&[7;BLOCK/16]).unwrap();
                    }
                });
            }
        });
        for workers in [1, WORKERS] {
            let client = client();
            client.progress.lock().unwrap().total = source.size as usize;
            let start = Instant::now();
            thread::scope(|pool| {
                for first in 0..workers {
                    let transfer = |index| {
                        let mut part = Part {
                            archive: &source,
                            offset: (index * BLOCK) as u64,
                            sha: &digest,
                            output: &mut vec![0; BLOCK],
                        };
                        part.transfer(&client, &[&url]).unwrap();
                    };
                    pool.spawn(move || (first..WORKERS).step_by(workers).for_each(transfer));
                }
            });
            println!(
                "{workers} connections, {} bytes in {:.3}s",
                source.size,
                start.elapsed().as_secs_f64()
            );
            assert_eq!(
                client.progress.lock().unwrap().received,
                source.size as usize
            );
        }
    });
}
