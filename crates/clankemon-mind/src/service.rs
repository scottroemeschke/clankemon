//! The connection to an AI model: OpenRouter, or any address that works like OpenAI's API.

use std::{fmt, sync::LazyLock, time::Duration};

use clankemon_events::{log, secrets};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::question::{self, Answer, Question};

/// For OpenRouter. Its models usually answer within a second.
const PATIENCE: Duration = Duration::from_secs(15);
/// A model on your own computer may have to be loaded first.
const PATIENCE_AT_HOME: Duration = Duration::from_secs(90);

static AGENT: LazyLock<ureq::Agent> = LazyLock::new(|| {
    ureq::Agent::config_builder().http_status_as_error(false).user_agent("clankemon").build().into()
});

/// Cheap, and good enough for one sentence.
const WRITES: &str = "deepseek/deepseek-v4.1-flash-1214";

/// A key for a service. It's never printed, also not by accident.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(String);

impl Key {
    /// Nothing, when it can't be a key.
    pub fn new(text: &str) -> Option<Self> {
        let text = text.trim();
        let is_one = !text.is_empty() && text.chars().all(|c| c.is_ascii_graphic() && !"\"'".contains(c));
        is_one.then(|| Self(text.into()))
    }

    /// Only for the request itself, and for saving it.
    pub(crate) fn reveal(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("Key(hidden)")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Service {
    OpenRouter(OpenRouter),
    Compatible(Compatible),
}

/// A model that decides, such as Clef Flash or Jev.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct OpenRouter {
    #[serde(skip)]
    pub key: Option<Key>,
    pub url: String,
    pub decides: String,
    /// The model for the sentences in the diary. The other one can't write.
    pub writes: String,
    /// Only uses services that don't keep what we send.
    pub only_without_storage: bool,
}

impl Default for OpenRouter {
    fn default() -> Self {
        Self {
            key: None,
            url: "https://openrouter.ai/api/v1".into(),
            decides: "cloudflare/clef-flash".into(),
            writes: WRITES.into(),
            only_without_storage: true,
        }
    }
}

/// One model for everything, for example from Ollama or LM Studio on your own computer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Compatible {
    #[serde(skip)]
    pub key: Option<Key>,
    /// Such as `http://localhost:11434/v1`.
    pub url: String,
    pub model: String,
}

impl Compatible {
    pub fn is_complete(&self) -> bool {
        !self.url.trim().is_empty() && !self.model.trim().is_empty()
    }
}

/// Why it didn't work. As text, it's a sentence for the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    NoConnection,
    TooSlow,
    NoKey,
    WrongKey,
    NoMoney,
    NoSuchModel(String),
    /// Something answers there, but it isn't an AI service.
    WrongAddress,
    /// How long it wants to be left alone, if it said that.
    TooMany(Option<Duration>),
    /// It answered, but we can't use it.
    BadAnswer,
    /// It doesn't like something in the request.
    NotAccepted(String),
    Other(String),
}

impl Problem {
    /// For the log. The name of a model and what a service says can have your words in them, so they aren't in it.
    pub fn plain(&self) -> &'static str {
        match self {
            Self::NoConnection => "there's no connection",
            Self::TooSlow => "it took too long",
            Self::NoKey => "there's no key",
            Self::WrongKey => "the key is wrong",
            Self::NoMoney => "there's no money left",
            Self::NoSuchModel(_) => "there's no such model",
            Self::WrongAddress => "there's no AI service at the address",
            Self::TooMany(_) => "it's too busy, or a limit is reached",
            Self::BadAnswer => "the answer can't be used",
            Self::NotAccepted(_) => "it doesn't accept the request",
            Self::Other(_) => "it has a problem of its own",
        }
    }

    /// Whether the same call may work later, without changing any settings.
    pub fn may_pass(&self) -> bool {
        matches!(
            self,
            Self::NoConnection | Self::TooSlow | Self::TooMany(_) | Self::BadAnswer | Self::Other(_)
        )
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Self::NoConnection => {
                f.write_str("There's no connection. Is the address right, and is it running?")
            }
            Self::TooSlow => f.write_str("It took too long to answer."),
            Self::NoKey => f.write_str("There's no key yet."),
            Self::WrongKey => f.write_str("The key doesn't work."),
            Self::NoMoney => f.write_str("There's no money left for this key."),
            Self::NoSuchModel(model) => write!(f, "The model \"{model}\" isn't available there."),
            Self::WrongAddress => f.write_str("There's no AI service at this address."),
            Self::TooMany(_) => f.write_str("It's too busy right now, or you've reached a limit."),
            Self::BadAnswer => f.write_str("The model gave an answer that we can't use."),
            Self::NotAccepted(text) => write!(f, "The service didn't accept the request: {text}"),
            Self::Other(text) => write!(f, "It didn't work: {text}"),
        }
    }
}

