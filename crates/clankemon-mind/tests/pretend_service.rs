//! What happens with good and bad answers, with a pretend service on this computer.

use std::{
    io::{Read as _, Write as _},
    net::TcpListener,
    sync::{Arc, Mutex},
    time::Duration,
};

use clankemon_core::Category;
use clankemon_mind::{Compatible, Key, OpenRouter, Problem, Service, Turn, is_delicate, sort, test};

type Asked = Arc<Mutex<Vec<String>>>;

const HANGS_UP: u16 = 0;

/// Gives these answers, one after the other, and writes down what it was asked.
fn serve(answers: Vec<(u16, String)>) -> (String, Asked) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/v1", listener.local_addr().unwrap());
    let asked = Asked::default();
    let seen = asked.clone();
    std::thread::spawn(move || {
        for (status, answer) in answers {
            let mut stream = listener.accept().unwrap().0;
            let (mut bytes, mut part) = (Vec::new(), [0; 4096]);
            loop {
                let n = stream.read(&mut part).unwrap();
                bytes.extend_from_slice(&part[..n]);
                let text = String::from_utf8_lossy(&bytes);
                let Some((head, body)) = text.split_once("\r\n\r\n") else { continue };
                let head = head.to_lowercase();
                let length = head.split("content-length: ").nth(1).and_then(|l| l.lines().next());
                let length: Option<usize> = length.and_then(|l| l.trim().parse().ok());
                if n == 0 || length.is_some_and(|l| body.len() >= l) || body.ends_with("0\r\n\r\n") {
                    break;
                }
            }
            seen.lock().unwrap().push(String::from_utf8_lossy(&bytes).into_owned());
            if status == HANGS_UP {
                continue;
            }
            let wait = if answer.contains("slow down") { "Retry-After: 120\r\n" } else { "" };
            let head =
                format!("HTTP/1.1 {status} X\r\n{wait}Content-Type: application/json\r\nConnection: close");
            write!(stream, "{head}\r\nContent-Length: {}\r\n\r\n{answer}", answer.len()).unwrap();
        }
    });
    (url, asked)
}

fn open_router(answers: Vec<(u16, String)>) -> (Service, Asked) {
    let (url, asked) = serve(answers);
    (Service::OpenRouter(OpenRouter { key: Key::new("secret-key-1"), url, ..Default::default() }), asked)
}

fn at_home(answers: Vec<(u16, String)>) -> (Service, Asked) {
    let (url, asked) = serve(answers);
    (Service::Compatible(Compatible { key: None, url, model: "small".into() }), asked)
}

