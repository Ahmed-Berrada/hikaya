//! Can a voice be recognized from one meeting to the next? For each speaker
//! of each meeting, averages WeSpeaker embeddings of their turns into one
//! voiceprint, then prints how close voiceprints of the same person in other
//! meetings are compared with those of other people.
//!
//!   cargo run --release --bin voiceprint -- <models dir> <cache dir> ES2004a ES2004b …
//!
//! Turns come from the reference RTTM (`<cache>/<meeting>.rttm`), whose
//! speaker ids are the same person across AMI meetings.

use ndarray::Array1;
use speakrs::inference::EmbeddingModel;
use std::collections::BTreeMap;
use std::path::Path;

/// Turns shorter than this are skipped: too little voice to embed well.
const MIN_TURN_S: f64 = 2.0;
/// Each embedded piece is at most this long.
const MAX_PIECE_S: f64 = 10.0;
/// At most this many pieces per speaker, spread over the meeting.
const MAX_PIECES: usize = 30;

fn read_wav(path: &Path) -> Vec<f32> {
    let mut reader = hound::WavReader::open(path).expect("wav");
    reader
        .samples::<i16>()
        .map(|s| f32::from(s.expect("sample")) / f32::from(i16::MAX))
        .collect()
}

fn turns(path: &Path) -> BTreeMap<String, Vec<(f64, f64)>> {
    let mut by_speaker: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
    for line in std::fs::read_to_string(path).expect("rttm").lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 8 || f[0] != "SPEAKER" {
            continue;
        }
        let (start, length): (f64, f64) =
            (f[3].parse().expect("start"), f[4].parse().expect("len"));
        by_speaker
            .entry(f[7].to_string())
            .or_default()
            .push((start, start + length));
    }
    by_speaker
}

fn normalized(v: Array1<f32>) -> Array1<f32> {
    let norm = v.dot(&v).sqrt();
    if norm > 0.0 {
        v / norm
    } else {
        v
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let models = Path::new(&args[1]);
    let cache = Path::new(&args[2]);
    let mut model =
        EmbeddingModel::new(models.join("wespeaker-multimask-tail.safetensors")).expect("model");
    let mut prints: Vec<(String, String, Array1<f32>)> = Vec::new();
    for meeting in &args[3..] {
        let audio = read_wav(&cache.join(format!("{meeting}.wav")));
        for (speaker, spans) in turns(&cache.join(format!("{meeting}.rttm"))) {
            let long: Vec<_> = spans
                .into_iter()
                .filter(|(s, e)| e - s >= MIN_TURN_S)
                .collect();
            let step = (long.len() / MAX_PIECES).max(1);
            let mut sum: Option<Array1<f32>> = None;
            let mut used = 0;
            for (start, end) in long.iter().step_by(step).take(MAX_PIECES) {
                let from = (start * 16_000.0) as usize;
                let to = ((end.min(start + MAX_PIECE_S)) * 16_000.0) as usize;
                if to > audio.len() || to - from < model.min_num_samples() {
                    continue;
                }
                let e = normalized(model.embed(&audio[from..to]).expect("embed"));
                sum = Some(match sum {
                    Some(s) => s + &e,
                    None => e,
                });
                used += 1;
            }
            if let Some(sum) = sum {
                eprintln!("{meeting} {speaker}: {used} pieces");
                prints.push((meeting.clone(), speaker, normalized(sum)));
            }
        }
    }
    // Every pair from different meetings: same person or not.
    let (mut same, mut other) = (Vec::new(), Vec::new());
    for (i, a) in prints.iter().enumerate() {
        for b in &prints[i + 1..] {
            if a.0 == b.0 {
                continue;
            }
            let cos = a.2.dot(&b.2);
            if a.1 == b.1 {
                same.push(cos)
            } else {
                other.push(cos)
            }
        }
    }
    let stats = |v: &mut Vec<f32>| {
        v.sort_by(|a, b| a.partial_cmp(b).expect("number"));
        (v[0], v[v.len() / 2], v[v.len() - 1], v.len())
    };
    println!(
        "same person, other meeting:   min/median/max {:.3?} ",
        stats(&mut same)
    );
    println!(
        "different people:             min/median/max {:.3?} ",
        stats(&mut other)
    );
    // Recognition: each print against all prints of the first meeting.
    let first = &args[3];
    let enrolled: Vec<_> = prints.iter().filter(|p| &p.0 == first).collect();
    for p in prints.iter().filter(|p| &p.0 != first) {
        let mut scored: Vec<(f32, &str)> = enrolled
            .iter()
            .map(|e| (e.2.dot(&p.2), e.1.as_str()))
            .collect();
        scored.sort_by(|a, b| b.0.partial_cmp(&a.0).expect("number"));
        let (best, who) = scored[0];
        let margin = best - scored.get(1).map_or(0.0, |s| s.0);
        let truth = if enrolled.iter().any(|e| e.1 == p.1) {
            p.1.as_str()
        } else {
            "(stranger)"
        };
        println!(
            "{} {:<7} best {:<7} {:.3} margin {:.3}  truth {}",
            p.0, p.1, who, best, margin, truth
        );
    }
}