impl std::error::Error for Problem {}

/// One cheap call, for the setup. It finds out whether your key, your money and the model are fine.
pub fn test(service: &Service) -> Result<(), Problem> {
    let question = Question::yes_no("works", "Is this a test?", "Yes, it is.", "No, it isn't.");
    match service {
        Service::OpenRouter(_) => _ = service.decide("This is a test.".into(), &[question])?,
        Service::Compatible(_) => {
            _ = service.chat(service.decides(), "Answer with one word.", "Say yes.", 0.0, 16)?
        }
    }
    Ok(())
}

impl Service {
    /// Asks about some data. The answers are in the order of the questions, and one can be missing. The
    /// second part is the cost in dollars.
    pub(crate) fn decide(
        &self,
        state: String,
        questions: &[Question],
    ) -> Result<(Vec<Option<Answer>>, f64), Problem> {
        match self {
            Self::OpenRouter(open) => match self.ask_to_decide(&state, questions) {
                // You chose a model that writes. It can decide too, it only has to be asked differently.
                Err(Problem::NoSuchModel(_) | Problem::NotAccepted(_) | Problem::WrongAddress)
                    if !only_decides(&open.decides) =>
                {
                    self.decide_by_writing(&state, questions)
                }
                answer => {
                    let (answers, cost) = answer?;
                    Ok((questions.iter().map(|q| q.read_decided(&answers)).collect(), cost))
                }
            },
            Self::Compatible(_) => self.decide_by_writing(&state, questions),
        }
    }

    /// Gives back the answers as the model gave them.
    pub(crate) fn ask_to_decide(&self, state: &str, questions: &[Question]) -> Result<(Value, f64), Problem> {
        let Self::OpenRouter(open) = self else { return Err(Problem::BadAnswer) };
        let body = json!({
            "model": open.decides,
            "provider": { "zdr": open.only_without_storage },
            "state": state,
            "questions": question::for_deciding(questions),
        });
        let (mut answer, cost) = self.post("decisions", &open.decides, &body)?;
        match answer["answers"].take() {
            answers if answers.is_object() => Ok((answers, cost)),
            _ => Err(Problem::BadAnswer),
        }
    }

    fn decide_by_writing(
        &self,
        state: &str,
        questions: &[Question],
    ) -> Result<(Vec<Option<Answer>>, f64), Problem> {
        let model = self.decides();
        let (text, cost) = self.chat(model, &question::for_chat(questions), state, 0.0, 80)?;
        Ok((questions.iter().map(|q| q.read_chat(&text, questions.len() == 1)).collect(), cost))
    }

    fn decides(&self) -> &str {
        match self {
            Self::OpenRouter(open) => &open.decides,
            Self::Compatible(own) => &own.model,
        }
    }

    /// Has a text written by the model for that. Gives back the text and the cost in dollars.
    pub(crate) fn write(
        &self,
        system: &str,
        user: &str,
        temperature: f64,
        most: u32,
    ) -> Result<(String, f64), Problem> {
        let model = match self {
            Self::OpenRouter(open) => &open.writes,
            Self::Compatible(own) => &own.model,
        };
        self.chat(model, system, user, temperature, most)
    }

    fn chat(
        &self,
        model: &str,
        system: &str,
        user: &str,
        temperature: f64,
        most: u32,
    ) -> Result<(String, f64), Problem> {
        let messages = json!([{ "role": "system", "content": system }, { "role": "user", "content": user }]);
        let (plain, more) = match self {
            Self::OpenRouter(open) => (
                json!({ "provider": { "zdr": open.only_without_storage } }),
                json!({ "reasoning": { "enabled": false }, "max_tokens": most }),
            ),
            // Some models think anyway, and need room for that.
            Self::Compatible(_) => {
                (json!({}), json!({ "reasoning_effort": "none", "max_tokens": 2_000 + most }))
            }
        };
        let plain = merge(json!({ "model": model, "messages": messages }), plain);
        let full = merge(merge(plain.clone(), more), json!({ "temperature": temperature }));
        let answer = match self.post("chat/completions", model, &full) {
            // Not every model accepts these settings. Then it gets only what it needs.
            Err(Problem::NotAccepted(_)) => self.post("chat/completions", model, &plain),
            answer => answer,
        };
        let (answer, cost) = answer?;
        let text = answer["choices"][0]["message"]["content"].as_str().ok_or(Problem::BadAnswer)?;
        Ok((crate::answer::without_thoughts(text).into(), cost))
    }

