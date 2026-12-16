//! `shuyi-crew problem`: a run, or its conductor, reports a problem with
//! an item's task or its environment, so a broken credential or a false
//! premise reaches someone before the PR (ticket 3708). A report is
//! information, never approval: a broken credential stays the user's to
//! fix, and a `ticket` problem doesn't widen the ticket's Scope.
//!
//! A blocking problem changes the plan, so it quotes a read id, as every
//! state-changing call does: it holds the item (plan reason `problem`),
//! and its slot stays held until the worker's session has ended (the run
//! is idle, `store::idle`). A `resolved` event clears the hold, and the
//! item resumes in its open start's worktree and branch.

use std::path::Path;
use std::process::ExitCode;

use shuyi_crew::secret;

use crate::refusal;
use crate::run::check_id;
use crate::store::{Event, Kind, Store, WHY_BYTES, Writer, open_starts, start_item};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew problem <item> --kind env|tool|ticket|other --what <text>
            [--ref <ref>] [--blocking --ack R<n>]
                                  report a problem with <item>'s task or
                                  environment (at most 2048 bytes): only its
                                  own run or the conductor (another item's run
                                  is refused, exit 3); --blocking holds the
                                  item until it is resolved; <text> names what
                                  is broken, never a secret value or a file's
                                  contents
  shuyi-crew problem <item> --resolve E<n> --ack R<n> [--why <text>]
                                  resolve it: the hold clears; refused (exit
                                  3) while its --ref question has no answer;
                                  <text> says how, never a secret value or a
                                  file's contents
";

/// The kinds of a problem.
pub const KINDS: [&str; 4] = ["env", "tool", "ticket", "other"];

/// `problem`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// Report one.
    Report {
        item: String,
        class: String,
        what: String,
        reference: Option<String>,
        blocking: bool,
    },
    /// Resolve one.
    Resolve {
        item: String,
        problem: String,
        why: Option<String>,
    },
}

impl Args {
    /// The item.
    pub fn item(&self) -> &str {
        match self {
            Args::Report { item, .. } | Args::Resolve { item, .. } => item,
        }
    }

    /// Refuses a credential in its text (ticket 0028): checked before
    /// the read id's use is journaled, so a refused call writes nothing.
    pub fn no_credential(&self) -> Result<(), String> {
        match self {
            Args::Report { what, .. } => secret::refuse("`--what`", what),
            Args::Resolve { why: Some(why), .. } => secret::refuse("`--why`", why),
            Args::Resolve { why: None, .. } => Ok(()),
        }
    }

    /// Whether it changes the plan, so it quotes a read id.
    #[cfg(test)]
    pub fn gated(&self) -> bool {
        matches!(
            self,
            Args::Report { blocking: true, .. } | Args::Resolve { .. }
        )
    }
}

/// `words` as `problem`'s arguments (its gate's flags taken out): `None`
/// when they are another subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let ["problem", item, flags @ ..] = words else {
        return match words {
            ["problem"] => Some(Err("`problem` takes an item".to_owned())),
            _ => None,
        };
    };
    Some(flags_of(item, flags))
}

fn flags_of(item: &str, mut flags: &[&str]) -> Result<Args, String> {
    check_id(item)?;
    let (mut class, mut what, mut reference, mut blocking, mut resolve, mut why) =
        (None, None, None, false, None, None);
    loop {
        flags = match flags {
            [] => break,
            ["--kind", k, rest @ ..] if KINDS.contains(k) => {
                class = Some((*k).to_owned());
                rest
            }
            ["--kind", k, ..] => {
                return Err(format!("`--kind` takes {}, not `{k}`", KINDS.join(", ")));
            }
            ["--what", w, rest @ ..] => {
                what = Some((*w).to_owned());
                rest
            }
            ["--ref", r, rest @ ..] => {
                reference = Some((*r).to_owned());
                rest
            }
            ["--blocking", rest @ ..] => {
                blocking = true;
                rest
            }
            ["--resolve", e, rest @ ..] if is_event(e) => {
                resolve = Some((*e).to_owned());
                rest
            }
            ["--why", w, rest @ ..] => {
                why = Some((*w).to_owned());
                rest
            }
            [other, ..] => return Err(format!("`problem` doesn't take `{other}`")),
        };
    }
    let item = item.to_owned();
    match (resolve, class, what) {
        (Some(problem), None, None) if reference.is_none() && !blocking => {
            Ok(Args::Resolve { item, problem, why })
        }
        (None, Some(class), Some(what)) if why.is_none() => Ok(Args::Report {
            item,
            class,
            what,
            reference,
            blocking,
        }),
        _ => Err(
            "`problem <item>` takes --kind and --what (and --ref, --blocking), or \
             --resolve E<n> (and --why)"
                .to_owned(),
        ),
    }
}

