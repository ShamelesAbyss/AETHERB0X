//! App-private asynchronous projection worker. No World, JNI,
//! storage, or UI is owned by this worker. Projection is seed geology only;
//! it is neither current ENTROPY terrain nor a mineable resource map.
use aetherbox::worldforge_bridge::{GeologySample, WorldforgeBridge};
use std::{
    io,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError},
    thread,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct SurveyRequest {
    pub request_id: u64,
    pub host_id: u64,
    pub world_revision: u64,
    pub surface_generation: u64,
    pub seed: u64,
    pub side: u16,
    pub tile: [u16; 2],
}
impl SurveyRequest {
    fn valid(self) -> bool {
        self.request_id != 0
            && self.host_id != 0
            && self.surface_generation != 0
            && (16..=128).contains(&self.side)
            && self.tile.iter().all(|&axis| axis < self.side)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SurveyStartError {
    Invalid,
    Busy,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SurveyPoll {
    Idle,
    Pending,
    Ready(GeologySample),
    NoProjection,
    Stale,
    Unavailable,
}

struct SurveyReply {
    request: SurveyRequest,
    sample: Option<GeologySample>,
}

/// Keep one worker per owner lifecycle. Dropping it does not join or wait:
/// the finite projection already in progress may finish and then exit.
/// Do not create a replacement for every request or stale response.
pub(crate) struct SurveyWorker {
    request: SyncSender<SurveyRequest>,
    reply: Receiver<SurveyReply>,
    in_flight: Option<SurveyRequest>,
}

impl SurveyWorker {
    pub fn spawn() -> io::Result<Self> {
        let mut cache = SeedProjection::default();
        Self::spawn_with(move |request| cache.sample(request))
    }

    fn spawn_with(
        mut project: impl FnMut(SurveyRequest) -> Option<GeologySample> + Send + 'static,
    ) -> io::Result<Self> {
        let (request, requests) = mpsc::sync_channel(1);
        let (replies, reply) = mpsc::sync_channel(1);
        thread::Builder::new()
            .name("aether-seed-survey".into())
            .spawn(move || {
                while let Ok(request) = requests.recv() {
                    let sample = project(request);
                    if replies.try_send(SurveyReply { request, sample }).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            request,
            reply,
            in_flight: None,
        })
    }

    /// One request total, including replies not yet collected. A changed
    /// selection should await the stale completion rather than enqueue.
    pub fn try_request(&mut self, request: SurveyRequest) -> Result<(), SurveyStartError> {
        if !request.valid() {
            return Err(SurveyStartError::Invalid);
        }
        if self.in_flight.is_some() {
            return Err(SurveyStartError::Busy);
        }
        self.request.try_send(request).map_err(|e| match e {
            TrySendError::Full(_) => SurveyStartError::Busy,
            TrySendError::Disconnected(_) => SurveyStartError::Unavailable,
        })?;
        self.in_flight = Some(request);
        Ok(())
    }

    /// Pass the currently authorizable identity, or `None` after cancellation.
    /// Old computations may finish, but never publish into another view.
    pub fn poll(&mut self, expected: Option<SurveyRequest>) -> SurveyPoll {
        let Some(request) = self.in_flight else {
            return SurveyPoll::Idle;
        };
        let reply = match self.reply.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return SurveyPoll::Pending,
            Err(TryRecvError::Disconnected) => {
                self.in_flight = None;
                return SurveyPoll::Unavailable;
            }
        };
        self.in_flight = None;
        if reply.request != request || expected != Some(request) {
            return SurveyPoll::Stale;
        }
        reply
            .sample
            .map_or(SurveyPoll::NoProjection, SurveyPoll::Ready)
    }
}

#[derive(Default)]
struct SeedProjection {
    cached: Option<(u64, Option<WorldforgeBridge>)>,
}
impl SeedProjection {
    fn sample(&mut self, request: SurveyRequest) -> Option<GeologySample> {
        if !self
            .cached
            .as_ref()
            .is_some_and(|(seed, _)| *seed == request.seed)
        {
            self.cached = Some((request.seed, WorldforgeBridge::build(request.seed)));
        }
        self.cached
            .as_ref()?
            .1
            .as_ref()?
            .sample(request.side, request.tile[0], request.tile[1])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aetherbox::{journal::Journal, Preset, World};
    use std::time::{Duration, Instant};

    const REQUEST: SurveyRequest = SurveyRequest {
        request_id: 1,
        host_id: 2,
        world_revision: 0,
        surface_generation: 4,
        seed: 4507,
        side: 32,
        tile: [4, 17],
    };

    fn wait(worker: &mut SurveyWorker, expected: Option<SurveyRequest>) -> SurveyPoll {
        let start = Instant::now();
        loop {
            match worker.poll(expected) {
                SurveyPoll::Pending if start.elapsed() < Duration::from_secs(10) => {
                    thread::sleep(Duration::from_millis(1));
                }
                state => return state,
            }
        }
    }

    #[test]
    fn real_seed_projection_is_read_only_and_only_current_tickets_publish() {
        let w = World::new(REQUEST.seed, Preset::BoxWorld, REQUEST.side).unwrap();
        let j = Journal::new(REQUEST.seed, Preset::BoxWorld, REQUEST.side).unwrap();
        let world_bytes = w.canonical_bytes().unwrap();
        let journal_bytes = j.encode();
        let mut worker = SurveyWorker::spawn().unwrap();
        assert_eq!(worker.poll(Some(REQUEST)), SurveyPoll::Idle);
        assert_eq!(worker.try_request(REQUEST), Ok(()));
        assert_eq!(worker.try_request(REQUEST), Err(SurveyStartError::Busy));
        let now = SurveyRequest {
            world_revision: 1,
            ..REQUEST
        };
        assert_eq!(wait(&mut worker, Some(now)), SurveyPoll::Stale);
        assert_eq!(worker.try_request(now), Ok(()));
        let SurveyPoll::Ready(first) = wait(&mut worker, Some(now)) else {
            panic!("missing real WorldForge projection");
        };
        let fresh = SurveyRequest {
            request_id: 7,
            tile: [31, 31],
            ..now
        };
        assert_eq!(worker.try_request(fresh), Ok(()));
        let SurveyPoll::Ready(other) = wait(&mut worker, Some(fresh)) else {
            panic!("missing far projection cell");
        };
        assert_ne!(first.core_xy, other.core_xy);
        assert_eq!(
            worker.try_request(SurveyRequest {
                tile: [32, 0],
                ..fresh
            }),
            Err(SurveyStartError::Invalid)
        );
        assert_eq!(w.canonical_bytes().unwrap(), world_bytes);
        assert_eq!(j.encode(), journal_bytes);
    }

    #[test]
    fn dropping_host_worker_does_not_wait_for_in_flight_projection() {
        let (entered, busy) = mpsc::channel();
        let (release, gate) = mpsc::channel();
        let (dropped, done) = mpsc::channel();
        let host = thread::spawn(move || {
            let mut worker = SurveyWorker::spawn_with(move |_| {
                entered.send(()).unwrap();
                gate.recv().unwrap();
                None
            })
            .unwrap();
            worker.try_request(REQUEST).unwrap();
            busy.recv().unwrap();
            drop(worker);
            dropped.send(()).unwrap();
        });
        let result = done.recv_timeout(Duration::from_secs(2));
        let _ = release.send(());
        host.join().unwrap();
        assert!(result.is_ok());
    }
}
