use anyhow::{Result, ensure};

pub(super) enum Transfer {
    Hello,
    Finished,
    Profile,
    History,
    Pages {
        total: u8,
        next: u8,
        records: Vec<[u8; 22]>,
    },
}

#[derive(Debug, PartialEq)]
pub(super) enum Action {
    Wait,
    ListProfiles,
    RequestHistory,
    Acknowledge([u8; 5]),
    Complete(Vec<[u8; 22]>),
}

impl Transfer {
    pub(super) fn receive(&mut self, frame: &[u8], owner: [u8; 8]) -> Result<Action> {
        match (&mut *self, frame) {
            (Self::Hello, [0xe6, 0x00, _]) => {
                *self = Self::Profile;
                Ok(Action::ListProfiles)
            }
            (Self::Profile, [0xe7, 0x34, ..]) => {
                ensure!(
                    frame.len() == 16 && frame[2..4] == [1, 1] && frame[4..12] == owner,
                    "Unexpected scale profile"
                );
                *self = Self::History;
                Ok(Action::RequestHistory)
            }
            (Self::History, [0xe7, 0xf0, 0x41, 0, 0]) => {
                *self = Self::Finished;
                Ok(Action::Complete(Vec::new()))
            }
            (Self::History, [0xe7, 0xf0, 0x41, total, _]) => {
                ensure!(
                    (2..=60).contains(total) && total.is_multiple_of(2),
                    "Invalid scale history length"
                );
                *self = Self::Pages {
                    total: *total,
                    next: 1,
                    records: Vec::with_capacity(usize::from(*total / 2)),
                };
                Ok(Action::Wait)
            }
            (Self::History, [0xe7, 0x42, ..]) => anyhow::bail!("Missing history size"),
            (
                Self::Pages {
                    total,
                    next,
                    records,
                },
                [0xe7, 0x42, count, seq, data @ ..],
            ) => {
                ensure!(
                    count == total && data.len() == 11,
                    "Malformed scale history"
                );
                if *seq < *next && *seq != 0 {
                    let index = usize::from(*seq - 1);
                    let offset = index % 2 * 11;
                    ensure!(
                        &records[index / 2][offset..offset + 11] == data,
                        "Conflicting duplicate"
                    );
                    return Ok(Action::Wait);
                }
                ensure!(*seq == *next, "Missing scale history packet");
                if seq.is_multiple_of(2) {
                    records.last_mut().expect("odd packet precedes even packet")[11..]
                        .copy_from_slice(data);
                } else {
                    let mut record = [0; 22];
                    record[..11].copy_from_slice(data);
                    records.push(record);
                }
                if seq == total {
                    let batch = std::mem::take(records);
                    *self = Self::Finished;
                    return Ok(Action::Complete(batch));
                }
                *next += 1;
                Ok(Action::Acknowledge([0xe7, 0xf1, 0x42, *count, *seq]))
            }
            _ => Ok(Action::Wait),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OWNER: [u8; 8] = [3; 8];
    const PROFILE: [u8; 16] = [0xe7, 0x34, 1, 1, 3, 3, 3, 3, 3, 3, 3, 3, 0, 0, 0, 0];

    fn part(count: u8, seq: u8) -> [u8; 15] {
        let mut frame = [seq; 15];
        frame[..4].copy_from_slice(&[0xe7, 0x42, count, seq]);
        frame
    }

    #[test]
    fn only_the_confirmed_profile_can_start_history() {
        let mut transfer = Transfer::Hello;
        assert_eq!(
            transfer.receive(&[0xe6, 0, 1], OWNER).unwrap(),
            Action::ListProfiles
        );
        assert!(transfer.receive(&PROFILE, [4; 8]).is_err());
        assert!(transfer.receive(&PROFILE[..12], OWNER).is_err());
        let mut ambiguous = PROFILE;
        ambiguous[2] = 2;
        assert!(transfer.receive(&ambiguous, OWNER).is_err());
        assert_eq!(
            transfer.receive(&PROFILE, OWNER).unwrap(),
            Action::RequestHistory
        );
        assert_eq!(transfer.receive(&PROFILE, OWNER).unwrap(), Action::Wait);
        assert_eq!(
            transfer.receive(&[0xe7, 0xf0, 0x41, 0, 0], OWNER).unwrap(),
            Action::Complete(vec![])
        );
    }

    #[test]
    fn a_full_history_ignores_duplicates_and_preserves_every_byte() {
        let mut transfer = Transfer::History;
        transfer.receive(&[0xe7, 0xf0, 0x41, 60, 0], OWNER).unwrap();
        let mut expected = Vec::new();
        for seq in 1..=60 {
            let frame = part(60, seq);
            if seq % 2 == 0 {
                let mut record = [seq; 22];
                record[..11].fill(seq - 1);
                expected.push(record);
            }
            let action = transfer.receive(&frame, OWNER).unwrap();
            if seq == 60 {
                assert_eq!(action, Action::Complete(expected.clone()));
            } else {
                assert_eq!(action, Action::Acknowledge([0xe7, 0xf1, 0x42, 60, seq]));
                assert_eq!(transfer.receive(&frame, OWNER).unwrap(), Action::Wait);
            }
        }
    }

    #[test]
    fn rejects_inconsistent_or_incomplete_pages() {
        for count in [0, 1, 3, 62] {
            assert!(Transfer::History.receive(&part(count, 1), OWNER).is_err());
        }
        let mut transfer = Transfer::History;
        transfer.receive(&[0xe7, 0xf0, 0x41, 4, 0], OWNER).unwrap();
        transfer.receive(&part(4, 1), OWNER).unwrap();
        assert!(transfer.receive(&part(4, 2)[..14], OWNER).is_err());
        assert!(transfer.receive(&part(4, 3), OWNER).is_err());
        assert!(transfer.receive(&part(2, 2), OWNER).is_err());
    }

    #[test]
    fn shorter_than_advertised_or_conflicting_packets_fail_closed() {
        let mut transfer = Transfer::History;
        transfer.receive(&[0xe7, 0xf0, 0x41, 60, 0], OWNER).unwrap();
        assert!(transfer.receive(&part(2, 1), OWNER).is_err());
        let mut transfer = Transfer::History;
        transfer.receive(&[0xe7, 0xf0, 0x41, 2, 0], OWNER).unwrap();
        transfer.receive(&part(2, 1), OWNER).unwrap();
        let mut other = part(2, 1);
        other[5] ^= 1;
        assert!(transfer.receive(&other, OWNER).is_err());
    }
}
