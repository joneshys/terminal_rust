//! Lector VT y sesión real de Git Bash (🧪 Quinn).

use std::time::{Duration, Instant};

use terminal::shell::{Decoder, Event, Shell, parse_mark};

#[test]
fn mark_is_parsed_and_literal_format_is_ignored() {
    assert_eq!(parse_mark("hola@@T:2:/c/x@@"), Some(("hola", 2, "/c/x")));
    assert_eq!(parse_mark("printf \"@@T:%s:%s@@\\n\""), None);
}

#[test]
fn decoder_yields_ready_then_command_output() {
    let mut d = Decoder::default();
    let ready = d.feed(b"basura\r\n@@T:0:/a@@\r\n");
    assert_eq!(
        ready,
        [Event::Ready {
            cwd: "/a".to_owned()
        }]
    );
    let events = d.feed(b"uno\r\ndos\r\n@@T:1:/b@@\r\n");
    assert!(events.contains(&Event::Done {
        output: vec!["uno".to_owned(), "dos".to_owned()],
        code: 1,
        cwd: "/b".to_owned(),
    }));
}

#[test]
fn decoder_survives_scrolling_past_the_screen() {
    let mut d = Decoder::default();
    d.feed(b"@@T:0:/a@@\r\n");
    let mut text: String = (0..200).map(|i| format!("l{i}\r\n")).collect();
    text.push_str("@@T:0:/a@@\r\n");
    let events = d.feed(text.as_bytes());
    let Some(Event::Done { output, .. }) = events.iter().find(|e| matches!(e, Event::Done { .. }))
    else {
        panic!("sin Done: {events:?}");
    };
    assert_eq!(output.len(), 200);
    assert_eq!(output[199], "l199");
}

#[test]
fn reader_work_is_proportional_to_new_lines() {
    let mut d = Decoder::default();
    d.feed(b"@@T:0:/a@@\r\n");
    for i in 0..2000 {
        d.feed(format!("l{i}\r\n").as_bytes());
    }
    let done = d.feed(b"@@T:0:/a@@\r\n");
    let converted = d.screen.converted();
    assert!(converted <= 6000, "convertidas: {converted}");
    let Some(Event::Done { output, .. }) = done.iter().find(|e| matches!(e, Event::Done { .. }))
    else {
        panic!("sin Done: {done:?}");
    };
    assert_eq!(output.len(), 2000);
    assert_eq!(output[1999], "l1999");
}

fn wait(shell: &Shell, want: fn(&Event) -> bool) -> Event {
    let end = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while let Some(left) = end.checked_duration_since(Instant::now()) {
        if let Ok(event) = shell.events.recv_timeout(left) {
            if want(&event) {
                return event;
            }
            seen.push(event);
        }
    }
    panic!("tiempo agotado; eventos: {seen:?}");
}

fn done(shell: &Shell) -> (Vec<String>, i32, String) {
    match wait(shell, |e| matches!(e, Event::Done { .. })) {
        Event::Done { output, code, cwd } => (output, code, cwd),
        _ => unreachable!(),
    }
}

#[test]
fn real_shell_runs_commands_keeps_cwd_and_interrupts() {
    let shell = Shell::spawn(|| {}).expect("shell");
    wait(&shell, |e| matches!(e, Event::Ready { .. }));

    shell.send_line("echo hola");
    let (out, code, _) = done(&shell);
    assert_eq!((out, code), (vec!["hola".to_owned()], 0));

    shell.send_line("cd /tmp");
    done(&shell);
    shell.send_line("pwd");
    let (out, _, cwd) = done(&shell);
    assert_eq!(out, ["/tmp"]);
    assert_eq!(cwd, "/tmp");

    shell.send_line("false");
    assert_eq!(done(&shell).1, 1);

    shell.send_line("seq 1 100");
    let (out, _, _) = done(&shell);
    assert_eq!(out.len(), 100, "{out:?}");

    shell.send_line("sleep 30");
    std::thread::sleep(Duration::from_millis(800));
    let started = Instant::now();
    shell.interrupt();
    done(&shell);
    assert!(started.elapsed() < Duration::from_secs(10));
    shell.send_line("echo sigue");
    assert_eq!(done(&shell).0, ["sigue"]);
}

/// Reconstruye el bloque solo con los envíos parciales, como hace la vista.
fn replay(d: &mut Decoder, out: &mut Vec<String>, bytes: &[u8]) {
    for event in d.feed(bytes) {
        if let Event::Output { from, lines } = event {
            out.truncate(from);
            out.resize(from, String::new());
            out.extend(lines);
        }
    }
}

#[test]
fn partial_events_rebuild_the_output_after_rewrites() {
    let mut d = Decoder::default();
    d.feed(b"@@T:0:/a@@\r\n");
    let mut out = Vec::new();
    replay(&mut d, &mut out, b"uno\r\n\r\ntres\r\n");
    assert_eq!(out, ["uno", "", "tres"]);
    replay(&mut d, &mut out, b"10%");
    replay(&mut d, &mut out, b"\r99%");
    assert_eq!(out, ["uno", "", "tres", "99%"]);
    // La fila 1 de la pantalla es la marca; la salida empieza en la fila 2.
    replay(&mut d, &mut out, b"\x1b[2;1H\x1b[2Kcero");
    assert_eq!(out, ["cero", "", "tres", "99%"]);
    replay(&mut d, &mut out, b"\x1b[4;1H\x1b[0J");
    assert_eq!(out, ["cero"]);
}

#[test]
fn partial_events_stay_aligned_past_the_scrollback() {
    let mut d = Decoder::default();
    d.feed(b"@@T:0:/a@@\r\n");
    let mut out = Vec::new();
    for i in 0..6000 {
        replay(&mut d, &mut out, format!("l{i}\r\n").as_bytes());
    }
    assert_eq!(out.len(), 6000);
    assert!(out.iter().enumerate().all(|(i, l)| *l == format!("l{i}")));
}
