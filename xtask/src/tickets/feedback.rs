//! The feedback on a pull request outside its review threads that nobody
//! answered yet: what a person wrote in its conversation or in a review's
//! body, and a review that asks for changes. `pr-ready` ([`super::ready`],
//! ticket 0132) answers no `ready` with any of it open
//! (`docs/shuyi-crew-ron.md`, *This repository's own profile*).
//!
//! The agents post from Nick's own account, and GitHub gives nothing that
//! tells the two apart. So an agent ends what it writes with [`MARK`], and
//! whatever lacks it is a person's: a forgotten mark holds a merge, and
//! never lets one through.

use serde::Deserialize;

use super::ready::{Comment, Review};

/// The last line of every comment an agent writes. GitHub doesn't show it,
/// and its *Quote reply* doesn't copy it.
pub const MARK: &str = "<!-- shuyi-crew: agent -->";

/// The words an answer has beside its link, so that a link alone is none.
const ANSWER_WORDS: usize = 3;

/// Who wrote something, `None` where the account is gone.
#[derive(Debug, Clone, Deserialize)]
pub(super) struct Author {
    pub(super) login: String,
    #[serde(rename = "__typename")]
    kind: String,
}

/// Whether a person wrote it: whatever GitHub doesn't call a bot.
fn is_person(author: Option<&Author>) -> bool {
    author.is_none_or(|a| a.kind != "Bot")
}

/// The name to say of `author`.
fn name(author: Option<&Author>) -> &str {
    author.map_or("a deleted account", |a| &a.login)
}

/// Something said, in the conversation or in a review's body.
struct Said<'a> {
    url: &'a str,
    /// When it was written.
    at: &'a str,
    edited: Option<&'a str>,
    body: &'a str,
    author: Option<&'a Author>,
}

impl Said<'_> {
    /// Whether an agent of the pull request's `owner` wrote it. One edited
    /// since may have a person's words in it, so it is a person's.
    fn is_agents(&self, owner: Option<&Author>) -> bool {
        let last = self.body.lines().map(str::trim).rfind(|l| !l.is_empty());
        last == Some(MARK)
            && self.edited.is_none()
            && self
                .author
                .is_some_and(|a| owner.is_some_and(|o| o.login == a.login))
    }

    /// Whether all it does is ask the reviewer for a review.
    fn only_asks_for_a_review(&self) -> bool {
        let body = self.body.trim();
        let body = body.strip_suffix(MARK).unwrap_or(body).to_lowercase();
        let words: Vec<&str> = body.split_whitespace().collect();
        matches!(
            words[..],
            ["@coderabbitai", "review"] | ["@coderabbitai", "full", "review"]
        )
    }

    /// Whether `answer`, an agent's, was written after it as it now reads,
    /// and has a line that links it and says something.
    fn is_answered_by(&self, answer: &Said) -> bool {
        let read = self.edited.map_or(self.at, |e| e.max(self.at));
        let Some((_, anchor)) = self.url.split_once('#') else {
            return false;
        };
        let links = |word: &str| {
            word.split(self.url)
                .skip(1)
                .any(|after| !after.starts_with(|c: char| c.is_ascii_digit()))
        };
        answer.at > read
            && answer.body.lines().any(|line| {
                let line = line.trim();
                let said = line
                    .split_whitespace()
                    .filter(|w| !w.contains("://") && !w.contains(anchor))
                    .filter(|w| w.contains(char::is_alphabetic));
                !line.starts_with('>') && links(line) && said.count() >= ANSWER_WORDS
            })
    }
}

