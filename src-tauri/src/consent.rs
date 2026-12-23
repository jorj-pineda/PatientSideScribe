//! One-use enforcement for the consent prompt. Confirming a prompt uses it up
//! and yields a receipt. `Microphone::open` needs a receipt, and nothing outside
//! this module can make one, so no code can listen without a fresh confirmation.

use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use serde::{Deserialize, Serialize};

/// Identifies the wording in `src/i18n.ts`. Change both together.
const PROMPT_VERSION: &str = "recording-1";

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ConsentError {
    /// The prompt was never shown, or was confirmed, canceled, or replaced.
    NotPending,
    NotAcknowledged,
    Unavailable,
}

/// A random ID that means nothing outside the running app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttemptId(String);

impl AttemptId {
    fn random() -> Result<Self, ConsentError> {
        random_id().map(Self).map_err(|_| ConsentError::Unavailable)
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConsentPrompt {
    attempt_id: AttemptId,
    prompt_version: &'static str,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Confirmation {
    attempt_id: AttemptId,
    prompt_version: String,
    acknowledged: bool,
}

/// Proof that the patient just confirmed that everyone agreed. It is neither
/// cloneable nor deserializable, so it covers one recording.
#[derive(Debug)]
pub struct ConsentReceipt {
    confirmed_at_unix_ms: u64,
    prompt_version: &'static str,
}

impl ConsentReceipt {
    pub fn confirmed_at_unix_ms(&self) -> u64 {
        self.confirmed_at_unix_ms
    }

    pub fn prompt_version(&self) -> &'static str {
        self.prompt_version
    }
}

/// Holds the only prompt that can still be confirmed. Each method takes the
/// lock once, so every check and the change it allows happen together.
#[derive(Default)]
pub struct ConsentGate {
    pending: Mutex<Option<ConsentPrompt>>,
}

impl ConsentGate {
    /// Starts a new attempt. Any earlier one stops being valid.
    pub fn begin(&self) -> Result<ConsentPrompt, ConsentError> {
        let mut pending = self.pending();
        // Cleared first so a failure cannot leave the earlier attempt valid.
        *pending = None;
        let prompt = ConsentPrompt {
            attempt_id: AttemptId::random()?,
            prompt_version: PROMPT_VERSION,
        };
        *pending = Some(prompt.clone());
        Ok(prompt)
    }

    /// Uses up the pending attempt if this confirmation matches it. A rejected
    /// confirmation changes nothing.
    pub fn confirm(&self, confirmation: &Confirmation) -> Result<ConsentReceipt, ConsentError> {
        let mut pending = self.pending();
        let prompt = pending
            .as_ref()
            .filter(|prompt| {
                prompt.attempt_id == confirmation.attempt_id
                    && prompt.prompt_version == confirmation.prompt_version
            })
            .ok_or(ConsentError::NotPending)?;
        if !confirmation.acknowledged {
            return Err(ConsentError::NotAcknowledged);
        }
        let receipt = ConsentReceipt {
            confirmed_at_unix_ms: unix_ms()?,
            prompt_version: prompt.prompt_version,
        };
        *pending = None;
        Ok(receipt)
    }

    /// Does nothing if the attempt is no longer pending, so a late cancel
    /// cannot affect a newer prompt.
    pub fn cancel(&self, attempt_id: &AttemptId) {
        self.pending()
            .take_if(|prompt| prompt.attempt_id == *attempt_id);
    }

    /// Forgets the pending attempt, whichever it is.
    pub fn clear(&self) {
        *self.pending() = None;
    }

    fn pending(&self) -> MutexGuard<'_, Option<ConsentPrompt>> {
        // Every write replaces the whole value, so a panic cannot leave it half changed.
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// 128 random bits as lowercase hex.
pub fn random_id() -> Result<String, getrandom::Error> {
    let mut bytes = [0; 16];
    getrandom::fill(&mut bytes)?;
    Ok(format!("{:032x}", u128::from_be_bytes(bytes)))
}

#[cfg(test)]
pub fn confirmed_receipt() -> ConsentReceipt {
    ConsentReceipt {
        confirmed_at_unix_ms: 1_900_000_000_000,
        prompt_version: PROMPT_VERSION,
    }
}

fn unix_ms() -> Result<u64, ConsentError> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .ok_or(ConsentError::Unavailable)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn answer(prompt: &ConsentPrompt, acknowledged: bool) -> Confirmation {
        Confirmation {
            attempt_id: prompt.attempt_id.clone(),
            prompt_version: prompt.prompt_version.into(),
            acknowledged,
        }
    }

