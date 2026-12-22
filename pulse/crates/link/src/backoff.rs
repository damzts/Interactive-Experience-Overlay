//! How long to wait before trying again: the wait doubles up to a maximum.

use std::time::Duration;

#[derive(Debug)]
pub struct Backoff {
    first: Duration,
    max: Duration,
    next: Duration,
}

impl Backoff {
    pub fn new(first: Duration, max: Duration) -> Self {
        Self { first, max, next: first }
    }

    /// The last try went well, so the next failure is a new one.
    pub fn reset(&mut self) {
        self.next = self.first;
    }

    /// The wait before the next try.
    pub fn step(&mut self) -> Duration {
        let wait = self.next;
        self.next = (wait * 2).min(self.max);
        wait
    }

    pub async fn wait(&mut self) {
        tokio::time::sleep(self.step()).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_doubles_to_a_maximum_until_something_works() {
        let secs = Duration::from_secs;
        let mut backoff = Backoff::new(secs(1), secs(5));
        assert_eq!([(); 5].map(|()| backoff.step()), [1, 2, 4, 5, 5].map(secs));
        backoff.reset();
        assert_eq!(backoff.step(), secs(1));
    }
}
