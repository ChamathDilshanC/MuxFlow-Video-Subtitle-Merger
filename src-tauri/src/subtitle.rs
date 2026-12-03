//! Subtitle parsing, validation, and deterministic UTF-8 export.

use crate::models::SubtitleSegment;

pub fn parse_srt(input: &str) -> Result<Vec<SubtitleSegment>, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let mut segments = Vec::new();
    for (index, block) in normalized.split("\n\n").enumerate() {
        let mut lines = block.lines();
        let first = lines.next().unwrap_or_default().trim();
        if first.is_empty() {
            continue;
        }
        let timestamp = if first.contains("-->") {
            first
        } else {
            lines.next().unwrap_or_default().trim()
        };
        let (start, end) = parse_timestamp_line(timestamp)?;
        let text = lines.collect::<Vec<_>>().join("\n").trim().to_string();
        if text.is_empty() || end <= start {
            continue;
        }
        segments.push(SubtitleSegment {
            id: format!("segment-{}", index + 1),
            start_ms: start,
            end_ms: end,
            source_text: text.clone(),
            text,
        });
    }
    validate_segments(&segments)?;
    Ok(segments)
}

pub fn parse_vtt(input: &str) -> Result<Vec<SubtitleSegment>, String> {
    let normalized = input.replace("\r\n", "\n").replace('\r', "\n");
    let body = normalized
        .strip_prefix("WEBVTT")
        .unwrap_or(&normalized)
        .trim_start_matches('\n');
    let mut srt_like = String::new();
    for block in body.split("\n\n") {
        let mut lines = block.lines();
        let first = lines.next().unwrap_or_default().trim();
        if first.is_empty() {
            continue;
        }
        if first.contains("-->") {
            srt_like.push_str("1\n");
            srt_like.push_str(first);
            srt_like.push('\n');
            srt_like.push_str(&lines.collect::<Vec<_>>().join("\n"));
        } else if let Some(timestamp) = lines.next() {
            srt_like.push_str(first);
            srt_like.push('\n');
            srt_like.push_str(timestamp);
            srt_like.push('\n');
            srt_like.push_str(&lines.collect::<Vec<_>>().join("\n"));
        }
        srt_like.push_str("\n\n");
    }
    parse_srt(&srt_like)
}

pub fn validate_segments(segments: &[SubtitleSegment]) -> Result<(), String> {
    let mut previous_end = 0;
    for segment in segments {
        if segment.start_ms >= segment.end_ms {
            return Err(format!("Segment {} has an invalid time range", segment.id));
        }
        if segment.start_ms < previous_end {
            return Err(format!(
                "Segment {} overlaps the previous segment",
                segment.id
            ));
        }
        if segment.text.trim().is_empty() {
            return Err(format!("Segment {} has no text", segment.id));
        }
        previous_end = segment.end_ms;
    }
    Ok(())
}

pub fn render_srt(segments: &[SubtitleSegment]) -> Result<String, String> {
    validate_segments(segments)?;
    let mut output = String::new();
    for (index, segment) in segments.iter().enumerate() {
        output.push_str(&format!("{}\n", index + 1));
        output.push_str(&format!(
            "{} --> {}\n",
            format_srt_time(segment.start_ms),
            format_srt_time(segment.end_ms)
        ));
        output.push_str(segment.text.trim());
        output.push_str("\n\n");
    }
    Ok(output)
}

pub fn render_vtt(segments: &[SubtitleSegment]) -> Result<String, String> {
    validate_segments(segments)?;
    let mut output = String::from("WEBVTT\n\n");
    for segment in segments {
        output.push_str(&format!(
            "{} --> {}\n",
            format_vtt_time(segment.start_ms),
            format_vtt_time(segment.end_ms)
        ));
        output.push_str(segment.text.trim());
        output.push_str("\n\n");
    }
    Ok(output)
}

fn parse_timestamp_line(line: &str) -> Result<(u64, u64), String> {
    let mut parts = line.split("-->").map(str::trim);
    let start = parts.next().ok_or("Missing subtitle start time")?;
    let end = parts
        .next()
        .ok_or("Missing subtitle end time")?
        .split_whitespace()
        .next()
        .unwrap_or_default();
    Ok((parse_time(start)?, parse_time(end)?))
}

fn parse_time(value: &str) -> Result<u64, String> {
    let normalized = value.replace(',', ".");
    let parts = normalized.split(':').collect::<Vec<_>>();
    if parts.len() != 3 {
        return Err(format!("Invalid subtitle timestamp: {value}"));
    }
    let seconds = parts[2]
        .parse::<f64>()
        .map_err(|_| format!("Invalid subtitle timestamp: {value}"))?;
    let hours = parts[0].parse::<u64>().map_err(|_| "Invalid hour")?;
    let minutes = parts[1].parse::<u64>().map_err(|_| "Invalid minute")?;
    Ok(hours * 3_600_000 + minutes * 60_000 + (seconds * 1_000.0).round() as u64)
}

fn format_srt_time(milliseconds: u64) -> String {
    let hours = milliseconds / 3_600_000;
    let minutes = (milliseconds % 3_600_000) / 60_000;
    let seconds = (milliseconds % 60_000) / 1_000;
    let millis = milliseconds % 1_000;
    format!("{hours:02}:{minutes:02}:{seconds:02},{millis:03}")
}

fn format_vtt_time(milliseconds: u64) -> String {
    format_srt_time(milliseconds).replace(',', ".")
}

#[cfg(test)]
mod tests {
    use super::{parse_srt, parse_vtt, render_srt, render_vtt};

    #[test]
    fn parses_and_renders_unicode_srt() {
        let segments = parse_srt("1\n00:00:01,250 --> 00:00:03,500\n안녕하세요\n\n").unwrap();
        assert_eq!(segments[0].start_ms, 1_250);
        assert_eq!(segments[0].text, "안녕하세요");
        assert!(render_srt(&segments).unwrap().contains("00:00:01,250"));
    }

    #[test]
    fn parses_vtt_and_renders_dot_milliseconds() {
        let segments = parse_vtt("WEBVTT\n\n00:00:01.000 --> 00:00:02.250\nHello\n").unwrap();
        assert_eq!(segments[0].end_ms, 2_250);
        assert!(render_vtt(&segments).unwrap().contains("00:00:02.250"));
    }

    #[test]
    fn rejects_overlapping_segments() {
        let result = parse_srt(
            "1\n00:00:01,000 --> 00:00:03,000\nA\n\n2\n00:00:02,000 --> 00:00:04,000\nB\n",
        );
        assert!(result.is_err());
    }
}
