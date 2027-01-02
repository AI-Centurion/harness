//! Who a reply to an email goes to, whichever service it came from.

use super::Person;

/// Who a reply goes to, and who else a reply to all is copied to: the sender, or for the user's own email the people
/// it went to. `reply_to`: the people the email asks replies to go to instead of its sender.
pub fn answers_go_to(sender: &Person, is_from_me: bool, to: &[Person], cc: &[Person], reply_to: Vec<Person>) -> (Vec<Person>, Vec<Person>) {
    let (answered, others): (Vec<Person>, Vec<Person>) = if is_from_me {
        (to.to_vec(), cc.to_vec())
    } else {
        let sender = if reply_to.is_empty() { vec![sender.clone()] } else { reply_to };
        (sender, to.iter().chain(cc).cloned().collect())
    };
    let mut answered = without_repeats(answered, &[]);
    if answered.iter().any(|p| !p.me) {
        answered.retain(|p| !p.me);
    }
    let mut copied = without_repeats(others, &answered);
    copied.retain(|p| !p.me);
    (answered, copied)
}

/// The first of each address, leaving out those in `taken`.
fn without_repeats(people: Vec<Person>, taken: &[Person]) -> Vec<Person> {
    let mut kept: Vec<Person> = Vec::new();
    for p in people {
        if !p.address.is_empty() && !taken.iter().chain(&kept).any(|k| k.address.eq_ignore_ascii_case(&p.address)) {
            kept.push(p);
        }
    }
    kept
}
