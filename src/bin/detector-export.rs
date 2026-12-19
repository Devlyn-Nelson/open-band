/// Export detector events for an audio recording. AI_CODE
fn main() {
    let arguments = std::env::args().skip(1).collect::<Vec<_>>();
    if arguments.len() != 2 {
        eprintln!("Usage: detector-export <recording.wav> <bass|guitar|voice>");
        std::process::exit(2);
    }
    match open_band::detector_export::export(&arguments[0], &arguments[1]) {
        Ok(report) => println!("{}", serde_json::to_string_pretty(&report).unwrap()),
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}
