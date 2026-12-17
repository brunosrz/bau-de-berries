//! Gravity grouping of newest-first notifications, following the Bluesky default algorithm.
use std::collections::HashMap;

pub(crate) struct Item {
    pub key: String,
    pub indexed_ms: i64,
    pub groupable: bool,
}

pub(crate) struct Page {
    pub groups: Vec<Vec<usize>>,
    /// Number of input items consumed. The next page starts at this index.
    pub consumed: usize,
}

const MINUTE: i64 = 60_000;
const HOUR: i64 = 60 * MINUTE;

pub(crate) fn groupable(reason: &str, feed: &str) -> bool {
    matches!(reason, "like" | "repost" | "follow" | "subscribed-post")
        && !(reason == "follow" && feed == "followers")
        && !(reason == "subscribed-post" && feed == "activity")
}

fn zone(newest: i64, now: i64) -> (f64, i64) {
    let age = now.saturating_sub(newest).max(0);
    if age <= 30 * MINUTE {
        (3.0, 30 * MINUTE)
    } else if age <= HOUR {
        (2.2, HOUR)
    } else if age <= 8 * HOUR {
        (1.0, 12 * HOUR)
    } else {
        (0.5, 24 * HOUR)
    }
}

#[derive(Clone)]
struct Candidate {
    indices: Vec<usize>,
    closed: bool,
}

// Split at the weakest binding until each candidate satisfies the gravity bound.
// Ties are resolved closest to the midpoint, as in the reference implementation.
fn split(indices: Vec<usize>, items: &[Item], now: i64) -> Vec<Candidate> {
    if indices.len() < 2 {
        return vec![Candidate {
            indices,
            closed: false,
        }];
    }
    let (gravity, span) = zone(items[indices[0]].indexed_ms, now);
    let mut seconds = 1usize;
    let mut weakest = f64::INFINITY;
    let mut bindings = Vec::new();
    for (i, pair) in indices.windows(2).enumerate() {
        let a = items[pair[0]].indexed_ms;
        let b = items[pair[1]].indexed_ms;
        seconds += usize::from(a.div_euclid(1000) != b.div_euclid(1000));
        let attraction = 0.9 * (1.0 - a.saturating_sub(b).max(0) as f64 / span as f64).max(0.0);
        if attraction < weakest {
            weakest = attraction;
            bindings.clear();
            bindings.push(i);
        } else if attraction == weakest {
            bindings.push(i);
        }
    }
    if seconds as f64 * 0.005 * gravity <= weakest {
        return vec![Candidate {
            indices,
            closed: false,
        }];
    }
    let midpoint = (indices.len() - 2) as f64 / 2.0;
    let cut = bindings
        .into_iter()
        .min_by(|a, b| {
            (*a as f64 - midpoint)
                .abs()
                .total_cmp(&(*b as f64 - midpoint).abs())
        })
        .unwrap_or(0)
        + 1;
    let mut newer = split(indices[..cut].to_vec(), items, now);
    for group in &mut newer {
        group.closed = true;
    }
    newer.extend(split(indices[cut..].to_vec(), items, now));
    newer
}