    fn post(&self, path: &str, model: &str, body: &Value) -> Result<(Value, f64), Problem> {
        // Now and then, a connection breaks for no reason. The next one works.
        match self.post_once(path, model, body) {
            Err(Problem::NoConnection) => self.post_once(path, model, body),
            answer => answer,
        }
    }

    fn post_once(&self, path: &str, model: &str, body: &Value) -> Result<(Value, f64), Problem> {
        let (url, key, patience) = match self {
            Self::OpenRouter(open) if open.key.is_none() => return Err(Problem::NoKey),
            Self::OpenRouter(open) => (open.url.clone(), &open.key, PATIENCE),
            Self::Compatible(own) => (address(&own.url), &own.key, PATIENCE_AT_HOME),
        };
        let mut request = AGENT.post(format!("{url}/{path}")).config().timeout_global(Some(patience)).build();
        if let Some(key) = key {
            request = request.header("Authorization", format!("Bearer {}", key.reveal()));
        }
        let sent = request.send_json(body).and_then(|mut answer| {
            let wait = answer.headers().get("retry-after").and_then(|wait| wait.to_str().ok());
            // It can also be a date, but nobody sends that.
            let wait = wait.and_then(|wait| wait.trim().parse().ok()).map(Duration::from_secs);
            Ok((answer.status().as_u16(), wait, answer.body_mut().read_to_string()?))
        });
        let (status, wait, text) = sent.map_err(no_answer)?;
        let answer: Value = serde_json::from_str(&text).unwrap_or_default();
        let read = read(status, answer, model, key.as_ref()).map_err(|problem| match problem {
            // It may also say this about a fault of its own.
            Problem::TooMany(_) => Problem::TooMany(wait),
            Problem::Other(_) if status == 503 && wait.is_some() => Problem::TooMany(wait),
            other => other,
        });
        match &read {
            Ok(_) => log::debug("ai", format_args!("it answered, {} bytes", text.len())),
            Err(problem) => log::warn("ai", format_args!("it said {status}: {}", problem.plain())),
        }
        read
    }
}

fn no_answer(error: ureq::Error) -> Problem {
    // The complete text could have the address in it.
    let exactly = match &error {
        ureq::Error::Io(error) => log::of_system(error),
        ureq::Error::Timeout(when) => format!("too slow, {when:?}"),
        ureq::Error::HostNotFound => "nobody knows this address".into(),
        ureq::Error::ConnectionFailed => "the connection failed".into(),
        ureq::Error::BadUri(_) => "this isn't an address".into(),
        ureq::Error::Tls(text) => format!("TLS, {text}"),
        ureq::Error::InvalidProxyUrl => "the address of the proxy is wrong".into(),
        ureq::Error::Protocol(_) | ureq::Error::Http(_) => "it doesn't speak HTTP".into(),
        ureq::Error::TooManyRedirects | ureq::Error::RedirectFailed => "it sends us somewhere else".into(),
        // An encrypted connection has many reasons. Their names are fixed, and what's in them isn't.
        other => {
            format!("{other:?}").chars().take_while(|c| c.is_alphanumeric() || "()".contains(*c)).collect()
        }
    };
    log::warn("ai", format_args!("no answer: {exactly}"));
    match error {
        ureq::Error::Timeout(_) => Problem::TooSlow,
        ureq::Error::BadUri(_) => Problem::WrongAddress,
        _ => Problem::NoConnection,
    }
}

/// These can't write, so there's no sense in asking them in the other way.
fn only_decides(model: &str) -> bool {
    ["cloudflare/clef", "typesafe/jev"].iter().any(|start| model.starts_with(start))
}

/// Something public from OpenRouter, without your key.
pub(crate) fn look_up(open: &OpenRouter, path: &str) -> Result<Value, Problem> {
    let request = AGENT.get(format!("{}/{path}", open.url)).config().timeout_global(Some(PATIENCE)).build();
    let text = request.call().and_then(|mut answer| answer.body_mut().read_to_string());
    let text = text.map_err(no_answer)?;
    serde_json::from_str(&text).map_err(|_| Problem::BadAnswer)
}

