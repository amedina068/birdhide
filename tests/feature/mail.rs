use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::sync::OnceLock;
use std::thread::{self, JoinHandle};

use laravel::Application;
use laravel::testing::prelude::*;

/// The commands and the message that the mail server got.
static SERVER: OnceLock<std::sync::Mutex<Option<JoinHandle<String>>>> = OnceLock::new();

/// A mail server for one message.
fn serve(listener: &TcpListener) -> String {
    let (mut stream, _) = listener.accept().expect("a connection");
    let mut lines = BufReader::new(stream.try_clone().expect("a stream")).lines();
    let mut log = String::new();
    let mut in_message = false;
    stream.write_all(b"220 mail.test\r\n").expect("a greeting");
    while let Some(Ok(line)) = lines.next() {
        log.push_str(&line);
        log.push('\n');
        let reply: &[u8] = match line.split(' ').next().unwrap_or_default() {
            "." => {
                in_message = false;
                b"250 OK\r\n"
            }
            _ if in_message => continue,
            "EHLO" => b"250-mail.test\r\n250 AUTH PLAIN\r\n",
            "AUTH" => b"235 OK\r\n",
            "DATA" => {
                in_message = true;
                b"354 Go\r\n"
            }
            "QUIT" => break,
            _ => b"250 OK\r\n",
        };
        stream.write_all(reply).expect("a reply");
        if line == "." {
            break;
        }
    }

    log
}

fn with_smtp() -> Application {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a port");
    let port = listener.local_addr().expect("an address").port();
    SERVER
        .get_or_init(Default::default)
        .lock()
        .expect("the lock")
        .replace(thread::spawn(move || serve(&listener)));

    app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "127.0.0.1"),
            ("MAIL_PORT", port.to_string().as_str()),
            ("MAIL_USERNAME", "plume"),
            ("MAIL_PASSWORD", "correct-horse"),
            ("MAIL_ENCRYPTION", "none"),
            ("MAIL_FROM_ADDRESS", "plume@a.test"),
        ])
        .create()
}

#[laravel::test(app = with_smtp)]
async fn a_test_email_goes_out_through_smtp(app: Application) {
    app.command("mail:test ana@b.test").await.assert_successful();

    let server = SERVER.get().and_then(|server| server.lock().ok()?.take());
    let log = server.expect("a server").join().expect("the log");
    assert!(log.contains("AUTH PLAIN "), "{log}");
    assert!(log.contains("MAIL FROM:<plume@a.test>"), "{log}");
    assert!(log.contains("RCPT TO:<ana@b.test>"), "{log}");
    assert!(log.contains("Subject: Test email from Plume"), "{log}");
}
