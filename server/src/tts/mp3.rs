//! PCM → mp3. The only place that knows about the encoder (`mp3lame-encoder`, bundles LAME, LGPL-3.0),
//! so it can be swapped without touching the rest of the code.

use mp3lame_encoder::{Bitrate, Builder, FlushGap, InterleavedPcm, Mode, MonoPcm, Quality};

fn bitrate(kbps: u32) -> Bitrate {
    match kbps {
        0..=8 => Bitrate::Kbps8,
        9..=16 => Bitrate::Kbps16,
        17..=24 => Bitrate::Kbps24,
        25..=32 => Bitrate::Kbps32,
        33..=40 => Bitrate::Kbps40,
        41..=48 => Bitrate::Kbps48,
        49..=64 => Bitrate::Kbps64,
        65..=80 => Bitrate::Kbps80,
        81..=96 => Bitrate::Kbps96,
        97..=112 => Bitrate::Kbps112,
        113..=128 => Bitrate::Kbps128,
        129..=160 => Bitrate::Kbps160,
        161..=192 => Bitrate::Kbps192,
        193..=224 => Bitrate::Kbps224,
        225..=256 => Bitrate::Kbps256,
        _ => Bitrate::Kbps320,
    }
}

/// Encode signed 16-bit little-endian PCM to CBR mp3 (Python: `lameenc`, quality 2).
/// A trailing partial frame is dropped, as in Python. CPU-bound: call from `spawn_blocking`.
pub fn pcm_to_mp3(
    pcm: &[u8],
    rate: u32,
    channels: u8,
    bitrate_kbps: u32,
) -> Result<Vec<u8>, String> {
    let channels = channels.clamp(1, 2);
    let frame = 2 * usize::from(channels);
    let usable = &pcm[..pcm.len() - pcm.len() % frame];
    let samples: Vec<i16> = usable
        .chunks_exact(2)
        .map(|b| i16::from_le_bytes([b[0], b[1]]))
        .collect();

    let mut b = Builder::new().ok_or("could not create the mp3 encoder")?;
    let err = |e: mp3lame_encoder::BuildError| format!("mp3 encoder setup failed: {e:?}");
    b.set_num_channels(channels).map_err(err)?;
    b.set_sample_rate(rate).map_err(err)?;
    b.set_brate(bitrate(bitrate_kbps)).map_err(err)?;
    b.set_mode(if channels == 1 {
        Mode::Mono
    } else {
        Mode::JointStereo
    })
    .map_err(err)?;
    b.set_quality(Quality::NearBest).map_err(err)?;
    let mut enc = b.build().map_err(err)?;

    let per_channel = samples.len() / usize::from(channels);
    let mut out = Vec::with_capacity(mp3lame_encoder::max_required_buffer_size(per_channel));
    let enc_err = |e: mp3lame_encoder::EncodeError| format!("mp3 encoding failed: {e:?}");
    if channels == 1 {
        enc.encode_to_vec(MonoPcm(&samples), &mut out)
            .map_err(enc_err)?;
    } else {
        enc.encode_to_vec(InterleavedPcm(&samples), &mut out)
            .map_err(enc_err)?;
    }
    out.reserve(7200);
    enc.flush_to_vec::<FlushGap>(&mut out).map_err(enc_err)?;
    Ok(out)
}

/// `_looks_like_mp3`: ID3 tag or an MPEG frame sync.
pub fn looks_like_mp3(b: &[u8]) -> bool {
    b.starts_with(b"ID3") || (b.len() > 2 && b[0] == 0xFF && b[1] & 0xE0 == 0xE0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_second_of_silence_encodes_to_mp3() {
        let pcm = vec![0u8; 48_000 + 1];
        let mp3 = pcm_to_mp3(&pcm, 24_000, 1, 64).unwrap_or_default();
        assert!(
            looks_like_mp3(&mp3),
            "not mp3: {:?}",
            &mp3[..mp3.len().min(4)]
        );
        // ~64 kbps for 1 s ≈ 8 KB
        assert!(mp3.len() > 4_000 && mp3.len() < 12_000, "{}", mp3.len());
    }
}
