//! Mesures de l'appel, sous les noms de `RTCPeerConnection.getStats()` : l'interface en tire
//! les mêmes chiffres que sur les autres plateformes. `track` y ajoute la piste concernée.
use std::collections::HashMap;

use livekit::webrtc::stats::RtcStats;
use serde_json::{json, Value};

/// `tracks` : identifiant WebRTC d'une piste → nom que lui donne l'interface.
pub fn reports(stats: &[RtcStats], tracks: &HashMap<String, Value>) -> Vec<Value> {
    // Une piste envoyée se reconnaît par sa source.
    let sources: HashMap<&str, &str> = stats
        .iter()
        .filter_map(|s| match s {
            RtcStats::MediaSource(m) => {
                Some((m.rtc.id.as_str(), m.source.track_identifier.as_str()))
            }
            _ => None,
        })
        .collect();
    stats
        .iter()
        .filter_map(|s| report(s, tracks, &sources))
        .collect()
}

fn report(
    stats: &RtcStats,
    tracks: &HashMap<String, Value>,
    sources: &HashMap<&str, &str>,
) -> Option<Value> {
    // Le SDK met une chaîne vide là où libwebrtc n'a rien dit.
    let text = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    Some(match stats {
        RtcStats::Codec(c) => json!({
            "type": "codec", "id": c.rtc.id, "mimeType": c.codec.mime_type,
        }),
        RtcStats::Transport(t) => json!({
            "type": "transport", "id": t.rtc.id,
            "selectedCandidatePairId": text(&t.transport.selected_candidate_pair_id),
        }),
        RtcStats::CandidatePair(p) => {
            let p = (&p.rtc.id, &p.candidate_pair);
            json!({
                "type": "candidate-pair", "id": p.0,
                "remoteCandidateId": p.1.remote_candidate_id,
                "bytesSent": p.1.bytes_sent, "bytesReceived": p.1.bytes_received,
                "currentRoundTripTime":
                    (p.1.total_round_trip_time > 0.0).then_some(p.1.current_round_trip_time),
            })
        }
        RtcStats::RemoteCandidate(c) => json!({
            "type": "remote-candidate", "id": c.rtc.id,
            "address": text(&c.remote_candidate.address),
            "protocol": text(&c.remote_candidate.protocol),
            "candidateType":
                c.remote_candidate.candidate_type.map(|t| format!("{t:?}").to_lowercase()),
        }),
        RtcStats::OutboundRtp(o) => {
            let source = sources.get(o.outbound.media_source_id.as_str())?;
            json!({
                "type": "outbound-rtp", "id": o.rtc.id, "track": tracks.get(*source)?,
                "ssrc": o.stream.ssrc, "kind": o.stream.kind, "codecId": text(&o.stream.codec_id),
                "bytesSent": o.sent.bytes_sent,
                "framesEncoded": o.outbound.frames_encoded,
                "frameWidth": o.outbound.frame_width, "frameHeight": o.outbound.frame_height,
                "qpSum": o.outbound.qp_sum,
                "nackCount": o.outbound.nack_count, "pliCount": o.outbound.pli_count,
                "encoderImplementation": text(&o.outbound.encoder_implementation),
                "qualityLimitationReason":
                    format!("{:?}", o.outbound.quality_limitation_reason).to_lowercase(),
            })
        }
        RtcStats::InboundRtp(i) => json!({
            "type": "inbound-rtp", "id": i.rtc.id,
            "track": tracks.get(&i.inbound.track_identifier)?,
            "ssrc": i.stream.ssrc, "kind": i.stream.kind, "codecId": text(&i.stream.codec_id),
            "bytesReceived": i.inbound.bytes_received,
            "packetsReceived": i.received.packets_received, "packetsLost": i.received.packets_lost,
            "jitter": i.received.jitter,
            "framesDecoded": i.inbound.frames_decoded,
            "frameWidth": i.inbound.frame_width, "frameHeight": i.inbound.frame_height,
            "qpSum": i.inbound.qp_sum,
            "nackCount": i.inbound.nack_count, "pliCount": i.inbound.pli_count,
            "freezeCount": i.inbound.freeze_count,
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rattache_chaque_flux_a_sa_piste() {
        let stats: Vec<RtcStats> = serde_json::from_value(json!([
            {"type": "codec", "id": "C1", "mimeType": "video/VP8"},
            {"type": "media-source", "id": "S1", "trackIdentifier": "ecran", "kind": "video"},
            {"type": "outbound-rtp", "id": "O1", "mediaSourceId": "S1", "ssrc": 7, "kind": "video",
             "codecId": "C1", "bytesSent": 1200, "framesEncoded": 30},
            {"type": "outbound-rtp", "id": "O2", "mediaSourceId": "S9", "ssrc": 8, "kind": "video"},
            {"type": "inbound-rtp", "id": "I1", "trackIdentifier": "voix", "ssrc": 9, "kind": "audio",
             "bytesReceived": 500, "packetsReceived": 10, "packetsLost": 1, "jitter": 0.004},
            {"type": "candidate-pair", "id": "P1", "remoteCandidateId": "R1"}
        ]))
        .unwrap();
        let tracks = HashMap::from([
            ("ecran".to_owned(), json!({"capture": 2})),
            ("voix".to_owned(), json!({"sid": "TR_a"})),
        ]);
        let reports = reports(&stats, &tracks);
        let find = |id: &str| reports.iter().find(|r| r["id"] == id);
        assert_eq!(find("O1").unwrap()["track"]["capture"], 2);
        assert_eq!(find("O1").unwrap()["codecId"], "C1");
        assert!(find("O2").is_none(), "source inconnue");
        assert_eq!(find("I1").unwrap()["track"]["sid"], "TR_a");
        // Pas encore mesuré : absent, et non 0 ms.
        assert!(find("P1").unwrap()["currentRoundTripTime"].is_null());
    }
}
