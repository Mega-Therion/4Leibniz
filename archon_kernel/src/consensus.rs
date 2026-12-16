//! Deterministic weighted consensus primitives ported from `consensus.py`.
//!
//! This is a transport-agnostic vote tally. It does not authenticate votes,
//! enforce a BFT fault model, or persist accepted proposals.

use crate::durable_log::digest_value;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::BTreeMap;

pub const STATUSES: [&str; 5] = ["open", "conjectured", "axiomatic", "derived", "proven"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Peer {
    pub node_id: String,
    pub weight: i64,
    pub capabilities: Vec<String>,
}

impl Peer {
    pub fn new(node_id: impl Into<String>) -> Self {
        Self {
            node_id: node_id.into(),
            weight: 1,
            capabilities: vec!["lean".into(), "search".into()],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Vote {
    pub node_id: String,
    pub proposal_hash: String,
    pub status: String,
    pub rationale: String,
}

impl Vote {
    pub fn new(
        node_id: impl Into<String>,
        proposal_hash: impl Into<String>,
        status: impl Into<String>,
    ) -> Self {
        Self {
            node_id: node_id.into(),
            proposal_hash: proposal_hash.into(),
            status: status.into(),
            rationale: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsensusResult {
    pub proposal_hash: String,
    pub status: String,
    pub accepted: bool,
    pub quorum_weight: i64,
    pub total_weight: i64,
    pub votes: Vec<Vote>,
    pub dissent: Vec<Vote>,
    pub explanation: String,
}

/// Hash a proposal using the same sorted, compact, ASCII-escaped JSON as Python.
pub fn proposal_hash(payload: &Value) -> String {
    digest_value(payload)
}

/// Port of `consensus.reach_consensus`, including last-peer-wins weighting
/// for duplicate node IDs and first-status-wins tie breaking.
pub fn reach_consensus(peers: &[Peer], votes: &[Vote], threshold: f64) -> ConsensusResult {
    let mut weights = BTreeMap::new();
    for peer in peers {
        weights.insert(peer.node_id.clone(), peer.weight);
    }
    let total: i64 = weights.values().sum();

    let valid: Vec<Vote> = votes
        .iter()
        .filter(|vote| {
            weights.contains_key(&vote.node_id) && STATUSES.contains(&vote.status.as_str())
        })
        .cloned()
        .collect();

    let mut tally = [0_i64; STATUSES.len()];
    for vote in &valid {
        let status_index = STATUSES
            .iter()
            .position(|status| *status == vote.status)
            .expect("valid votes have canonical statuses");
        tally[status_index] += weights[&vote.node_id];
    }

    let mut winning_index = 0;
    for index in 1..tally.len() {
        if tally[index] > tally[winning_index] {
            winning_index = index;
        }
    }
    let status = STATUSES[winning_index];
    let quorum = tally[winning_index];
    let required = ((total as f64 * threshold + 0.999999) as i64).max(1);
    let accepted = quorum >= required && total > 0;
    let dissent: Vec<Vote> = valid
        .iter()
        .filter(|vote| vote.status != status)
        .cloned()
        .collect();
    let proposal_hash = valid
        .first()
        .map(|vote| vote.proposal_hash.clone())
        .unwrap_or_default();

    ConsensusResult {
        proposal_hash,
        status: status.into(),
        accepted,
        quorum_weight: quorum,
        total_weight: total,
        votes: valid,
        dissent,
        explanation: format!(
            "{quorum}/{total} weighted votes support {status}; {} at {:.0}%.",
            if accepted {
                "quorum reached"
            } else {
                "quorum not reached"
            },
            threshold * 100.0
        ),
    }
}

pub fn result_json(result: &ConsensusResult) -> Value {
    json!({
        "proposal_hash": result.proposal_hash,
        "status": result.status,
        "accepted": result.accepted,
        "quorum_weight": result.quorum_weight,
        "total_weight": result.total_weight,
        "votes": result.votes,
        "dissent": result.dissent,
        "explanation": result.explanation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposal_hash_matches_python_canonical_json() {
        let payload = json!({"z": "café", "a": [true, null, 1]});
        assert_eq!(
            proposal_hash(&payload),
            "be30519ce3d77d63a5c931d5debd978feb6def3fdd483dfa09e408ae27a6685e"
        );
    }

    #[test]
    fn weighted_consensus_preserves_vote_order_and_dissent() {
        let peers = vec![Peer::new("a"), Peer::new("b"), Peer::new("c")];
        let votes = vec![
            Vote::new("a", "proposal-1", "derived"),
            Vote::new("b", "proposal-1", "derived"),
            Vote::new("c", "proposal-1", "open"),
        ];
        let result = reach_consensus(&peers, &votes, 2.0 / 3.0);
        assert!(result.accepted);
        assert_eq!(result.status, "derived");
        assert_eq!(result.quorum_weight, 2);
        assert_eq!(result.total_weight, 3);
        assert_eq!(result.dissent, vec![votes[2].clone()]);
        assert_eq!(
            result.explanation,
            "2/3 weighted votes support derived; quorum reached at 67%."
        );
    }

    #[test]
    fn duplicate_peer_ids_use_the_last_weight() {
        let peers = vec![
            Peer {
                node_id: "a".into(),
                weight: 4,
                capabilities: vec![],
            },
            Peer {
                node_id: "a".into(),
                weight: 1,
                capabilities: vec![],
            },
            Peer::new("b"),
        ];
        let votes = vec![Vote::new("a", "p", "proven"), Vote::new("b", "p", "open")];
        let result = reach_consensus(&peers, &votes, 0.5);
        assert_eq!(result.total_weight, 2);
        assert_eq!(result.quorum_weight, 1);
        assert_eq!(result.status, "open");
        assert!(result.accepted);
    }

    #[test]
    fn ignores_unknown_peers_and_noncanonical_statuses() {
        let peers = vec![Peer::new("a")];
        let votes = vec![
            Vote::new("missing", "p", "proven"),
            Vote::new("a", "p", "PROVEN"),
        ];
        let result = reach_consensus(&peers, &votes, 2.0 / 3.0);
        assert!(!result.accepted);
        assert_eq!(result.votes.len(), 0);
        assert_eq!(result.status, "open");
        assert_eq!(result.proposal_hash, "");
    }
}