fn decided(done: f64, work: &str) -> (u16, String) {
    let answers = format!(
        r#"{{"done":{{"noul":{done}}},"work":{{"choice":"{work}"}},"people":{{"noul":{done}}},"company":{{"noul":0}},"security":{{"noul":0}},"delicate":{{"noul":0}},"works":{{"noul":1}}}}"#
    );
    (200, format!(r#"{{"answers":{answers},"usage":{{"cost":0.01}}}}"#))
}

fn text(text: &str) -> (u16, String) {
    let text = text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n");
    (200, format!(r#"{{"choices":[{{"message":{{"content":"{text}"}}}}],"usage":{{"cost":0.02}}}}"#))
}

fn error(status: u16, message: &str) -> (u16, String) {
    (status, format!(r#"{{"error":{{"message":"{message}"}}}}"#))
}

fn categories() -> Vec<Category> {
    let one = |id: &str, name: &str| Category {
        id: id.into(),
        name: name.into(),
        group: "g".into(),
        meaning: "m".into(),
    };
    vec![one("bugs", "Bugs"), one("code-review", "Code review")]
}

fn turn() -> Turn {
    let mut turn = Turn::default();
    turn.user = vec!["fix the login, my password: hunter22".into()];
    turn.answer = "Fixed it for jo.doe@example.com.".into();
    turn
}

/// The complete request, without spaces.
fn seen(asked: &Asked, at: usize) -> String {
    asked.lock().unwrap()[at].replace(' ', "")
}

#[test]
fn a_turn_gets_its_category_from_a_model_that_decides() {
    let (service, asked) =
        open_router(vec![decided(0.9, "Code review"), decided(0.2, "Bugs"), decided(0.9, "Cooking")]);
    let sorted = sort(&service, &turn(), &categories()).unwrap();
    assert_eq!((sorted.category.as_deref(), sorted.nothing_done), (Some("code-review"), false));
    assert_eq!(sorted.dollars, 0.01);
    let small_talk = sort(&service, &turn(), &categories()).unwrap();
    assert_eq!((small_talk.category, small_talk.nothing_done), (None, true));
    let unknown = sort(&service, &turn(), &categories()).unwrap();
    assert_eq!((unknown.category, unknown.nothing_done), (None, false), "done, but we don't know what");
    let request = seen(&asked, 0);
    assert!(request.starts_with("POST/v1/decisions") && request.contains("Bearersecret-key-1"), "{request}");
    assert!(request.contains(r#""zdr":true"#), "{request}");
    assert!(
        !request.contains("hunter22") && !request.contains("jo.doe"),
        "secrets never leave this computer"
    );
}

#[test]
fn a_turn_gets_its_category_from_a_model_on_your_own_computer() {
    let answers =
        ["```json\n{\"done\": true, \"work\": \"Code review\"}\n```", "{\"done\": false, \"work\": 1}"];
    let (service, asked) = at_home(vec![text(answers[0]), text(answers[1]), text("I like turtles.")]);
    let sorted = sort(&service, &turn(), &categories()).unwrap();
    assert_eq!((sorted.category.as_deref(), sorted.nothing_done), (Some("code-review"), false));
    assert!(sort(&service, &turn(), &categories()).unwrap().nothing_done);
    assert_eq!(sort(&service, &turn(), &categories()), Err(Problem::BadAnswer));
    let request = seen(&asked, 0);
    assert!(
        request.starts_with("POST/v1/chat/completions") && !request.contains("uthorization"),
        "{request}"
    );
    assert!(request.contains("2.Codereview:m") && !request.contains("hunter22"), "{request}");
}

#[test]
fn a_model_that_refuses_the_extra_settings_is_asked_without_them() {
    let refuses = error(400, "Unsupported parameter: max_tokens");
    let (service, asked) = at_home(vec![refuses, text("{\"done\": true, \"work\": 1}")]);
    assert_eq!(sort(&service, &turn(), &categories()).unwrap().category.as_deref(), Some("bugs"));
    assert!(seen(&asked, 0).contains("max_tokens") && !seen(&asked, 1).contains("max_tokens"));
}

#[test]
fn a_connection_that_breaks_once_is_tried_again() {
    let (service, asked) = open_router(vec![(HANGS_UP, String::new()), decided(0.9, "Bugs")]);
    assert_eq!(sort(&service, &turn(), &categories()).unwrap().category.as_deref(), Some("bugs"));
    assert_eq!(asked.lock().unwrap().len(), 2);
}

#[test]
fn a_service_with_a_fault_is_not_asked_again_right_away() {
    let (service, asked) = open_router(vec![error(500, "oops"), text("Fine.")]);
    let problem = sort(&service, &turn(), &categories()).unwrap_err();
    assert_eq!((problem, asked.lock().unwrap().len()), (Problem::Other("oops".into()), 1));
}

#[test]
fn a_service_says_how_long_it_wants_to_be_left_alone() {
    let answers = [(429, "slow down"), (429, "x"), (503, "slow down"), (503, "x")].map(|(s, m)| error(s, m));
    let (service, asked) = open_router(answers.into());
    let ask = || sort(&service, &turn(), &categories()).unwrap_err();
    let two_minutes = Problem::TooMany(Some(Duration::from_secs(120)));
    assert_eq!([ask(), ask(), ask()], [two_minutes.clone(), Problem::TooMany(None), two_minutes]);
    assert_eq!(ask(), Problem::Other("x".into()));
    assert_eq!(asked.lock().unwrap().len(), 4, "it isn't asked again right away");
}

#[test]
fn it_says_if_a_turn_was_delicate() {
    let (service, asked) = open_router(vec![decided(0.9, "x"), decided(0.1, "x"), error(402, "x")]);
    assert_eq!(is_delicate(&service, &turn()), Ok((true, 0.01)));
    assert_eq!(is_delicate(&service, &turn()), Ok((false, 0.01)));
    assert_eq!(is_delicate(&service, &turn()), Err(Problem::NoMoney));
    assert!(!seen(&asked, 0).contains("hunter22"));
    let answers = [
        "{\"people\": false, \"company\": false, \"security\": false, \"delicate\": false}",
        "{\"people\": false, \"company\": false, \"security\": true}",
        "{\"people\": false}",
    ];
    let (service, _) = at_home(answers.map(text).into());
    assert_eq!(is_delicate(&service, &turn()), Ok((false, 0.02)));
    assert_eq!(is_delicate(&service, &turn()), Ok((true, 0.02)), "one yes is enough");
    assert_eq!(is_delicate(&service, &turn()), Err(Problem::BadAnswer), "nobody knows, so it isn't a no");
}

#[test]
fn a_model_that_is_not_sure_counts_as_delicate() {
    let (service, _) = open_router(vec![decided(0.35, "x"), decided(0.25, "x")]);
    assert!(is_delicate(&service, &turn()).unwrap().0);
    assert!(!is_delicate(&service, &turn()).unwrap().0);
}

#[test]
fn a_model_that_only_decides_is_never_asked_to_write() {
    for model in ["cloudflare/clef-flash", "typesafe/jev-1.16"] {
        let (url, asked) = serve(vec![error(404, "No endpoints found matching your data policy")]);
        let open = OpenRouter { key: Key::new("k"), url, decides: model.into(), ..Default::default() };
        let problem = sort(&Service::OpenRouter(open), &turn(), &categories()).unwrap_err();
        assert_eq!((problem, asked.lock().unwrap().len()), (Problem::NoSuchModel(model.into()), 1));
    }
}

#[test]
fn the_test_for_the_setup_says_what_is_wrong() {
    let after = |answer| test(&open_router(vec![answer]).0);
    assert_eq!(after(decided(1.0, "x")), Ok(()));
    assert_eq!(after(error(401, "No auth")), Err(Problem::WrongKey));
    assert_eq!(after(error(402, "No credits")), Err(Problem::NoMoney));
    assert_eq!(
        after(error(400, "x is not a valid model ID")),
        Err(Problem::NoSuchModel("cloudflare/clef-flash".into()))
    );
    assert_eq!(after((200, "<html>".into())), Err(Problem::WrongAddress));
    assert_eq!(test(&at_home(vec![text("Yes.")]).0), Ok(()));

    let nobody = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().to_string();
    let home = Compatible { url: nobody, model: "small".into(), ..Default::default() };
    let problem = test(&Service::Compatible(home)).unwrap_err();
    assert_eq!(problem, Problem::NoConnection);
    assert!(problem.to_string().contains("no connection") && problem.may_pass());
    assert_eq!(test(&Service::OpenRouter(OpenRouter::default())), Err(Problem::NoKey));
}

#[test]
fn a_model_that_only_writes_can_decide_too() {
    let refuses = error(404, "No endpoints found for my/writer");
    let (url, asked) = serve(vec![refuses, text("{\"done\": true, \"work\": 1}")]);
    let open = OpenRouter { key: Key::new("k"), url, decides: "my/writer".into(), ..Default::default() };
    let sorted = sort(&Service::OpenRouter(open), &turn(), &categories()).unwrap();
    assert_eq!(sorted.category.as_deref(), Some("bugs"));
    assert!(seen(&asked, 1).contains("my/writer") && seen(&asked, 1).contains("chat/completions"));
}