pub(crate) fn group(items: &[Item], limit: usize, now: i64) -> Page {
    let mut chains: HashMap<(&str, Option<usize>), Vec<Candidate>> = HashMap::new();
    let mut count = 0usize;
    let finish = |chains: HashMap<(&str, Option<usize>), Vec<Candidate>>, consumed| {
        let mut groups: Vec<_> = chains.into_values().flatten().map(|g| g.indices).collect();
        groups.sort_by_key(|g| g[0]);
        Page { groups, consumed }
    };
    for (index, item) in items.iter().enumerate() {
        let key = (item.key.as_str(), (!item.groupable).then_some(index));
        let mut next = chains.get(&key).cloned().unwrap_or_default();
        let old_count = next.len();
        if next.last().is_none_or(|g| g.closed) {
            next.push(Candidate {
                indices: vec![index],
                closed: false,
            });
        } else if let Some(mut current) = next.pop() {
            current.indices.push(index);
            let mut parts = split(current.indices, items, now);
            for part in &mut parts {
                if part.indices.len() >= 100 {
                    part.closed = true;
                }
            }
            next.extend(parts);
        }
        let next_count = count - old_count + next.len();
        if next_count > limit {
            return finish(chains, index);
        }
        chains.insert(key, next);
        count = next_count;
    }
    finish(chains, items.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn grouping_respects_feed_and_reason() {
        for (reason, feed, expected) in [
            ("like", "all", true),
            ("repost", "activity", true),
            ("follow", "all", true),
            ("follow", "followers", false),
            ("subscribed-post", "all", true),
            ("subscribed-post", "activity", false),
            ("mention", "all", false),
            ("unknown", "all", false),
        ] {
            assert_eq!(groupable(reason, feed), expected, "{reason} in {feed}");
        }
    }
    const NOW: i64 = 1_700_000_000_000;
    #[test]
    fn gravity_uses_each_age_window_and_handles_future_timestamps() {
        use super::{HOUR, MINUTE, zone};
        for (age, expected) in [
            (-1, (3.0, 30 * MINUTE)),
            (30 * MINUTE, (3.0, 30 * MINUTE)),
            (30 * MINUTE + 1, (2.2, HOUR)),
            (HOUR + 1, (1.0, 12 * HOUR)),
            (8 * HOUR + 1, (0.5, 24 * HOUR)),
        ] {
            assert_eq!(zone(NOW - age, NOW), expected);
        }
    }
    fn item(key: &str, minutes: i64) -> Item {
        Item {
            key: key.into(),
            indexed_ms: NOW - minutes * 60_000,
            groupable: true,
        }
    }
    #[test]
    fn interleaved_likes_group_by_subject() {
        let page = group(
            &[
                item("poem", 0),
                item("song", 1),
                item("poem", 2),
                item("song", 3),
            ],
            2,
            NOW,
        );
        assert_eq!(page.groups, vec![vec![0, 2], vec![1, 3]]);
        assert_eq!(page.consumed, 4);
    }
    #[test]
    fn fills_existing_groups_after_limit_and_resumes_at_first_new_group() {
        let page = group(
            &[
                item("poem", 0),
                item("song", 1),
                item("poem", 2),
                item("song", 3),
                item("photo", 4),
                item("poem", 5),
            ],
            2,
            NOW,
        );
        assert_eq!(page.groups, vec![vec![0, 2], vec![1, 3]]);
        assert_eq!(page.consumed, 4);
    }
    #[test]
    fn non_groupable_events_remain_separate() {
        let mut a = item("reply", 0);
        a.groupable = false;
        let mut b = item("reply", 1);
        b.groupable = false;
        assert_eq!(group(&[a, b], 10, NOW).groups, vec![vec![0], vec![1]]);
    }
    #[test]
    fn gravity_splits_weak_bindings_and_keeps_older_chain_open() {
        assert_eq!(
            group(&[item("x", 1), item("x", 31)], 5, NOW).groups,
            vec![vec![0], vec![1]]
        );
        assert_eq!(
            group(
                &[item("x", 0), item("x", 1), item("x", 60), item("x", 61)],
                5,
                NOW
            )
            .groups,
            vec![vec![0, 1], vec![2, 3]]
        );
        assert_eq!(
            group(&[item("x", 0), item("x", 60), item("x", 95)], 5, NOW).groups,
            vec![vec![0], vec![1, 2]]
        );
    }
    #[test]
    fn gravity_stops_before_a_split_exceeding_limit() {
        let page = group(&[item("x", 0), item("x", 1), item("x", 60)], 1, NOW);
        assert_eq!(page.groups, vec![vec![0, 1]]);
        assert_eq!(page.consumed, 2);
    }
    #[test]
    fn equal_weakest_bindings_split_nearest_midpoint() {
        let items: Vec<_> = (0..5)
            .map(|i| Item {
                key: "x".into(),
                indexed_ms: NOW - i * 1_660_000,
                groupable: true,
            })
            .collect();
        let page = group(&items, 5, NOW);
        assert_eq!(page.groups, vec![vec![0, 1], vec![2, 3, 4]]);
    }
    #[test]
    fn caps_groups_and_handles_empty_pages() {
        let items: Vec<_> = (0..101).map(|_| item("x", 0)).collect();
        let page = group(&items, 1, NOW);
        assert_eq!(page.groups[0].len(), 100);
        assert_eq!(page.consumed, 100);
        assert_eq!(group(&items, 0, NOW).consumed, 0);
        assert!(group(&[], 10, NOW).groups.is_empty());
    }
    #[test]
    fn generated_pages_preserve_every_event_and_never_mix_subjects() {
        for seed in 0..40u64 {
            let mut state = seed + 1;
            let mut time = NOW;
            let mut items = Vec::new();
            for index in 0..160 {
                state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
                time -= ((state >> 32) % 90_000) as i64;
                items.push(Item {
                    key: format!("subject-{}", (state >> 20) % 9),
                    indexed_ms: time,
                    groupable: index % 13 != 0,
                });
            }
            let mut offset = 0;
            while offset < items.len() {
                let page = group(&items[offset..], 3, NOW);
                assert!(page.consumed > 0);
                assert!(page.groups.len() <= 3);
                let mut seen = vec![false; page.consumed];
                let mut previous = None;
                for group in page.groups {
                    assert!(!group.is_empty() && group.len() <= 100);
                    if let Some(last) = previous {
                        assert!(last < group[0]);
                    }
                    previous = Some(group[0]);
                    for &index in &group {
                        assert!(!seen[index]);
                        seen[index] = true;
                        assert_eq!(items[offset + index].key, items[offset + group[0]].key);
                        if !items[offset + index].groupable {
                            assert_eq!(group.len(), 1);
                        }
                    }
                }
                assert!(seen.into_iter().all(|v| v));
                offset += page.consumed;
            }
        }
    }
}
