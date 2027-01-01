//! A second line of defense: Knot only sends fixed messages, and this
//! strips what could still name a person or grant access from whatever else
//! the SDK attaches.

use sentry::protocol::{Breadcrumb, Context, DebugImage, Event, Log, Stacktrace, Value};

use crate::consts::{SECRET_MIN_LEN, SECRET_PREFIXES, SERVER_NAME, WITHHELD_PANIC};

/// `input` with every word that looks like a path, address or credential
/// replaced.
pub(crate) fn text(input: &str) -> String {
    let mut after_bearer = false;
    let mut output = String::with_capacity(input.len());
    for piece in input.split_inclusive(char::is_whitespace) {
        let word = piece.trim_end();
        let hidden = if after_bearer && !word.is_empty() {
            Some("[secret]")
        }
        else {
            replacement(word)
        };
        after_bearer = word.eq_ignore_ascii_case("bearer");
        output.push_str(hidden.unwrap_or(word));
        output.push_str(&piece[word.len()..]);
    }
    output
}

fn replacement(word: &str) -> Option<&'static str> {
    let bare = word.trim_matches(|c: char| !c.is_alphanumeric() && !"/\\~_".contains(c));
    if word.contains(['/', '\\']) {
        Some("[path]")
    }
    else if word.contains('@') {
        Some("[address]")
    }
    else if SECRET_PREFIXES.iter().any(|prefix| bare.contains(prefix))
              || (bare.len() >= SECRET_MIN_LEN
                  && bare.contains(|c: char| c.is_ascii_digit())
                  && bare.contains(|c: char| c.is_ascii_alphabetic()))
    {
        Some("[secret]")
    }
    else {
        None
    }
}

fn scrub_string(value: &mut String) {
    *value = text(value);
}

fn value(value: &mut Value) {
    match value {
        Value::String(string) => scrub_string(string),
        Value::Array(items) => items.iter_mut().for_each(self::value),
        Value::Object(map) => map.values_mut().for_each(self::value),
        _ => {}
    }
}

/// A path's last component, which names the file without naming its owner.
fn base_name(path: &mut String) {
    if let Some(at) = path.rfind(['/', '\\']) {
        path.drain(..=at);
    }
}

fn stacktrace(trace: &mut Stacktrace) {
    for frame in &mut trace.frames {
        frame.abs_path = None;
        frame.filename.iter_mut().for_each(base_name);
        frame.package.iter_mut().for_each(base_name);
        frame.vars.clear();
    }
}

pub(crate) fn event(mut event: Event<'static>) -> Event<'static> {
    event.server_name = Some(SERVER_NAME.into());
    event.user = None;
    event.request = None;
    event.extra.clear();
    event.message.iter_mut().for_each(scrub_string);
    event.culprit.iter_mut().for_each(scrub_string);
    event.transaction.iter_mut().for_each(scrub_string);
    if let Some(entry) = &mut event.logentry {
        scrub_string(&mut entry.message);
        entry.params.iter_mut().for_each(value);
    }
    for exception in &mut event.exception.values {
        // A panic message quotes whatever it choked on - a slicing panic
        // prints the string itself, which may be terminal output.
        let panicked = exception.ty == "panic"
                       || exception.mechanism
                                   .as_ref()
                                   .is_some_and(|m| m.ty == "panic");
        if panicked {
            exception.value = Some(WITHHELD_PANIC.to_owned());
        }
        else {
            exception.value.iter_mut().for_each(scrub_string);
        }
        exception.stacktrace.iter_mut().for_each(stacktrace);
        exception.raw_stacktrace = None;
    }
    for thread in &mut event.threads.values {
        thread.stacktrace.iter_mut().for_each(stacktrace);
        thread.raw_stacktrace = None;
    }
    event.stacktrace.iter_mut().for_each(stacktrace);
    for context in event.contexts.values_mut() {
        if let Context::Other(map) = context {
            map.values_mut().for_each(value);
        }
    }
    event.tags.values_mut().for_each(scrub_string);
    for crumb in &mut event.breadcrumbs.values {
        *crumb = breadcrumb(std::mem::take(crumb));
    }
    for image in &mut event.debug_meta.to_mut().images {
        match image {
            DebugImage::Apple(image) => base_name(&mut image.name),
            DebugImage::Symbolic(image) => {
                base_name(&mut image.name);
                image.debug_file.iter_mut().for_each(base_name);
            }
            _ => {}
        }
    }
    event
}

pub(crate) fn breadcrumb(mut crumb: Breadcrumb) -> Breadcrumb {
    crumb.message.iter_mut().for_each(scrub_string);
    crumb.data.values_mut().for_each(value);
    crumb
}

pub(crate) fn log(mut log: Log) -> Log {
    scrub_string(&mut log.body);
    log.attributes
       .values_mut()
       .for_each(|attribute| value(&mut attribute.0));
    log
}
