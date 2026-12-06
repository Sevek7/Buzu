use super::{now, Mode, DAY};
use serde::{Deserialize, Serialize};

const MAX_BLOCKS: usize = 64;
const MAX_DURATION: u64 = DAY;
const HORIZON: u64 = 14 * DAY;
const FRESH: u64 = 4 * 60 * 60 * 1_000;

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Block {
    pub(super) mode: Mode,
    pub(super) start_at: u64,
    pub(super) end_at: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    schema: String,
    blocks: Vec<Block>,
}

fn decode(payload: &str, at: u64) -> Result<Vec<Block>, &'static str> {
    let feed: Feed = serde_json::from_str(payload)
        .map_err(|_| "The selected resource did not return a Buzu schedule")?;
    if feed.schema != "buzu.schedule.v1"
        || feed.blocks.len() > MAX_BLOCKS
        || feed.blocks.iter().any(|block| {
            block.end_at <= block.start_at
                || block.end_at - block.start_at > MAX_DURATION
                || block.end_at > at.saturating_add(HORIZON)
        })
    {
        return Err("The selected resource returned an invalid Buzu schedule");
    }
    let mut blocks = feed.blocks;
    blocks.retain(|block| block.end_at > at);
    blocks.sort_by_key(|block| (block.start_at, block.end_at, block.mode as u8));
    blocks.dedup();
    Ok(blocks)
}

#[derive(Default)]
pub(super) struct Schedule {
    pub(super) generation: u64,
    pub(super) checked: Option<u64>,
    pub(super) error: Option<String>,
    blocks: Vec<Block>,
}

impl Schedule {
    pub(super) fn clear(&mut self) {
        *self = Self {
            generation: self.generation.wrapping_add(1),
            ..Self::default()
        };
    }

    pub(super) fn update(&mut self, result: Result<&str, &str>) -> Result<usize, String> {
        let at = now();
        self.checked = Some(at);
        match result.and_then(|payload| decode(payload, at)) {
            Ok(blocks) => {
                self.error = None;
                self.blocks = blocks;
                Ok(self.blocks.len())
            }
            Err(error) => {
                self.blocks.clear();
                self.error = Some(error.into());
                Err(error.into())
            }
        }
    }

    pub(super) fn available(&self, at: u64) -> &[Block] {
        if self
            .checked
            .is_some_and(|checked| at >= checked && at - checked < FRESH)
        {
            &self.blocks
        } else {
            &[]
        }
    }

    pub(super) fn active(&self, at: u64) -> Option<&Block> {
        self.available(at)
            .iter()
            .filter(|block| block.start_at <= at && at < block.end_at)
            // If two blocks overlap use the one that started most recently.
            .max_by_key(|block| block.start_at)
    }

    pub(super) fn next_change(&self, at: u64) -> Option<u64> {
        let blocks = self.available(at);
        if blocks.is_empty() {
            return None;
        }
        blocks
            .iter()
            .flat_map(|block| [block.start_at, block.end_at])
            .chain(self.checked.map(|checked| checked + FRESH))
            .filter(|time| *time > at)
            .min()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schedule_is_bounded_sorted_and_valid_only_during_the_block() {
        let payload = r#"{"schema":"buzu.schedule.v1","blocks":[
          {"mode":"focus","startAt":300,"endAt":400},
          {"mode":"study","startAt":110,"endAt":200},
          {"mode":"study","startAt":110,"endAt":200},
          {"mode":"focus","startAt":50,"endAt":100}]}"#;
        let blocks = decode(payload, 100).unwrap();
        assert_eq!(blocks.len(), 2);
        let schedule = Schedule {
            blocks,
            checked: Some(100),
            ..Schedule::default()
        };
        assert_eq!(schedule.next_change(100), Some(110));
        assert!(schedule.active(109).is_none());
        assert!(schedule
            .active(110)
            .is_some_and(|block| block.mode == Mode::Study));
        assert!(schedule.active(200).is_none());
        assert!(schedule.available(100 + FRESH).is_empty());
    }

    #[test]
    fn rejects_invalid_blocks_and_unknown_fields() {
        for payload in [
            r#"{"schema":"other","blocks":[]}"#,
            r#"{"schema":"buzu.schedule.v1","blocks":[{"mode":"study","startAt":300,"endAt":300}]}"#,
            r#"{"schema":"buzu.schedule.v1","blocks":[{"mode":"focus","startAt":200,"endAt":300,"title":"private"}]}"#,
        ] {
            assert!(decode(payload, 100).is_err());
        }
    }
}