    fn rejection(gate: &ConsentGate, confirmation: &Confirmation) -> Option<ConsentError> {
        gate.confirm(confirmation).err()
    }

    #[test]
    fn confirms_once_and_returns_a_receipt() -> Result<(), ConsentError> {
        let gate = ConsentGate::default();
        let prompt = gate.begin()?;

        let before = unix_ms()?;
        let receipt = gate.confirm(&answer(&prompt, true))?;
        let after = unix_ms()?;

        assert!((before..=after).contains(&receipt.confirmed_at_unix_ms));
        assert_eq!(receipt.prompt_version, "recording-1");
        let replay = answer(&prompt, true);
        assert_eq!(rejection(&gate, &replay), Some(ConsentError::NotPending));
        Ok(())
    }

    #[test]
    fn rejects_a_confirmation_without_a_prompt() {
        let confirmation = Confirmation {
            attempt_id: AttemptId("0".repeat(32)),
            prompt_version: PROMPT_VERSION.into(),
            acknowledged: true,
        };
        assert_eq!(
            rejection(&ConsentGate::default(), &confirmation),
            Some(ConsentError::NotPending)
        );
    }

    #[test]
    fn rejects_a_false_acknowledgment_and_keeps_the_prompt() -> Result<(), ConsentError> {
        let gate = ConsentGate::default();
        let prompt = gate.begin()?;
        assert_eq!(
            rejection(&gate, &answer(&prompt, false)),
            Some(ConsentError::NotAcknowledged)
        );
        gate.confirm(&answer(&prompt, true))?;
        Ok(())
    }

    #[test]
    fn requires_an_explicit_acknowledgment_in_the_request() {
        let parse = |json| serde_json::from_str::<Confirmation>(json);
        assert!(parse(r#"{"attemptId":"a","promptVersion":"recording-1"}"#).is_err());
        assert!(
            parse(r#"{"attemptId":"a","promptVersion":"recording-1","acknowledged":null}"#)
                .is_err()
        );
        assert!(
            parse(r#"{"attemptId":"a","promptVersion":"recording-1","acknowledged":true}"#).is_ok()
        );
    }

    #[test]
    fn rejects_a_different_attempt_or_prompt_version() -> Result<(), ConsentError> {
        let gate = ConsentGate::default();
        let prompt = gate.begin()?;

        let mut other_attempt = answer(&prompt, true);
        other_attempt.attempt_id = AttemptId::random()?;
        let mut other_version = answer(&prompt, true);
        other_version.prompt_version = "preview-1".into();

        for confirmation in [other_attempt, other_version] {
            assert_eq!(
                rejection(&gate, &confirmation),
                Some(ConsentError::NotPending)
            );
        }
        gate.confirm(&answer(&prompt, true))?;
        Ok(())
    }

    #[test]
    fn rejects_a_canceled_prompt() -> Result<(), ConsentError> {
        let gate = ConsentGate::default();
        let prompt = gate.begin()?;
        gate.cancel(&prompt.attempt_id);
        assert_eq!(
            rejection(&gate, &answer(&prompt, true)),
            Some(ConsentError::NotPending)
        );
        Ok(())
    }

    #[test]
    fn a_newer_prompt_replaces_the_old_one() -> Result<(), ConsentError> {
        let gate = ConsentGate::default();
        let old = gate.begin()?;
        let new = gate.begin()?;

        assert_eq!(
            rejection(&gate, &answer(&old, true)),
            Some(ConsentError::NotPending)
        );
        gate.cancel(&old.attempt_id);
        gate.confirm(&answer(&new, true))?;
        Ok(())
    }

    #[test]
    fn simultaneous_confirmations_succeed_once() -> Result<(), ConsentError> {
        let gate = ConsentGate::default();
        let prompt = gate.begin()?;
        let start = std::sync::Barrier::new(8);

        let successes = std::thread::scope(|scope| {
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        start.wait();
                        gate.confirm(&answer(&prompt, true)).is_ok()
                    })
                })
                .collect();
            threads
                .into_iter()
                .map(|thread| thread.join().expect("confirmation thread panicked"))
                .filter(|succeeded| *succeeded)
                .count()
        });

        assert_eq!(successes, 1);
        Ok(())
    }
}