/// What is open of the feedback on the pull request of `owner`, a phrase
/// each: `opinions` is each reviewer's last word on it.
pub(super) fn open(
    owner: Option<&Author>,
    comments: &[Comment],
    reviews: &[Review],
    opinions: &[Review],
) -> Vec<String> {
    let mut found = Vec::new();
    let people = |state: &str, among: &[Review]| -> Vec<String> {
        among
            .iter()
            .filter(|r| r.state == state && is_person(r.author.as_ref()))
            .map(|r| name(r.author.as_ref()).to_owned())
            .collect()
    };
    let asking = people("CHANGES_REQUESTED", opinions);
    if !asking.is_empty() {
        found.push(format!("changes requested by {}", asking.join(", ")));
    }
    if let Some(who) = people("PENDING", reviews).first() {
        found.push(format!("a review by {who} is begun and not sent"));
    }

    let of_comments = comments.iter().map(|c| Said {
        url: &c.url,
        at: &c.created_at,
        edited: c.last_edited_at.as_deref(),
        body: &c.body,
        author: c.author.as_ref(),
    });
    let of_reviews = reviews.iter().filter_map(|r| {
        Some(Said {
            url: &r.url,
            at: r.submitted_at.as_deref()?,
            edited: r.last_edited_at.as_deref(),
            body: &r.body,
            author: r.author.as_ref(),
        })
    });
    let (agents, others): (Vec<Said>, Vec<Said>) = of_comments
        .chain(of_reviews)
        .filter(|s| !s.body.trim().is_empty() && is_person(s.author))
        .partition(|s| s.is_agents(owner));
    let unanswered: Vec<&Said> = others
        .iter()
        .filter(|s| !s.only_asks_for_a_review())
        .filter(|s| !agents.iter().any(|a| s.is_answered_by(a)))
        .collect();
    match unanswered[..] {
        [] => {}
        [one] => found.push(format!(
            "a comment by {} isn't answered: {}",
            name(one.author),
            one.url
        )),
        [first, ..] => found.push(format!(
            "{} comments aren't answered, the first by {}: {}",
            unanswered.len(),
            name(first.author),
            first.url
        )),
    }
    found
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    const URL: &str = "https://github.com/o/r/pull/9#issuecomment-12";
    const OPEN: &str =
        "a comment by nick isn't answered: https://github.com/o/r/pull/9#issuecomment-12";

    fn author(login: &str, kind: &str) -> Value {
        json!({"login": login, "__typename": kind})
    }

    /// A comment of Nick's account, number `n`, written at minute `n`.
    fn comment(n: u32, body: &str) -> Value {
        json!({"url": format!("https://github.com/o/r/pull/9#issuecomment-{n}"),
               "createdAt": format!("2026-12-23T12:{n}:00Z"),
               "updatedAt": format!("2026-12-23T12:{n}:00Z"), "lastEditedAt": null,
               "body": body, "author": author("nick", "User")})
    }

    fn review(state: &str, body: &str, by: &Value) -> Value {
        json!({"url": "https://github.com/o/r/pull/9#pullrequestreview-5", "state": state,
               "submittedAt": "2026-12-23T12:10:00Z", "lastEditedAt": null,
               "body": body, "author": by})
    }

    fn read<T: for<'de> Deserialize<'de>>(from: Value) -> T {
        serde_json::from_value(from).unwrap_or_else(|e| panic!("{e}"))
    }

    fn of(comments: Value, reviews: Value, opinions: Value) -> Vec<String> {
        let owner: Author = read(author("nick", "User"));
        let (reviews, opinions): (Vec<Review>, Vec<Review>) = (read(reviews), read(opinions));
        open(
            Some(&owner),
            &read::<Vec<Comment>>(comments),
            &reviews,
            &opinions,
        )
    }

    fn said(comments: Value) -> Vec<String> {
        of(comments, json!([]), json!([]))
    }

    #[test]
    fn a_comment_of_nicks_holds_until_an_agent_links_it_and_says_what_was_done() {
        let his = || comment(12, "The colour is wrong.");
        assert_eq!(said(json!([his()])), [OPEN]);
        let answer = |body: &str| said(json!([his(), comment(20, body)]));
        assert_eq!(
            answer(&format!(
                "- {URL}: the colour is the old one again\n\n{MARK}\n"
            )),
            Vec::<String>::new()
        );
        assert_eq!(
            answer(&format!("[This]({URL}): I removed it.\n{MARK}")),
            Vec::<String>::new()
        );
        for (not, why) in [
            (format!("{URL}\n{MARK}"), "a link alone"),
            (format!("> {URL} fixed the colour again\n{MARK}"), "a quote"),
            (format!("Fixed the colour again.\n{MARK}"), "no link"),
            (
                format!("{URL}3 fixed the colour again\n{MARK}"),
                "another's link",
            ),
            (
                format!("#issuecomment-12 fixed the colour again\n{MARK}"),
                "no address",
            ),
            (
                format!("{URL} is next\n\nmy list of things\n{MARK}"),
                "two words",
            ),
        ] {
            assert_eq!(answer(&not), [OPEN], "{why}");
        }
    }

    #[test]
    fn without_the_mark_it_is_a_persons_and_holds() {
        let both = said(json!([
            comment(12, "The colour is wrong."),
            comment(20, &format!("{URL}: the colour is the old one again")),
        ]));
        assert_eq!(both.len(), 1);
        assert!(
            both[0].starts_with("2 comments aren't answered"),
            "{both:?}"
        );
        // Another account's mark says nothing, nor one that was edited.
        let mut other = comment(12, &format!("Merge it.\n{MARK}"));
        assert_eq!(said(json!([other])), Vec::<String>::new());
        other["author"] = author("stranger", "User");
        assert_eq!(said(json!([other])).len(), 1);
        other = comment(12, &format!("No, wait.\n{MARK}"));
        other["lastEditedAt"] = json!("2026-12-23T12:13:00Z");
        assert_eq!(said(json!([other])), [OPEN]);
        // A deleted account was somebody.
        other["author"] = Value::Null;
        assert_eq!(said(json!([other])).len(), 1);
    }

    #[test]
    fn an_edit_after_the_answer_opens_it_again() {
        let mut his = comment(12, "The colour is wrong.");
        let answer = comment(
            20,
            &format!("{URL}: the colour is the old one again\n{MARK}"),
        );
        his["lastEditedAt"] = json!("2026-12-23T12:19:00Z");
        assert_eq!(said(json!([his, answer])), Vec::<String>::new());
        his["lastEditedAt"] = json!("2026-12-23T12:21:00Z");
        assert_eq!(said(json!([his, answer])), [OPEN]);
    }

    #[test]
    fn a_bots_notice_and_a_request_for_a_review_hold_nothing() {
        let mut bot = comment(12, "No automatic reviews here.");
        bot["author"] = author("coderabbitai", "Bot");
        assert_eq!(
            said(json!([bot, comment(13, "@coderabbitai review")])),
            Vec::<String>::new()
        );
        // Words beside the request are words to answer.
        let more = comment(12, "@coderabbitai review\n\nAnd the colour is wrong.");
        assert_eq!(said(json!([more])), [OPEN]);
    }

    #[test]
    fn a_review_holds_by_its_body_its_changes_requested_and_unsent() {
        let someone = author("ann", "User");
        let told = |state: &str, body: &str, by: &Value| {
            of(json!([]), json!([review(state, body, by)]), json!([]))
        };
        assert_eq!(
            told("COMMENTED", "Not this way.", &someone),
            ["a comment by ann isn't answered: https://github.com/o/r/pull/9#pullrequestreview-5"]
        );
        // The replies in its threads are a review without a body.
        assert_eq!(told("COMMENTED", "", &someone), Vec::<String>::new());
        assert_eq!(
            told("COMMENTED", "Findings", &author("coderabbitai", "Bot")),
            Vec::<String>::new()
        );
        let mut unsent = review("PENDING", "", &someone);
        unsent["submittedAt"] = Value::Null;
        assert_eq!(
            of(json!([]), json!([unsent]), json!([])),
            ["a review by ann is begun and not sent"]
        );
        // Its last word, whatever was answered.
        let asks = review("CHANGES_REQUESTED", "", &someone);
        assert_eq!(
            of(json!([]), json!([asks]), json!([asks])),
            ["changes requested by ann"]
        );
        let approved = review("APPROVED", "", &someone);
        assert_eq!(
            of(json!([]), json!([asks, approved]), json!([approved])),
            Vec::<String>::new()
        );
    }
}
