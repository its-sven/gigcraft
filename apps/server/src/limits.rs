//! Rate limits: failed logins per client and user name, per client and per
//! user name, and a general request rate per client. Both maps are bounded.

use std::collections::{HashMap, VecDeque};
use std::net::{IpAddr, Ipv6Addr};
use std::time::{Duration, Instant};

/// Most failed logins allowed in [`LOGIN_WINDOW`] for one user name from one
/// client.
pub const LOGIN_MAX_FAILURES: usize = 5;
/// Most failed logins allowed in the window from one client, whatever names
/// it tries.
pub const LOGIN_MAX_PER_CLIENT: usize = 20;
/// Most failed logins allowed in the window for one user name from all
/// clients together. Well above [`LOGIN_MAX_FAILURES`], so one client cannot
/// lock anybody out.
pub const LOGIN_MAX_PER_USER: usize = 50;
pub const LOGIN_WINDOW: Duration = Duration::from_secs(15 * 60);
/// Most clients and user names remembered at once.
const MAX_KEYS: usize = 10_000;

/// The address a limit counts: IPv4 as is, IPv6 by its /64 network (one
/// household or server usually has a whole /64).
#[must_use]
pub fn ip_key(ip: IpAddr) -> IpAddr {
    match ip {
        IpAddr::V4(v4) => IpAddr::V4(v4),
        IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return IpAddr::V4(v4);
            }
            let s = v6.segments();
            IpAddr::V6(Ipv6Addr::new(s[0], s[1], s[2], s[3], 0, 0, 0, 0))
        }
    }
}

fn secs_until(deadline: Instant, now: Instant) -> u64 {
    deadline.saturating_duration_since(now).as_secs().max(1)
}

/// One counter of failed logins and how many it allows in [`LOGIN_WINDOW`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LimitKey {
    pub key: String,
    pub max: usize,
}

impl LimitKey {
    #[must_use]
    pub fn new(key: impl Into<String>, max: usize) -> Self {
        Self {
            key: key.into(),
            max: max.max(1),
        }
    }
}

/// The counters a login (or password check) of `user` from `ip` goes
/// through: this client with this name (strict, cleared when the password
/// is right), this client with any name, and this name from any client.
#[must_use]
pub fn login_keys(ip: IpAddr, user: &str) -> [LimitKey; 3] {
    let ip = ip_key(ip);
    let user: String = user.to_lowercase().chars().take(64).collect();
    [
        LimitKey::new(format!("ip+user:{ip} {user}"), LOGIN_MAX_FAILURES),
        LimitKey::new(format!("ip:{ip}"), LOGIN_MAX_PER_CLIENT),
        LimitKey::new(format!("user:{user}"), LOGIN_MAX_PER_USER),
    ]
}

/// Recent failures of one key.
#[derive(Debug)]
struct Failures {
    max: usize,
    times: VecDeque<Instant>,
}

impl Failures {
    /// When the key is at its limit: the moment it allows one more.
    fn blocked_until(&self, now: Instant) -> Option<Instant> {
        let recent = |t: &&Instant| now.saturating_duration_since(**t) < LOGIN_WINDOW;
        let count = self.times.iter().filter(recent).count();
        if count < self.max {
            return None;
        }
        // Free again when enough of the window has passed.
        self.times
            .iter()
            .filter(recent)
            .nth(count - self.max)
            .map(|t| *t + LOGIN_WINDOW)
    }
}

/// Failed logins (and password checks) per key, in a sliding window.
#[derive(Debug)]
pub struct LoginLimiter {
    failures: HashMap<String, Failures>,
    /// Most keys remembered at once.
    capacity: usize,
}

impl Default for LoginLimiter {
    fn default() -> Self {
        Self::with_capacity(MAX_KEYS)
    }
}

impl LoginLimiter {
    fn with_capacity(capacity: usize) -> Self {
        Self {
            failures: HashMap::new(),
            capacity: capacity.max(1),
        }
    }

    fn expire(&mut self, now: Instant) {
        self.failures.retain(|_, f| {
            while f
                .times
                .front()
                .is_some_and(|t| now.saturating_duration_since(*t) >= LOGIN_WINDOW)
            {
                f.times.pop_front();
            }
            !f.times.is_empty()
        });
    }

