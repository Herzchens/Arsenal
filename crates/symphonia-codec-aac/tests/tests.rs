use symphonia_codec_aac::{AacDecoder, AdtsReader};
use symphonia_core::codecs::audio::{
    AudioCodecParameters, AudioDecoder, AudioDecoderOptions, well_known::CODEC_ID_AAC,
};
use symphonia_core::errors;
use symphonia_core::formats::FormatReader;
use symphonia_core::formats::probe::ProbeableFormat;
use symphonia_core::io::MediaSourceStream;

fn test_decode(data: Vec<u8>) -> symphonia_core::errors::Result<()> {
    let data = std::io::Cursor::new(data);

    let mss = MediaSourceStream::new(Box::new(data), Default::default());

    let mut reader = AdtsReader::try_probe_new(mss, Default::default())?;

    let mut decoder = AacDecoder::try_new(
        AudioCodecParameters::new().for_codec(CODEC_ID_AAC),
        &AudioDecoderOptions::default(),
    )?;

    loop {
        match reader.next_packet()? {
            Some(packet) => {
                let _ = decoder.decode(&packet);
            }
            None => break,
        };
    }

    Ok(())
}

#[test]
fn invalid_channels_aac() {
    let file = vec![
        0xff, 0xf1, 0xaf, 0xce, 0x02, 0x08, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xfb,
        0xaf,
    ];

    let err = test_decode(file).unwrap_err();

    assert!(matches!(err, errors::Error::Unsupported(_)));
}

fn open(file: &str) -> (Box<dyn FormatReader>, AacDecoder) {
    let data = std::fs::read(format!("tests/fixtures/{file}")).unwrap();
    let mss = MediaSourceStream::new(Box::new(std::io::Cursor::new(data)), Default::default());
    let reader = AdtsReader::try_probe_new(mss, Default::default()).unwrap();
    let params = reader.tracks()[0].codec_params.clone().unwrap();
    let decoder =
        AacDecoder::try_new(params.audio().unwrap(), &AudioDecoderOptions::default()).unwrap();
    (reader, decoder)
}

/// What `file` sounds like, one `Vec` per channel, and the rate that is reported with it.
fn decode(file: &str) -> (Vec<Vec<f32>>, u32) {
    let (mut reader, mut decoder) = open(file);
    let (mut planes, mut rate) = (vec![Vec::new(); 2], 0);
    while let Some(packet) = reader.next_packet().unwrap() {
        let mut frame: Vec<Vec<f32>> = Vec::new();
        let audio = decoder.decode(&packet).unwrap();
        audio.copy_to_vecs_planar(&mut frame);
        rate = audio.spec().rate();
        assert_eq!((frame.len(), frame[0].len()), (2, 2048));
        for (plane, frame) in planes.iter_mut().zip(frame) {
            plane.extend(frame);
        }
        assert_eq!(decoder.codec_params().sample_rate, Some(rate));
    }
    (planes, rate)
}

/// The same from a decoder that agrees with the reference recordings of the standard.
fn expected(file: &str) -> Vec<Vec<f32>> {
    let data = std::fs::read(format!("tests/fixtures/{file}")).unwrap();
    let mut decoder = rusty_aac::AacDecoder::new();
    let (mut planes, mut at) = (vec![Vec::new(); 2], 0);
    while at < data.len() {
        let length = rusty_aac::parse_adts(&data[at..]).unwrap().frame_length;
        let frame = decoder.decode(&data[at..at + length], None).unwrap();
        for pair in frame.samples.chunks_exact(2) {
            planes[0].push(pair[0]);
            planes[1].push(pair[1]);
        }
        at += length;
    }
    planes
}

#[test]
fn high_efficiency_has_the_whole_spectrum_and_both_sides() {
    for file in ["he.aac", "he_mono.aac", "he_v2.aac"] {
        let (heard, rate) = decode(file);
        assert_eq!(rate, 44_100, "{file}");
        for (heard, wanted) in heard.iter().zip(&expected(file)) {
            assert_eq!(heard.len(), wanted.len(), "{file}");
            let worst =
                heard.iter().zip(wanted).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
            // The prediction of the high band makes more of how a core rounds: on these hi-hats
            // FFmpeg is as far from both.
            assert!(worst < 2e-4, "{file}: {worst}");
        }
        assert_eq!(heard[0] == heard[1], file == "he_mono.aac", "{file}");
    }
}

/// The scratch of the synthesis is shared by all the streams of a thread.
#[test]
fn streams_that_take_turns_do_not_hear_each_other() {
    let files = ["he.aac", "he_v2.aac", "he_mono.aac"];
    let alone = files.map(|file| decode(file).0);
    let mut streams = files.map(open);
    for frame in 0..30 {
        for ((reader, decoder), alone) in streams.iter_mut().zip(&alone) {
            let packet = reader.next_packet().unwrap().unwrap();
            let mut planes: Vec<Vec<f32>> = Vec::new();
            decoder.decode(&packet).unwrap().copy_to_vecs_planar(&mut planes);
            for (plane, alone) in planes.iter().zip(alone) {
                assert!(plane[..] == alone[frame * 2048..][..2048], "frame {frame}");
            }
        }
    }
}