fn is_event(e: &str) -> bool {
    e.strip_prefix('E').is_some_and(|n| {
        !n.is_empty() && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// A text of at most [`WHY_BYTES`] bytes, or a refusal naming the limit
/// and its size: never cut.
fn within(flag: &str, text: &str) -> Result<(), String> {
    if text.len() > WHY_BYTES {
        return Err(format!(
            "`{flag}` is at most {WHY_BYTES} bytes; this one is {}: say it shorter, nothing \
             is cut",
            text.len()
        ));
    }
    Ok(())
}

/// Runs `problem` in the worktree `root`.
pub fn run(root: &Path, args: Args) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    let writer = Writer::here(root);
    let lock = store.lock()?;
    let events = lock.events()?;
    may_write(&events, args.item(), &writer)?;
    let kind = match args {
        Args::Report {
            item,
            class,
            what,
            reference,
            blocking,
        } => {
            within("--what", &what)?;
            Kind::Problem {
                item,
                class,
                what,
                reference,
                blocking,
            }
        }
        Args::Resolve { item, problem, why } => {
            if let Some(why) = &why {
                within("--why", why)?;
            }
            let Some(open) = open_problems(&events)
                .into_iter()
                .find(|p| p.id == problem && problem_item(p) == Some(item.as_str()))
            else {
                return Err(format!(
                    "no open problem {problem} of `{item}`: `shuyi-crew status` lists the open ones"
                ));
            };
            if let Kind::Problem {
                reference: Some(r), ..
            } = &open.kind
                && r.starts_with("Q-")
            {
                return Err(refusal::text(&format!(
                    "{problem} is about question {r}, which has no recorded answer.\n\
                     Answer {r} first (3712's `ask`): {problem} is resolved once it is."
                )));
            }
            Kind::Resolved { item, problem, why }
        }
    };
    let event = lock.append(kind, &writer)?;
    println!("{}", event.id);
    Ok(ExitCode::SUCCESS)
}

/// Whether `writer` may write a problem of `item`: the item's own run (an
/// open start of it on the writer's branch, a sub-agent's too), or the
/// conductor (a branch with no open start). Another item's run may not.
fn may_write(events: &[Event], item: &str, writer: &Writer) -> Result<(), String> {
    let branch =
        writer.on_branch_or("HEAD is detached here: a problem is written from a branch")?;
    let open = open_starts(events);
    let mine: Vec<&&Event> = open
        .iter()
        .filter(|s| s.branch.as_deref() == Some(branch))
        .collect();
    match mine.first() {
        None => Ok(()),
        Some(_)
            if mine
                .iter()
                .any(|s| start_item(s).map(String::as_str) == Some(item)) =>
        {
            Ok(())
        }
        Some(s) => Err(refusal::text(&format!(
            "branch `{branch}` runs `{}`: a problem of `{item}` is written by its own run or the \
             conductor.\n\
             Report it from `{item}`'s own run, or tell the conductor.",
            start_item(s).map_or("", String::as_str)
        ))),
    }
}

/// The item a `problem` event is about.
fn problem_item(event: &Event) -> Option<&str> {
    match &event.kind {
        Kind::Problem { item, .. } => Some(item),
        _ => None,
    }
}

/// The problems no `resolved` event names, in order.
pub fn open_problems(events: &[Event]) -> Vec<&Event> {
    let resolved: std::collections::BTreeSet<&str> = events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Resolved { problem, .. } => Some(problem.as_str()),
            _ => None,
        })
        .collect();
    events
        .iter()
        .filter(|e| matches!(e.kind, Kind::Problem { .. }) && !resolved.contains(e.id.as_str()))
        .collect()
}

/// The open blocking problems, each with its item.
pub fn holds(events: &[Event]) -> Vec<(String, String)> {
    open_problems(events)
        .into_iter()
        .filter_map(|e| match &e.kind {
            Kind::Problem {
                item,
                blocking: true,
                ..
            } => Some((e.id.clone(), item.clone())),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(s: &str) -> Vec<&str> {
        s.split(' ').collect()
    }

    #[test]
    fn a_report_and_a_resolve_parse_and_a_mix_is_refused() {
        let a = parse(&words("problem 0001 --kind env --what x --blocking"));
        assert!(matches!(a, Some(Ok(Args::Report { blocking: true, .. }))));
        assert!(a.is_some_and(|a| a.is_ok_and(|a| a.gated())));
        let r = parse(&words("problem 0001 --resolve E12 --why done"));
        assert!(matches!(r, Some(Ok(Args::Resolve { .. }))));
        for bad in [
            "problem 0001 --kind moon --what x",
            "problem 0001 --kind env",
            "problem 0001 --resolve E12 --kind env --what x",
            "problem 0001 --resolve 12",
            "problem 0001 --kind env --what x --why y",
        ] {
            assert!(matches!(parse(&words(bad)), Some(Err(_))), "{bad}");
        }
        assert!(parse(&words("plan")).is_none());
        let small = parse(&words("problem 0001 --kind env --what x"));
        assert!(small.is_some_and(|a| a.is_ok_and(|a| !a.gated())));
    }

    #[test]
    fn a_text_over_the_limit_is_refused_naming_it_and_its_size() {
        let err = within("--what", &"x".repeat(2049))
            .err()
            .unwrap_or_default();
        assert!(err.contains("2048") && err.contains("2049"), "{err}");
        assert!(within("--what", &"x".repeat(2048)).is_ok());
    }
}