    /// Room for `new` more keys. Keys at their limit are never forgotten
    /// (else flooding the map with new names would lift a block); when only
    /// those are left the answer is seconds to wait.
    fn make_room(&mut self, new: usize, now: Instant) -> Result<(), u64> {
        if self.failures.len() + new <= self.capacity {
            return Ok(());
        }
        self.expire(now);
        while self.failures.len() + new > self.capacity {
            // Forget the free key whose newest failure is oldest.
            let oldest = self
                .failures
                .iter()
                .filter(|(_, f)| f.blocked_until(now).is_none())
                .min_by_key(|(_, f)| f.times.back().copied())
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    self.failures.remove(&k);
                }
                None => {
                    let free = self
                        .failures
                        .values()
                        .filter_map(|f| f.blocked_until(now))
                        .min()
                        .unwrap_or(now + LOGIN_WINDOW);
                    return Err(secs_until(free, now));
                }
            }
        }
        Ok(())
    }

    /// Before checking a password: refuse when a key is at its limit (the
    /// answer is seconds to wait), else count this attempt as failed until
    /// [`LoginLimiter::succeeded`] says otherwise. Counting first means
    /// parallel attempts cannot slip past the limit.
    pub fn begin(&mut self, keys: &[LimitKey], now: Instant) -> Result<(), u64> {
        let mut free_at: Option<Instant> = None;
        for k in keys {
            if let Some(f) = self.failures.get_mut(&k.key) {
                f.max = k.max;
                if let Some(t) = f.blocked_until(now) {
                    free_at = Some(free_at.map_or(t, |w| w.max(t)));
                }
            }
        }
        if let Some(t) = free_at {
            return Err(secs_until(t, now));
        }
        let new = keys
            .iter()
            .filter(|k| !self.failures.contains_key(&k.key))
            .count();
        self.make_room(new, now)?;
        for k in keys {
            let f = self
                .failures
                .entry(k.key.clone())
                .or_insert_with(|| Failures {
                    max: k.max,
                    times: VecDeque::new(),
                });
            f.max = k.max;
            f.times.push_back(now);
            while f.times.len() > k.max.saturating_mul(2) {
                f.times.pop_front();
            }
        }
        Ok(())
    }

    /// The attempt counted by [`LoginLimiter::begin`] at `at` was right:
    /// take it back, and forget earlier failures of `clear`.
    pub fn succeeded(&mut self, keys: &[LimitKey], at: Instant, clear: &str) {
        for k in keys {
            if let Some(f) = self.failures.get_mut(&k.key)
                && let Some(i) = f.times.iter().rposition(|t| *t == at)
            {
                f.times.remove(i);
            }
        }
        self.failures.remove(clear);
        self.failures.retain(|_, f| !f.times.is_empty());
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.failures.len()
    }
}

#[derive(Debug, Clone, Copy)]
struct Bucket {
    tokens: f64,
    last: Instant,
}

/// A token bucket per client: `rate` requests per second, up to `burst` at once.
#[derive(Debug)]
pub struct RateLimiter {
    rate: f64,
    burst: f64,
    buckets: HashMap<IpAddr, Bucket>,
}

impl RateLimiter {
    #[must_use]
    pub fn new(rate: f64, burst: f64) -> Self {
        Self {
            rate: rate.max(0.1),
            burst: burst.max(1.0),
            buckets: HashMap::new(),
        }
    }

    /// Take one request from the client's bucket; `Err(seconds)` when empty.
    pub fn allow(&mut self, ip: IpAddr, now: Instant) -> Result<(), u64> {
        let key = ip_key(ip);
        if !self.buckets.contains_key(&key) && self.buckets.len() >= MAX_KEYS {
            // Full buckets carry no information: forget them first.
            let (rate, burst) = (self.rate, self.burst);
            self.buckets
                .retain(|_, b| b.tokens + now.duration_since(b.last).as_secs_f64() * rate < burst);
            while self.buckets.len() >= MAX_KEYS {
                let oldest = self
                    .buckets
                    .iter()
                    .min_by_key(|(_, b)| b.last)
                    .map(|(k, _)| *k);
                match oldest {
                    Some(k) => {
                        self.buckets.remove(&k);
                    }
                    None => break,
                }
            }
        }
        let b = self.buckets.entry(key).or_insert(Bucket {
            tokens: self.burst,
            last: now,
        });
        let elapsed = now.saturating_duration_since(b.last).as_secs_f64();
        b.tokens = (b.tokens + elapsed * self.rate).min(self.burst);
        b.last = now;
        if b.tokens >= 1.0 {
            b.tokens -= 1.0;
            Ok(())
        } else {
            let secs = ((1.0 - b.tokens) / self.rate).ceil();
            Err(if secs.is_finite() && secs >= 1.0 {
                secs as u64
            } else {
                1
            })
        }
    }