/// Finds out what an answer means. Services don't agree on how they report a problem.
fn read(status: u16, answer: Value, model: &str, key: Option<&Key>) -> Result<(Value, f64), Problem> {
    let error = &answer["error"];
    if status == 200 && error.is_null() {
        if !answer.is_object() {
            return Err(Problem::WrongAddress);
        }
        let cost = answer["usage"]["cost"].as_f64().unwrap_or(0.0);
        return Ok((answer, cost));
    }
    // OpenRouter can say 200, and have the real number inside.
    let status = match status {
        200 => error["code"].as_u64().map_or(500, |code| code as u16),
        status => status,
    };
    let said = error["message"].as_str().or(error.as_str()).unwrap_or_default();
    let low = said.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| low.contains(w));
    let is_about_model = has(&["model", "endpoints"])
        && has(&["not found", "not a valid", "not exist", "no endpoints", "not available", "no models"]);
    let is_about_money = has(&["quota", "credit", "billing", "key limit"]);
    Err(match status {
        401 => Problem::WrongKey,
        402 => Problem::NoMoney,
        403 | 429 if is_about_money => Problem::NoMoney,
        429 => Problem::TooMany(None),
        400 | 404 if is_about_model => Problem::NoSuchModel(model.into()),
        404 | 405 => Problem::WrongAddress,
        403 if said.is_empty() => Problem::WrongKey,
        _ => {
            let said = key.map_or(said.to_string(), |k| said.replace(k.reveal(), "[removed]"));
            let said: String = secrets::remove(&said).chars().take(200).collect();
            let said = if said.is_empty() { format!("error {status}") } else { said };
            if matches!(status, 400 | 422) { Problem::NotAccepted(said) } else { Problem::Other(said) }
        }
    })
}

/// What people type isn't always complete: `localhost:11434` is fine too.
fn address(typed: &str) -> String {
    let typed = typed.trim().trim_end_matches('/').trim_end_matches("/chat/completions");
    let is_here = ["localhost", "127.", "192.168.", "10.", "[::1]"].iter().any(|h| typed.starts_with(h));
    let whole = match (typed.contains("://"), is_here) {
        (true, _) => typed.to_string(),
        (false, true) => format!("http://{typed}"),
        (false, false) => format!("https://{typed}"),
    };
    let has_path = whole.split_once("://").is_some_and(|(_, rest)| rest.contains('/'));
    if has_path { whole } else { whole + "/v1" }
}

fn merge(mut all: Value, more: Value) -> Value {
    if let (Some(all), Value::Object(more)) = (all.as_object_mut(), more) {
        all.extend(more);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problem(status: u16, message: &str) -> Problem {
        let key = Key::new("very-secret-1");
        read(status, json!({ "error": { "message": message } }), "m", key.as_ref()).unwrap_err()
    }

    #[test]
    fn each_problem_is_recognized_whatever_the_service_calls_it() {
        assert_eq!(problem(401, "Incorrect API key provided"), Problem::WrongKey);
        assert_eq!(problem(402, "Insufficient credits"), Problem::NoMoney);
        assert_eq!(problem(403, "Key limit exceeded (total limit)"), Problem::NoMoney);
        assert_eq!(problem(429, "You exceeded your current quota"), Problem::NoMoney);
        assert_eq!(problem(429, "Slow down"), Problem::TooMany(None));
        let no_model = Problem::NoSuchModel("m".into());
        assert_eq!(problem(400, "x/y is not a valid model ID"), no_model);
        assert_eq!(problem(404, "model \"x\" not found, try pulling it first"), no_model);
        assert_eq!(problem(404, "No endpoints found matching your data policy"), no_model);
        assert_eq!(problem(404, ""), Problem::WrongAddress);
        assert_eq!(read(200, Value::Null, "m", None).unwrap_err(), Problem::WrongAddress);
        let inside = json!({ "error": { "code": 402, "message": "x" } });
        assert_eq!(read(200, inside, "m", None).unwrap_err(), Problem::NoMoney);
        // Ollama sometimes sends only a text.
        let text = json!({ "error": "model 'x' not found" });
        assert_eq!(read(404, text, "m", None).unwrap_err(), no_model);
    }

    #[test]
    fn a_key_is_never_shown() {
        let open = OpenRouter { key: Key::new("very-secret-1"), ..Default::default() };
        let shown = format!("{:?} {}", Service::OpenRouter(open), problem(500, "bad: very-secret-1"));
        assert!(!shown.contains("very-secret"), "{shown}");
    }

    #[test]
    fn an_address_may_be_typed_in_many_ways() {
        for typed in [
            "localhost:11434",
            "http://localhost:11434/",
            "http://localhost:11434/v1",
            " localhost:11434/v1/chat/completions",
        ] {
            assert_eq!(address(typed), "http://localhost:11434/v1");
        }
        assert_eq!(address("api.example.com"), "https://api.example.com/v1");
        assert_eq!(address("https://example.com/openai/v3"), "https://example.com/openai/v3");
    }
}
