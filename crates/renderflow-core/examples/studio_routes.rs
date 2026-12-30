//! Supply a finite route report without launching any transforms.
use renderflow::graph::{
    DerivativePathPolicy, Format, TransformEdge, TransformGraph, studio::Original,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    use Format::{Aiff, Flac, Mp3, Opus, Wav};
    let mut graph = TransformGraph::new();
    for (from, to, cost, quality) in [
        (Wav, Flac, 1.0, 1.0),
        (Flac, Wav, 0.0, 1.0),
        (Flac, Mp3, 2.0, 0.95),
        (Flac, Opus, 2.0, 0.98),
        (Aiff, Mp3, 1.0, 0.87),
    ] {
        graph.add_transform(TransformEdge::new(from, to, cost, quality));
    }
    let sources = [
        Original { id: "audio", format: Wav },
        Original { id: "alternate", format: Aiff },
    ];
    let preview = graph.studio_routes(&sources, &[Mp3, Opus], &DerivativePathPolicy::default())?;
    println!("{}", serde_json::to_string_pretty(&preview)?);
    Ok(())
}