    #[cfg(test)]
    fn len(&self) -> usize {
        self.buckets.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::Ipv4Addr;

    fn ip(last: u8) -> IpAddr {
        IpAddr::V4(Ipv4Addr::new(10, 0, 0, last))
    }

    fn secs(n: usize) -> Duration {
        Duration::from_secs(n as u64)
    }

    #[test]
    fn login_limit_counts_failures_and_forgets_success() {
        let mut l = LoginLimiter::default();
        let t0 = Instant::now();
        let anna = login_keys(ip(1), "Anna");
        for i in 0..LOGIN_MAX_FAILURES {
            assert!(l.begin(&anna, t0 + secs(i)).is_ok());
        }
        let wait = l.begin(&anna, t0 + secs(10)).unwrap_err();
        assert!(wait > 0 && wait <= LOGIN_WINDOW.as_secs());
        assert!(l.begin(&login_keys(ip(1), "anna"), t0 + secs(10)).is_err());
        // The same name from another client, and another name from this
        // client, still get their own tries.
        assert!(l.begin(&login_keys(ip(2), "anna"), t0 + secs(10)).is_ok());
        assert!(l.begin(&login_keys(ip(1), "ben"), t0 + secs(10)).is_ok());
        // After the window it works again.
        assert!(l.begin(&anna, t0 + LOGIN_WINDOW + secs(5)).is_ok());

        let mut l = LoginLimiter::default();
        l.begin(&anna, t0).unwrap();
        l.succeeded(&anna, t0, &anna[0].key);
        assert_eq!(l.len(), 0);
        // A right password forgets this client's failures with this name only.
        for i in 0..3 {
            l.begin(&anna, t0 + secs(i)).unwrap();
        }
        l.begin(&anna, t0 + secs(3)).unwrap();
        l.succeeded(&anna, t0 + secs(3), &anna[0].key);
        assert!(!l.failures.contains_key(&anna[0].key));
        assert_eq!(l.failures[&anna[1].key].times.len(), 3);
        assert_eq!(l.failures[&anna[2].key].times.len(), 3);
    }

    #[test]
    fn login_limit_per_client_and_per_user() {
        let t0 = Instant::now();
        // One client trying many names.
        let mut l = LoginLimiter::default();
        for i in 0..LOGIN_MAX_PER_CLIENT {
            l.begin(&login_keys(ip(1), &format!("user{i}")), t0)
                .unwrap();
        }
        assert!(l.begin(&login_keys(ip(1), "someone"), t0).is_err());
        assert!(l.begin(&login_keys(ip(2), "someone"), t0).is_ok());

        // One name from many clients.
        let mut l = LoginLimiter::default();
        let clients = LOGIN_MAX_PER_USER / LOGIN_MAX_FAILURES;
        for c in 0..clients {
            for _ in 0..LOGIN_MAX_FAILURES {
                let c = u8::try_from(c).unwrap();
                l.begin(&login_keys(ip(c), "anna"), t0).unwrap();
            }
        }
        assert!(l.begin(&login_keys(ip(200), "anna"), t0).is_err());
        assert!(l.begin(&login_keys(ip(200), "ben"), t0).is_ok());
    }

    #[test]
    fn login_limiter_stays_bounded() {
        let mut l = LoginLimiter::default();
        let t0 = Instant::now();
        for i in 0..(MAX_KEYS + 50) {
            l.begin(&[LimitKey::new(format!("user:{i}"), 5)], t0)
                .unwrap();
        }
        assert!(l.len() <= MAX_KEYS);
    }

    #[test]
    fn flooding_never_lifts_a_block() {
        let t0 = Instant::now();
        let mut l = LoginLimiter::with_capacity(20);
        let victim = login_keys(ip(1), "admin");
        for _ in 0..LOGIN_MAX_FAILURES {
            l.begin(&victim, t0).unwrap();
        }
        assert!(l.begin(&victim, t0).is_err());
        // Many new names and clients later the block still holds.
        for i in 0..200_u8 {
            let _ = l.begin(&login_keys(ip(i), &format!("x{i}")), t0 + secs(1));
            assert!(l.len() <= 20);
        }
        assert!(l.failures.contains_key(&victim[0].key));
        assert!(l.begin(&victim, t0 + secs(2)).is_err());

        // When every key is blocked, new keys wait too.
        let mut l = LoginLimiter::with_capacity(10);
        for i in 0..10 {
            l.begin(&[LimitKey::new(format!("k{i}"), 1)], t0).unwrap();
        }
        let wait = l
            .begin(&[LimitKey::new("new", 1)], t0 + secs(1))
            .unwrap_err();
        assert!(wait > 0 && wait <= LOGIN_WINDOW.as_secs());
        assert_eq!(l.len(), 10);
        // Once the window has passed there is room again.
        assert!(
            l.begin(&[LimitKey::new("new", 1)], t0 + LOGIN_WINDOW)
                .is_ok()
        );
    }

    #[test]
    fn token_bucket() {
        let mut r = RateLimiter::new(2.0, 3.0);
        let t0 = Instant::now();
        let ip = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
        for _ in 0..3 {
            assert!(r.allow(ip, t0).is_ok());
        }
        assert!(r.allow(ip, t0).is_err());
        assert!(r.allow(ip, t0 + Duration::from_millis(600)).is_ok());
        for i in 0..(MAX_KEYS as u32 + 10) {
            let _ = r.allow(IpAddr::V4(Ipv4Addr::from(i)), t0);
        }
        assert!(r.len() <= MAX_KEYS);
    }

    #[test]
    fn ipv6_counts_by_network() {
        let a: IpAddr = "2001:db8:1:2::1".parse().unwrap();
        let b: IpAddr = "2001:db8:1:2:ffff::9".parse().unwrap();
        assert_eq!(ip_key(a), ip_key(b));
        let m: IpAddr = "::ffff:192.0.2.7".parse().unwrap();
        assert_eq!(ip_key(m), IpAddr::V4(Ipv4Addr::new(192, 0, 2, 7)));
    }
}
